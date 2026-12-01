//! The assistant (plan, Phase 5; ADR 0009; `docs/architecture.md`, "Agent"): the
//! `domain::ToolBackend` over the app state, the chat commands and the player's API key in
//! the OS keyring.
//!
//! Policy:
//!
//! - **Only on a player message.** `agent_send` is the only way in; nothing else (timer,
//!   log line, hotkey, event) starts a turn. One `TurnBudget` per message
//!   ([`agent::run_turn`]).
//! - **One trade search per message at most**, only with trade pricing and "Let the
//!   assistant search trade" both on: [`price_rare_for_agent`] takes the `TradePermit` by
//!   value, so the search spends it, and goes through the pricer's rate limiter without
//!   retries. `build_cost` returns the last result and never starts a run (ADR 0006).
//! - **Read-only.** No tool sends input to the game, reads the clipboard or writes files.
//!   `price_item` of the last checked item reads the shell's `last_check` (its price
//!   check's quote when it has one, so no new search), `NoItem` before any check.
//! - **Same answers as the views.** `suggest_upgrades` is the upgrades view's `report`
//!   (truncated to `limit`), `craft_plan` the Craft view's planner
//!   (`crafting::craft_plan_for_agent`), `guide_next_steps` the guide's
//!   `guide::agent::next_steps` (`guide::agent_next_steps`), `vendor_search_string` the
//!   Upgrades view's vendor search with every term on (`vendor::search_for_agent`; the
//!   agent can't copy it: only the player's click writes the clipboard).
//! - **Game log only with its own opt-in.** Progress reaches a tool output only through
//!   `ProgressPermit::share` (never the character name).
//! - **BYOK.** The key lives in the Windows Credential Manager (`keyring-core` with the
//!   Windows store), never in `settings.json` or the log, and goes only to the provider
//!   (`agent::anthropic::API_URL`). Logs carry counts only, never the key, the prompt or
//!   item text.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use domain::{
    Admission, BoxFuture, CharacterProgress, ItemRef, PricedItem, Rates, ToolBackend, ToolCall,
    ToolError, ToolOutput, TradePermit, TurnLimits,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::settings::Settings;
use crate::{BusyGuard, State, game_log, rare_options};

/// Streamed answer text: `{"kind": "delta", "text": "..."}`.
const MESSAGE_EVENT: &str = "agent-message";
/// A tool ran: `agent::ToolReport` (name, network use, ok, error, price origins).
const TOOL_EVENT: &str = "agent-tool";
/// Suggestions `suggest_upgrades` returns when the call sets no `limit`.
const DEFAULT_UPGRADE_LIMIT: usize = 5;
/// Longest player message accepted.
const MAX_MESSAGE_CHARS: usize = 4000;

/// The assistant's state: the conversation (in memory only, never saved), the run and
/// cancel flags, and the HTTP client.
pub struct Agent {
    client: ::agent::Anthropic,
    conversation: Mutex<::agent::Conversation>,
    busy: AtomicBool,
    cancel: AtomicBool,
}

