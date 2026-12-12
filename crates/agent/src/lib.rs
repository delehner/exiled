//! The exiled assistant (plan, Phase 5; ADR 0009; `docs/architecture.md`, "Agent").
//!
//! Pure Rust, no Tauri: an LLM provider with tool calling and streaming
//! ([`LlmProvider`], Anthropic first in [`anthropic`]) and the tool loop
//! ([`run_turn`]): player message → model → tool calls parsed into typed
//! [`domain::ToolCall`]s → [`domain::TurnBudget::admit`] → [`domain::ToolBackend::call`]
//! (implemented by the shell) → results back to the model → streamed answer.
//!
//! Policy carried here:
//!
//! - **Only inside a player message.** [`run_turn`] is the only entry point and takes the
//!   player's text; a [`domain::TurnBudget`] is created for it and dropped with it.
//! - **Budget first.** Every parsed call goes through `admit` before the backend sees it:
//!   at most [`domain::TurnLimits::MAX_TOOL_CALLS`] calls, one trade permit for the first
//!   `price_item` (only when the player allowed it), progress only with the sharing
//!   opt-in. Once the calls are spent, the next request forbids tools, so the model must
//!   answer in text.
//! - **Unknown tools and bad inputs are refused** without reaching the backend; tool
//!   errors go back to the model as `is_error` results so it can tell the player.
//! - **BYOK.** The player's key goes only to the provider ([`anthropic::ApiKey`]); no
//!   model id is hard-coded here (they come from the settings).
//! - **Nothing logged from here.** The crate has no logger; the shell logs counts only,
//!   never the key, the prompt or item text.

pub mod anthropic;
pub mod prompt;
pub mod provider;
pub mod sse;
#[cfg(test)]
mod test_server;

use std::sync::atomic::{AtomicBool, Ordering};

use domain::{
    NetworkUse, PriceOrigin, ToolBackend, ToolCall, ToolError, ToolName, ToolOutput, ToolSpec,
    TurnBudget, TurnLimits, UpgradeSource,
};
use serde::Serialize;
use serde_json::{Value, json};

pub use anthropic::{Anthropic, AnthropicProvider, ApiKey};
pub use prompt::SYSTEM_PROMPT;
pub use provider::{
    Block, LlmProvider, Message, ProviderError, Request, Response, Role, StopReason, Usage,
};

/// Output token cap of one request, thinking included.
pub const DEFAULT_MAX_TOKENS: u32 = 16_000;
/// Turns kept in the conversation sent to the model; older ones are dropped whole.
pub const MAX_TURNS: usize = 12;

/// The conversation with the model, as sent back in each request.
#[derive(Debug, Clone, Default)]
pub struct Conversation {
    messages: Vec<Message>,
}

impl Conversation {
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn clear(&mut self) {
        self.messages.clear();
    }

    /// Drops the oldest turns so at most `max_turns` remain. Cuts only where a player
    /// message starts, so a tool call is never separated from its result.
    fn trim(&mut self, max_turns: usize) {
        let starts: Vec<usize> = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, m)| m.starts_turn())
            .map(|(i, _)| i)
            .collect();
        if starts.len() > max_turns {
            let cut = starts[starts.len() - max_turns];
            self.messages.drain(..cut);
        }
    }
}

/// Settings of one turn.
#[derive(Debug, Clone, Copy)]
pub struct TurnConfig<'a> {
    pub model: &'a str,
    pub max_tokens: u32,
    /// From the player's settings (`TurnLimits::from_settings(..).with_progress_sharing(..)`).
    pub limits: TurnLimits,
}

/// What the UI hears during a turn.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentEvent {
    /// Streamed answer text.
    Text { text: String },
    /// A tool ran (or was refused).
    Tool(ToolReport),
}

/// One tool call, for the UI to show which tool answered and where its numbers come
/// from. No inputs or outputs (they may hold item text).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolReport {
    /// The name the model used.
    pub name: String,
    /// `None` for an unknown tool.
    pub network: Option<NetworkUse>,
    pub ok: bool,
    /// The error as the model saw it.
    pub error: Option<String>,
    /// Price origins in the result (poe2scout, trade, craft estimate).
    pub origins: Vec<PriceOrigin>,
}

