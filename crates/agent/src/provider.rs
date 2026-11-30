//! The provider-neutral conversation model and the [`LlmProvider`] trait. Anthropic is
//! the first implementation ([`crate::anthropic`]); others (OpenAI, Google, a local
//! Ollama) can come later behind the same trait without touching the tool loop.

use std::sync::atomic::AtomicBool;

use domain::{BoxFuture, ToolSpec};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// One content block of a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(String),
    /// The model asks for a tool. `input` is the raw JSON object; the loop parses it into
    /// a typed [`domain::ToolCall`].
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    /// The answer to a [`Block::ToolUse`], as JSON text.
    ToolResult {
        tool_use_id: String,
        content: String,
        is_error: bool,
    },
    /// A provider block that must go back to the provider unchanged and is never shown
    /// (Anthropic: `thinking` with its signature, `redacted_thinking`, `fallback`).
    Opaque(Value),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub role: Role,
    pub content: Vec<Block>,
}

impl Message {
    pub fn user_text(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: vec![Block::Text(text.into())],
        }
    }

    /// A user message that the player typed (not tool results): where a turn starts.
    pub fn starts_turn(&self) -> bool {
        self.role == Role::User && matches!(self.content.first(), Some(Block::Text(_)))
    }

    /// The text blocks joined, as shown to the player.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|b| match b {
                Block::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }
}

/// One model request.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub tools: &'a [ToolSpec],
    pub messages: &'a [Message],
    pub max_tokens: u32,
    /// `false` once the turn's tool budget is spent: the model must answer in text.
    pub tools_allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    ToolUse,
    MaxTokens,
    Refusal,
    Other(String),
}

impl StopReason {
    pub fn parse(s: &str) -> Self {
        match s {
            "end_turn" | "stop_sequence" => Self::EndTurn,
            "tool_use" => Self::ToolUse,
            "max_tokens" | "model_context_window_exceeded" => Self::MaxTokens,
            "refusal" => Self::Refusal,
            other => Self::Other(other.to_string()),
        }
    }
}

/// Token counts of one request (or a turn, summed). Logged as numbers only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

impl Usage {
    pub fn add(&mut self, other: Usage) {
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
        self.cache_read_tokens += other.cache_read_tokens;
        self.cache_write_tokens += other.cache_write_tokens;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub content: Vec<Block>,
    pub stop: StopReason,
    pub usage: Usage,
}

/// Why a provider request failed. Messages are for the player: they never contain the
/// API key, the prompt or the provider's URL.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("no API key: add your key in the settings")]
    MissingKey,
    #[error("the API key was refused: check it in the settings")]
    InvalidKey,
    #[error("the API key has no access to this model or feature")]
    PermissionDenied,
    #[error("the AI provider's rate limit was reached{}", retry_text(*.retry_after_secs))]
    RateLimited { retry_after_secs: Option<u64> },
    #[error("the AI provider is overloaded; try again in a moment")]
    Overloaded,
    #[error("could not reach the AI provider: {0}")]
    Network(String),
    #[error("the AI provider refused the request ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("the AI provider's answer was cut off: {0}")]
    Stream(String),
    #[error("cancelled")]
    Cancelled,
}

fn retry_text(secs: Option<u64>) -> String {
    secs.map(|s| format!("; try again in {s}s"))
        .unwrap_or_default()
}

/// A chat model with tool calling and streamed text.
pub trait LlmProvider: Send + Sync {
    /// Sends one request. Text is passed to `on_text` as it streams; the assembled
    /// response (text, tool calls, opaque blocks) is returned at the end. Stops with
    /// [`ProviderError::Cancelled`] soon after `cancel` is set.
    fn complete<'a>(
        &'a self,
        request: Request<'a>,
        on_text: &'a mut (dyn FnMut(&str) + Send),
        cancel: &'a AtomicBool,
    ) -> BoxFuture<'a, Result<Response, ProviderError>>;
}