impl Default for Agent {
    fn default() -> Self {
        Self {
            client: ::agent::Anthropic::default(),
            conversation: Mutex::default(),
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum MessageEvent<'a> {
    Delta { text: &'a str },
}

/// What `agent_send` returns when the answer is complete.
#[derive(Serialize)]
pub struct AgentReply {
    text: String,
    tools: Vec<::agent::ToolReport>,
    /// `end_turn`, `max_tokens` (cut off), `refusal` or `other`.
    stop: &'static str,
}

/// One line of the chat, for a panel that opens after the messages were sent.
#[derive(Serialize)]
pub struct ChatLine {
    role: &'static str,
    text: String,
}

/// Sends the player's message and runs the turn: streamed text as `agent-message`
/// events, each tool as an `agent-tool` event, the full answer as the result.
#[tauri::command]
pub async fn agent_send(
    window: WebviewWindow,
    state: tauri::State<'_, Arc<State>>,
    message: String,
) -> Result<AgentReply, String> {
    let state = state.inner().clone();
    let message = message.trim().to_string();
    if message.is_empty() {
        return Err("Type a question first".into());
    }
    if message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(format!(
            "The message is too long (at most {MAX_MESSAGE_CHARS} characters)"
        ));
    }
    let assistant = &state.agent;
    if assistant.busy.swap(true, Ordering::SeqCst) {
        return Err("The assistant is still answering".into());
    }
    let _busy = BusyGuard(&assistant.busy);
    assistant.cancel.store(false, Ordering::SeqCst);

    let settings = state.settings();
    let key = read_key()
        .await?
        .ok_or("Add your Anthropic API key in the settings first")?;
    let key = ::agent::ApiKey::new(&key)
        .ok_or("The saved API key is not valid; paste it again in the settings")?;
    let provider = assistant.client.with_key(key);
    let limits = TurnLimits::from_settings(settings.trade_enabled, settings.assistant_trade)
        .with_progress_sharing(settings.log_enabled, settings.assistant_share_progress)
        .with_passive_sharing(settings.log_enabled, settings.assistant_share_passives);
    let backend = Backend {
        app: window.app_handle().clone(),
        state: state.clone(),
        settings: settings.clone(),
    };
    let config = ::agent::TurnConfig {
        model: &settings.assistant_model,
        max_tokens: ::agent::DEFAULT_MAX_TOKENS,
        limits,
    };
    let mut events = move |event: ::agent::AgentEvent| match event {
        ::agent::AgentEvent::Text { text } => {
            let _ = window.emit(MESSAGE_EVENT, MessageEvent::Delta { text: &text });
        }
        ::agent::AgentEvent::Tool(report) => {
            let _ = window.emit(TOOL_EVENT, report);
        }
    };

    // A copy: the turn only replaces the stored conversation when it completes.
    let mut conversation = lock(&assistant.conversation).clone();
    let result = ::agent::run_turn(
        &provider,
        &backend,
        &mut conversation,
        &message,
        config,
        &mut events,
        &assistant.cancel,
    )
    .await;
    match result {
        Ok(outcome) => {
            *lock(&assistant.conversation) = conversation;
            let u = outcome.usage;
            log::info!(
                "assistant: {} requests, {} tool calls, tokens in {} out {} (cache read {}, written {})",
                outcome.requests,
                outcome.tools.len(),
                u.input_tokens,
                u.output_tokens,
                u.cache_read_tokens,
                u.cache_write_tokens
            );
            Ok(AgentReply {
                text: outcome.text,
                tools: outcome.tools,
                stop: match outcome.stop {
                    ::agent::StopReason::EndTurn | ::agent::StopReason::ToolUse => "end_turn",
                    ::agent::StopReason::MaxTokens => "max_tokens",
                    ::agent::StopReason::Refusal => "refusal",
                    ::agent::StopReason::Other(_) => "other",
                },
            })
        }
        Err(e) => {
            log::warn!("assistant: turn failed: {}", log_label(&e));
            Err(e.to_string())
        }
    }
}

/// The error kind for the log: provider messages may quote the request, so only their
/// status goes to the file.
fn log_label(e: &::agent::AgentError) -> String {
    match e {
        ::agent::AgentError::Provider(::agent::ProviderError::Api { status, .. }) => {
            format!("provider error {status}")
        }
        ::agent::AgentError::Provider(::agent::ProviderError::Stream(_)) => "stream error".into(),
        other => other.to_string(),
    }
}

/// Stops the running answer before its next chunk or tool.
#[tauri::command]
pub fn agent_cancel(state: tauri::State<'_, Arc<State>>) {
    state.agent.cancel.store(true, Ordering::SeqCst);
}

/// Forgets the conversation (a new chat).
#[tauri::command]
pub fn agent_reset(state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    if state.agent.busy.load(Ordering::SeqCst) {
        return Err("The assistant is still answering; stop it first".into());
    }
    lock(&state.agent.conversation).clear();
    Ok(())
}

/// The chat so far (player messages and answers; tool data is left out).
#[tauri::command]
pub fn get_agent_history(state: tauri::State<'_, Arc<State>>) -> Vec<ChatLine> {
    let conversation = lock(&state.agent.conversation);
    let mut lines: Vec<ChatLine> = Vec::new();
    for message in conversation.messages() {
        if message.starts_turn() {
            lines.push(ChatLine {
                role: "user",
                text: message.text(),
            });
        } else if message.role == ::agent::Role::Assistant {
            let text = message.text();
            if text.trim().is_empty() {
                continue;
            }
            // Text before and after tools is one answer.
            match lines.last_mut() {
                Some(last) if last.role == "assistant" => {
                    last.text.push_str("\n\n");
                    last.text.push_str(&text);
                }
                _ => lines.push(ChatLine {
                    role: "assistant",
                    text,
                }),
            }
        }
    }
    lines
}

/// Saves the player's key in the Windows Credential Manager.
#[tauri::command]
pub async fn set_api_key(key: String) -> Result<(), String> {
    let key =
        ::agent::ApiKey::new(&key).ok_or("Paste the whole key, without spaces or line breaks")?;
    tauri::async_runtime::spawn_blocking(move || key_store::set(key.expose()))
        .await
        .map_err(|_| "could not save the key".to_string())?
}

/// Deletes the key from the Windows Credential Manager.
#[tauri::command]
pub async fn clear_api_key() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(key_store::delete)
        .await
        .map_err(|_| "could not delete the key".to_string())?
}

/// Whether a key is saved (never the key itself).
#[tauri::command]
pub async fn has_api_key() -> Result<bool, String> {
    Ok(read_key().await?.is_some())
}

/// Opens the provider's API keys page in the browser (a fixed URL, never one from the
/// webview).
#[tauri::command]
pub fn open_api_key_page() -> Result<(), String> {
    open_in_browser(::agent::anthropic::KEYS_PAGE)
}

pub(crate) fn open_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    // Not waited on: explorer.exe returns 1 even when it opened the page.
    std::process::Command::new(program)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not open the browser: {e}"))
}