/// How a turn ended.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnOutcome {
    /// The model's last answer text.
    pub text: String,
    pub tools: Vec<ToolReport>,
    pub stop: StopReason,
    /// Summed over the turn's requests.
    pub usage: Usage,
    pub requests: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AgentError {
    #[error(transparent)]
    Provider(#[from] ProviderError),
    #[error("the assistant kept calling tools without answering; ask again")]
    TooManyRounds,
}

/// Requests per turn: one per tool round plus the forced text answer, with margin for
/// unknown tools (which don't count against the budget).
const MAX_REQUESTS: u32 = TurnLimits::MAX_TOOL_CALLS as u32 + 2;

/// Runs one player message to the end: model, tools, model... until it answers in text.
/// On error or cancel the conversation is left as it was before the message, so the
/// next request is always valid.
pub async fn run_turn(
    provider: &dyn LlmProvider,
    backend: &dyn ToolBackend,
    conversation: &mut Conversation,
    user_text: &str,
    config: TurnConfig<'_>,
    events: &mut (dyn FnMut(AgentEvent) + Send),
    cancel: &AtomicBool,
) -> Result<TurnOutcome, AgentError> {
    conversation.trim(MAX_TURNS.saturating_sub(1));
    let before = conversation.messages.len();
    let result = turn(
        provider,
        backend,
        conversation,
        user_text,
        config,
        events,
        cancel,
    )
    .await;
    if result.is_err() {
        conversation.messages.truncate(before);
    }
    result
}

async fn turn(
    provider: &dyn LlmProvider,
    backend: &dyn ToolBackend,
    conversation: &mut Conversation,
    user_text: &str,
    config: TurnConfig<'_>,
    events: &mut (dyn FnMut(AgentEvent) + Send),
    cancel: &AtomicBool,
) -> Result<TurnOutcome, AgentError> {
    let tools: Vec<ToolSpec> = ToolName::ALL.iter().map(|t| t.spec()).collect();
    let mut budget = TurnBudget::for_user_message(config.limits);
    let mut outcome = TurnOutcome {
        text: String::new(),
        tools: Vec::new(),
        stop: StopReason::EndTurn,
        usage: Usage::default(),
        requests: 0,
    };
    let start = conversation.messages.len();
    conversation.messages.push(Message::user_text(user_text));

    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(ProviderError::Cancelled.into());
        }
        if outcome.requests >= MAX_REQUESTS {
            return Err(AgentError::TooManyRounds);
        }
        outcome.requests += 1;
        let request = Request {
            model: config.model,
            system: SYSTEM_PROMPT,
            tools: &tools,
            messages: &conversation.messages,
            max_tokens: config.max_tokens,
            tools_allowed: budget.calls_left() > 0,
        };
        let mut on_text = |text: &str| {
            if !text.is_empty() {
                events(AgentEvent::Text {
                    text: text.to_string(),
                });
            }
        };
        let response = provider.complete(request, &mut on_text, cancel).await?;
        outcome.usage.add(response.usage);
        outcome.stop = response.stop.clone();
        // An answer with no content (a refusal, or a stop before any block) can't be
        // stored: the provider refuses an empty assistant message on the next request.
        // The whole exchange is dropped from the history and the stop reason says why.
        if response.content.is_empty() {
            conversation.messages.truncate(start);
            outcome.text.clear();
            return Ok(outcome);
        }
        let message = Message {
            role: Role::Assistant,
            content: response.content,
        };
        outcome.text = message.text();
        let calls: Vec<(String, String, Value)> = message
            .content
            .iter()
            .filter_map(|b| match b {
                Block::ToolUse { id, name, input } => {
                    Some((id.clone(), name.clone(), input.clone()))
                }
                _ => None,
            })
            .collect();
        conversation.messages.push(message);
        if calls.is_empty() {
            return Ok(outcome);
        }

        // Every tool_use gets a tool_result in the next message, even when refused.
        let mut results = Vec::with_capacity(calls.len());
        for (id, name, input) in calls {
            if cancel.load(Ordering::SeqCst) {
                return Err(ProviderError::Cancelled.into());
            }
            let (content, report) = run_tool(backend, &mut budget, &name, input).await;
            events(AgentEvent::Tool(report.clone()));
            results.push(Block::ToolResult {
                tool_use_id: id,
                content,
                is_error: !report.ok,
            });
            outcome.tools.push(report);
        }
        conversation.messages.push(Message {
            role: Role::User,
            content: results,
        });
    }
}