/// Opens the support page in the browser (a fixed URL, never one from the webview). Only
/// called from the player's click on the Settings link.
#[tauri::command]
pub fn open_support_page() -> Result<(), String> {
    open_in_browser(SUPPORT_PAGE)
}

const SUPPORT_PAGE: &str = "https://buymeacoffee.com/delehner";

async fn read_key() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(key_store::get)
        .await
        .map_err(|_| "could not read the key".to_string())?
}

/// The key in the OS keyring: a generic credential `anthropic-api-key.exiled`, local to
/// this machine (not roaming). Error messages never carry the key.
mod key_store {
    #[cfg(windows)]
    mod imp {
        use std::collections::HashMap;
        use std::sync::Arc;

        use keyring_core::{CredentialStore, Entry, Error};

        const SERVICE: &str = "exiled";
        const USER: &str = "anthropic-api-key";

        fn entry() -> Result<Entry, String> {
            let store: Arc<CredentialStore> =
                windows_native_keyring_store::Store::new().map_err(|e| describe("open", &e))?;
            let modifiers = HashMap::from([("persistence", "Local")]);
            Entry::new_in_store_with_modifiers(&store, SERVICE, USER, &modifiers)
                .map_err(|e| describe("open", &e))
        }

        /// Without the error's payload (`BadEncoding` holds the secret's bytes).
        fn describe(action: &str, e: &Error) -> String {
            let why = match e {
                Error::NoStorageAccess(_) => "access denied",
                Error::NoEntry => "no key saved",
                Error::TooLong(..) => "the key is too long",
                Error::BadEncoding(_) | Error::BadDataFormat(..) => "the saved key is unreadable",
                _ => "Windows Credential Manager error",
            };
            format!("could not {action} the API key: {why}")
        }

        pub fn get() -> Result<Option<String>, String> {
            match entry()?.get_password() {
                Ok(key) => Ok(Some(key)),
                Err(Error::NoEntry) => Ok(None),
                Err(e) => Err(describe("read", &e)),
            }
        }

        pub fn set(key: &str) -> Result<(), String> {
            entry()?.set_password(key).map_err(|e| describe("save", &e))
        }

        pub fn delete() -> Result<(), String> {
            match entry()?.delete_credential() {
                Ok(()) | Err(Error::NoEntry) => Ok(()),
                Err(e) => Err(describe("delete", &e)),
            }
        }
    }

    // The app ships for Windows only; elsewhere (a Linux dev build) there is no store.
    #[cfg(not(windows))]
    mod imp {
        const UNSUPPORTED: &str = "the API key can only be saved on Windows";

        pub fn get() -> Result<Option<String>, String> {
            Ok(None)
        }

        pub fn set(_key: &str) -> Result<(), String> {
            Err(UNSUPPORTED.into())
        }

        pub fn delete() -> Result<(), String> {
            Ok(())
        }
    }

    pub use imp::{delete, get, set};
}

/// The tools over the app state, with the settings of the message.
struct Backend {
    app: AppHandle,
    state: Arc<State>,
    settings: Settings,
}

impl ToolBackend for Backend {
    fn call<'a>(
        &'a self,
        call: &'a ToolCall,
        admission: Admission,
    ) -> BoxFuture<'a, Result<ToolOutput, ToolError>> {
        Box::pin(async move {
            let Admission {
                trade,
                progress,
                passives,
            } = admission;
            match call {
                ToolCall::PriceItem { item } => self
                    .price_item(item, trade)
                    .await
                    .map(ToolOutput::PriceItem),
                ToolCall::BuildSummary {} => {
                    let profile = self
                        .build(passives.is_some())
                        .await?
                        .profile()
                        .for_provider(self.state.builds.header_from_log(), progress.is_some());
                    let progress = self.shared_progress(progress, passives);
                    Ok(ToolOutput::BuildSummary { profile, progress })
                }
                ToolCall::BuildCost {} => {
                    Ok(ToolOutput::BuildCost(self.state.builds.cost_summary()))
                }
                ToolCall::SlotTargets { slot } => {
                    let targets = self.build(passives.is_some()).await?.profile().slots;
                    let Some(slot) = slot else {
                        return Ok(ToolOutput::SlotTargets(targets));
                    };
                    let targets: Vec<_> = targets
                        .into_iter()
                        .filter(|t| t.slots.iter().any(|s| s.eq_ignore_ascii_case(slot)))
                        .collect();
                    if targets.is_empty() {
                        return Err(ToolError::UnknownSlot { slot: slot.clone() });
                    }
                    Ok(ToolOutput::SlotTargets(targets))
                }
                ToolCall::CraftPlan { slot } => {
                    crate::crafting::craft_plan_for_agent(&self.app, &self.state, slot.clone())
                        .await
                }
                ToolCall::SuggestUpgrades {
                    slot,
                    budget_divines,
                    limit,
                } => {
                    // Stopped by the chat's Stop, like the rest of the turn.
                    let stopped = || {
                        self.state
                            .agent
                            .cancel
                            .load(Ordering::SeqCst)
                            .then_some(crate::upgrades::REPORT_CANCELLED)
                    };
                    let mut report = crate::upgrades::report(
                        &self.app,
                        &self.state,
                        *budget_divines,
                        slot.clone(),
                        &stopped,
                    )
                    .await
                    .map_err(upgrade_error)?;
                    report
                        .suggestions
                        .truncate(limit.map_or(DEFAULT_UPGRADE_LIMIT, usize::from));
                    // The model reads the English; the codes are for the overlay only.
                    report.english_only();
                    Ok(ToolOutput::SuggestUpgrades(Box::new(report)))
                }
                ToolCall::GuideNextSteps { level, count } => {
                    // The log's progress only through the message's `ProgressPermit`.
                    let live_tree = passives.is_some();
                    let shared = self.shared_progress(progress, passives);
                    crate::guide::agent_next_steps(&self.state, *level, *count, shared, live_tree)
                        .await
                }
                ToolCall::VendorSearchString { preset } => {
                    crate::vendor::search_for_agent(&self.state, *preset).await
                }
            }
        })
    }
}

impl Backend {
    /// The progress that may go to the provider: level and zone through the
    /// `ProgressPermit`, the passive changes through the `PassivePermit` (a separate opt-in).
    fn shared_progress(
        &self,
        progress: Option<domain::tools::ProgressPermit>,
        passives: Option<domain::tools::PassivePermit>,
    ) -> Option<domain::tools::SharedProgress> {
        let shared = progress.and_then(|permit| self.log_progress().map(|p| permit.share(&p)));
        match passives {
            Some(permit) => permit.attach(shared, self.state.passives.recent_changes()),
            None => shared,
        }
    }

    /// The build the tools read; the live passive tree only when `shared` (a
    /// `PassivePermit` was granted).
    async fn build(&self, shared: bool) -> Result<Arc<build::Build>, ToolError> {
        self.state
            .builds
            .active_for_provider(shared)
            .await
            .map_err(|message| ToolError::Failed { message })?
            .ok_or(ToolError::NoBuild)
    }