/// Parses, admits and runs one call. Returns the JSON for the model and the report.
async fn run_tool(
    backend: &dyn ToolBackend,
    budget: &mut TurnBudget,
    name: &str,
    input: Value,
) -> (String, ToolReport) {
    let known = ToolName::ALL.into_iter().find(|t| t.spec().name == name);
    let refused = |error: &str, message: String| {
        let json = json!({"error": error, "message": message});
        (
            json.to_string(),
            ToolReport {
                name: name.to_string(),
                network: known.map(|t| t.spec().network),
                ok: false,
                error: Some(message),
                origins: Vec::new(),
            },
        )
    };
    let Some(tool) = known else {
        return refused("unknown_tool", format!("there is no tool named {name}"));
    };
    let call: ToolCall = match serde_json::from_value(json!({"name": name, "input": input})) {
        Ok(call) => call,
        Err(e) => return refused("invalid_input", format!("invalid input for {name}: {e}")),
    };
    debug_assert_eq!(call.name(), tool);
    let admission = match budget.admit(&call) {
        Ok(admission) => admission,
        Err(e) => return tool_error(name, tool, &e),
    };
    match backend.call(&call, admission).await {
        Ok(output) => {
            let origins = origins(&output);
            let json = serde_json::to_string(&output).unwrap_or_else(|e| {
                json!({"error": "failed", "message": format!("could not encode the result: {e}")})
                    .to_string()
            });
            (
                json,
                ToolReport {
                    name: name.to_string(),
                    network: Some(tool.spec().network),
                    ok: true,
                    error: None,
                    origins,
                },
            )
        }
        Err(e) => tool_error(name, tool, &e),
    }
}

/// A [`ToolError`] as the model sees it: its tag and fields plus a readable message.
fn tool_error(name: &str, tool: ToolName, error: &ToolError) -> (String, ToolReport) {
    let mut json = serde_json::to_value(error).unwrap_or_else(|_| json!({"error": "failed"}));
    json["message"] = Value::String(error.to_string());
    (
        json.to_string(),
        ToolReport {
            name: name.to_string(),
            network: Some(tool.spec().network),
            ok: false,
            error: Some(error.to_string()),
            origins: Vec::new(),
        },
    )
}

fn origins(output: &ToolOutput) -> Vec<PriceOrigin> {
    let mut found: Vec<PriceOrigin> = Vec::new();
    let mut add = |o: PriceOrigin| {
        if !found.contains(&o) {
            found.push(o);
        }
    };
    match output {
        ToolOutput::PriceItem(item) => {
            if let Some(price) = &item.price {
                add(price.origin);
            }
        }
        ToolOutput::BuildCost(Some(summary)) => {
            summary.slots.iter().filter_map(|s| s.origin).for_each(add);
        }
        ToolOutput::CraftPlan { .. } => add(PriceOrigin::CraftEstimate),
        ToolOutput::SuggestUpgrades(report) => {
            let planned = [&report.expected, &report.conservative]
                .into_iter()
                .flatten()
                .flat_map(|plan| plan.steps.iter().map(|step| &step.suggestion));
            for s in report.suggestions.iter().chain(planned) {
                match &s.source {
                    UpgradeSource::Checked { price: Some(p) }
                    | UpgradeSource::Buy { price: p, .. } => add(p.origin),
                    UpgradeSource::Craft { .. } => add(PriceOrigin::CraftEstimate),
                    UpgradeSource::Checked { price: None } => {}
                }
            }
        }
        _ => {}
    }
    found
}

#[cfg(test)]
mod tests;