    /// Level, class/ascendancy and zone from the game log, without the character name.
    /// Only reaches the provider through a `ProgressPermit`.
    fn log_progress(&self) -> Option<CharacterProgress> {
        match self.state.game_log.status() {
            game_log::LogStatus::Watching(snapshot) => {
                let p = snapshot.progress;
                Some(CharacterProgress {
                    class: p.class,
                    level: p.level,
                    area: p.area,
                    area_level: p.area_level,
                    ..CharacterProgress::default()
                })
            }
            _ => None,
        }
    }

    async fn price_item(
        &self,
        item: &ItemRef,
        trade: Option<TradePermit>,
    ) -> Result<PricedItem, ToolError> {
        // `base_value` in the league's base currency, from the poe2scout snapshot.
        let snapshot = self.state.pricer.rates_snapshot().await;
        let rates = || snapshot.as_deref().map(|r| r as &dyn Rates);
        let item = match item {
            ItemRef::LastChecked => {
                let check = self.state.last_checked().ok_or(ToolError::NoItem)?;
                // Already priced by the player's price check: no new request.
                if let Some(price) = check.price(rates()) {
                    return Ok(priced(&check.item, Some(price), None));
                }
                check.item
            }
            ItemRef::Slot { slot } => self
                .build(false)
                .await?
                .equipped_items()
                .into_iter()
                .find(|e| e.slots.iter().any(|s| s.eq_ignore_ascii_case(slot)))
                .and_then(|e| e.item)
                .ok_or_else(|| ToolError::UnknownSlot { slot: slot.clone() })?,
            ItemRef::Text { text } => item_parser::parse(text).map_err(|_| ToolError::Failed {
                message: "that text is not a Path of Exile item: copy it in the game \
                              with Ctrl+C and paste it whole"
                    .into(),
            })?,
        };
        use item_parser::Rarity;
        match item.rarity {
            Rarity::Normal | Rarity::Magic | Rarity::Rare => {
                // The budget gives a permit only with trade pricing and assistant trade
                // searches on, to the first price_item of the message.
                let Some(permit) = trade else {
                    return Err(ToolError::TradeNotAllowed);
                };
                let quote =
                    price_rare_for_agent(&self.state, &item, &self.settings, permit).await?;
                Ok(priced(&item, Some(quote.to_price(rates())), None))
            }
            _ => match self.state.pricer.price(&item).await {
                Ok(Some(quote)) if item.rarity == Rarity::Unique => Ok(priced(
                    &item,
                    Some(quote.to_price(rates())),
                    Some(
                        "this is poe2scout's floor price for the unique by name, whatever its \
                         rolls; a copy with good rolls is worth more and needs a trade search"
                            .into(),
                    ),
                )),
                Ok(Some(quote)) => Ok(priced(&item, Some(quote.to_price(rates())), None)),
                Ok(None) => Ok(priced(
                    &item,
                    None,
                    Some("no price data for this item yet".into()),
                )),
                Err(e) => Err(ToolError::Failed {
                    message: e.to_string(),
                }),
            },
        }
    }
}

/// The agent's trade search: one search and one fetch through the pricer's rate limiter,
/// no retry. Takes the message's `TradePermit` by value, so it is spent here.
async fn price_rare_for_agent(
    state: &State,
    item: &item_parser::Item,
    settings: &Settings,
    // Moved in and never given back: one permit, one search.
    _permit: TradePermit,
) -> Result<pricing::Quote, ToolError> {
    if !settings.trade_enabled {
        return Err(ToolError::TradeNotAllowed);
    }
    state
        .pricer
        .price_rare(item, rare_options(settings))
        .await
        .map_err(|e| match e {
            pricing::Error::RateLimited { wait_secs } | pricing::Error::Cooldown { wait_secs } => {
                ToolError::RateLimited { wait_secs }
            }
            other => ToolError::Failed {
                message: other.to_string(),
            },
        })
}

fn priced(
    item: &item_parser::Item,
    price: Option<domain::Price>,
    note: Option<String>,
) -> PricedItem {
    PricedItem {
        name: item.name.clone().unwrap_or_else(|| item.base_type.clone()),
        base_type: item.base_type.clone(),
        item_class: item.item_class.clone(),
        rarity: serde_json::to_value(item.rarity)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
        price,
        note,
    }
}

/// The upgrades report's errors as tool errors the model can act on.
fn upgrade_error(message: String) -> ToolError {
    if message.starts_with("Import a build") {
        ToolError::NoBuild
    } else {
        ToolError::Failed { message }
    }
}
