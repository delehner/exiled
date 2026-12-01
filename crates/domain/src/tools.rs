//! The agent's tools: every feature exposed as one typed, read-only function, plus the
//! per-message budget that keeps the agent inside the GGG policy.
//!
//! Rules (ADR 0009, `docs/architecture.md`, "Agent tools"):
//!
//! - **Read-only.** No tool sends input to the game, reads the clipboard or the screen,
//!   or writes game files. The item a tool prices is the last one the player checked with
//!   the hotkey, an item of the build, or text the player pasted in the chat.
//! - **Only inside a user message.** The agent runs only when the player sends a message;
//!   a [`TurnBudget`] is created for that message and dropped with it. No timer, event or
//!   log line starts the agent or a tool.
//! - **Trade searches need a [`TradePermit`].** Only a [`TurnBudget`] hands one out: at
//!   most one per message ([`TurnLimits::trade_search`]; none unless the player turned on both
//!   trade pricing and "Let the assistant search trade"), and the search
//!   still goes through the pricer's rate limiter, without retries. Without a permit a
//!   trade tool answers from cache or with [`ToolError::TradeNotAllowed`]. Build pricing
//!   (N searches, ADR 0006) is never started by a tool: `build_cost` returns the last
//!   result and the UI offers the "Price this build" button.
//! - **Game log only with its own opt-in.** Nothing from `Client.txt` leaves the machine
//!   (CLAUDE.md) except, when the player turned on "Share level and zone with the AI
//!   provider" (off by default), the level, class/ascendancy and current zone/area level
//!   ([`CharacterProgress`], never the character name). Only tools that use progress
//!   ([`ToolSpec::uses_progress`]) get a [`ProgressPermit`], and only then. A tool output
//!   can only carry progress as [`SharedProgress`], which only [`ProgressPermit::share`]
//!   creates. Without the permit, `guide_next_steps` derives its steps only from the level
//!   the player stated or the build's level, **never** from a cached `GuidePosition`
//!   computed from the log.
//! - **Bounded.** At most [`TurnLimits::max_tool_calls`] tool calls per message.

use serde::{Deserialize, Serialize};

use crate::BoxFuture;
use crate::build::{BuildProfile, SlotTarget};
use crate::craft::CraftPlanSummary;
use crate::guide::GuideStep;
use crate::price::{BuildCostSummary, Price};
use crate::progress::{CharacterProgress, PassiveChange};
use crate::upgrade::UpgradeReport;
use crate::vendor::{VendorPreset, VendorSearch};

/// What a tool may reach beyond the app's memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkUse {
    /// App state only (build, last check, cached results, `data/`).
    Local,
    /// The poe2scout snapshot, refreshed at most once per `pricing::Config::refresh`.
    Aggregated,
    /// May send one trade search and one fetch, with a [`TradePermit`].
    Trade,
}

/// The tools, one per feature function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolName {
    PriceItem,
    BuildSummary,
    BuildCost,
    SlotTargets,
    CraftPlan,
    SuggestUpgrades,
    GuideNextSteps,
    VendorSearchString,
}

impl ToolName {
    pub const ALL: [ToolName; 8] = [
        ToolName::PriceItem,
        ToolName::BuildSummary,
        ToolName::BuildCost,
        ToolName::SlotTargets,
        ToolName::CraftPlan,
        ToolName::SuggestUpgrades,
        ToolName::GuideNextSteps,
        ToolName::VendorSearchString,
    ];

    /// Name, description, JSON schema and network use, as sent to the LLM provider.
    pub fn spec(self) -> ToolSpec {
        match self {
            ToolName::PriceItem => ToolSpec {
                name: "price_item",
                description: "Price one item: the last item the player price-checked, an \
                    item of the imported build (by slot), or item text the player pasted. \
                    Currency, uniques and gems use poe2scout; rare items need a trade \
                    search, allowed at most once per player message and only when the \
                    player enabled it.",
                input_schema: r#"{"type":"object","properties":{"item":{"oneOf":[{"type":"object","properties":{"kind":{"const":"last_checked"}},"required":["kind"]},{"type":"object","properties":{"kind":{"const":"slot"},"slot":{"type":"string"}},"required":["kind","slot"]},{"type":"object","properties":{"kind":{"const":"text"},"text":{"type":"string"}},"required":["kind","text"]}]}},"required":["item"]}"#,
                network: NetworkUse::Trade,
                uses_progress: false,
            },
            ToolName::BuildSummary => ToolSpec {
                name: "build_summary",
                description: "The imported Path of Building build: class, ascendancy, \
                    main skill and the item in each slot.",
                input_schema: r#"{"type":"object","properties":{}}"#,
                network: NetworkUse::Local,
                uses_progress: true,
            },
            ToolName::BuildCost => ToolSpec {
                name: "build_cost",
                description: "The last build price (budget, recommended and ideal per slot \
                    and in total). The totals are compared on the slots priced in all three \
                    tiers (`not_compared` slots left out); `*_own` are each tier's own sum \
                    and are not comparable across tiers. Never starts a new pricing run; if there is none, tell \
                    the player to click \"Price this build\".",
                input_schema: r#"{"type":"object","properties":{}}"#,
                network: NetworkUse::Local,
                uses_progress: false,
            },
            ToolName::SlotTargets => ToolSpec {
                name: "slot_targets",
                description: "What the build wants in each slot (or one slot): base, item \
                    class and the minimum value of each stat.",
                input_schema: r#"{"type":"object","properties":{"slot":{"type":"string"}}}"#,
                network: NetworkUse::Local,
                uses_progress: false,
            },
            ToolName::CraftPlan => ToolSpec {
                name: "craft_plan",
                description: "A craft plan for a slot of the build: method, steps, chance \
                    per attempt and expected cost with p50/p90, from live currency prices. \
                    Probabilities are estimates; `timed_out` means the search stopped \
                    early and a cheaper plan may exist.",
                input_schema: r#"{"type":"object","properties":{"slot":{"type":"string"}},"required":["slot"]}"#,
                network: NetworkUse::Aggregated,
                uses_progress: false,
            },
            ToolName::SuggestUpgrades => ToolSpec {
                name: "suggest_upgrades",
                description: "Upgrades for the build ranked by gain per divine, from the \
                    last checked item, the last build price and craft plans, plus the \
                    build-wide plan for a budget (which slot to invest in first, with the \
                    chance it fits the budget, expected and conservative). Optional \
                    budget in divines and slot filter. Never starts a trade search.",
                input_schema: r#"{"type":"object","properties":{"slot":{"type":"string"},"budget_divines":{"type":"number","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":10}}}"#,
                network: NetworkUse::Aggregated,
                uses_progress: false,
            },
            ToolName::GuideNextSteps => ToolSpec {
                name: "guide_next_steps",
                description: "The next steps of the build guide (passives, gems, gear) \
                    for a character level. With the player's game log sharing on, the \
                    character's level and zone are used; otherwise pass the level the \
                    player told you, or the build's level is used.",
                input_schema: r#"{"type":"object","properties":{"level":{"type":"integer","minimum":1,"maximum":100},"count":{"type":"integer","minimum":1,"maximum":10}}}"#,
                network: NetworkUse::Local,
                uses_progress: true,
            },
            ToolName::VendorSearchString => ToolSpec {
                name: "vendor_search_string",
                description: "A search string for the game's vendor window, built from the \
                    build: preset \"upgrades\" (stats the build wants, movement speed, \
                    resistances, its base types) or \"crafting_bases\" (the build's bases, \
                    normal or magic, at the item level the crafting planner needs). The \
                    player copies it with the Copy button in the Upgrades view and pastes \
                    it in the vendor's search box; the game highlights the matches. You \
                    can't copy or type it for them.",
                input_schema: r#"{"type":"object","properties":{"preset":{"enum":["upgrades","crafting_bases"]}}}"#,
                network: NetworkUse::Local,
                uses_progress: false,
            },
        }
    }
}

/// A tool as described to the LLM provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON Schema of the input object.
    pub input_schema: &'static str,
    pub network: NetworkUse,
    /// The tool may include the character's progress from the game log (with a
    /// [`ProgressPermit`] only).
    pub uses_progress: bool,
}

/// Which item `price_item` prices. Never the clipboard: the agent can't trigger a read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemRef {
    /// The last item the player checked with the hotkey.
    LastChecked,
    /// The build's item in this PoB slot.
    Slot { slot: String },
    /// Item text the player pasted in the chat.
    Text { text: String },
}

/// One tool call with typed input, as parsed from the provider's tool-use block
/// (`{"name": "...", "input": {...}}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "name", content = "input", rename_all = "snake_case")]
pub enum ToolCall {
    PriceItem {
        item: ItemRef,
    },
    BuildSummary {},
    BuildCost {},
    SlotTargets {
        #[serde(default)]
        slot: Option<String>,
    },
    CraftPlan {
        slot: String,
    },
    SuggestUpgrades {
        #[serde(default)]
        slot: Option<String>,
        #[serde(default)]
        budget_divines: Option<f64>,
        #[serde(default)]
        limit: Option<u8>,
    },
    GuideNextSteps {
        #[serde(default)]
        level: Option<u32>,
        #[serde(default)]
        count: Option<u8>,
    },
    /// Without a preset: [`VendorPreset::Upgrades`].
    VendorSearchString {
        #[serde(default)]
        preset: Option<VendorPreset>,
    },
}

impl ToolCall {
    pub fn name(&self) -> ToolName {
        match self {
            ToolCall::PriceItem { .. } => ToolName::PriceItem,
            ToolCall::BuildSummary {} => ToolName::BuildSummary,
            ToolCall::BuildCost {} => ToolName::BuildCost,
            ToolCall::SlotTargets { .. } => ToolName::SlotTargets,
            ToolCall::CraftPlan { .. } => ToolName::CraftPlan,
            ToolCall::SuggestUpgrades { .. } => ToolName::SuggestUpgrades,
            ToolCall::GuideNextSteps { .. } => ToolName::GuideNextSteps,
            ToolCall::VendorSearchString { .. } => ToolName::VendorSearchString,
        }
    }
}

/// An item and its price, as `price_item` returns it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PricedItem {
    pub name: String,
    pub base_type: String,
    pub item_class: Option<String>,
    pub rarity: String,
    /// `None` when not priced; `note` says why.
    pub price: Option<Price>,
    pub note: Option<String>,
}

/// A tool's result, serialized to JSON for the model.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tool", content = "result", rename_all = "snake_case")]
pub enum ToolOutput {
    PriceItem(PricedItem),
    BuildSummary {
        profile: BuildProfile,
        /// Only with a [`ProgressPermit`].
        progress: Option<SharedProgress>,
    },
    BuildCost(Option<BuildCostSummary>),
    SlotTargets(Vec<SlotTarget>),
    CraftPlan {
        plan: Box<CraftPlanSummary>,
        /// The time budget ran out (or the plan was stopped) before every strategy was
        /// priced: `plan` is the best found so far, and a cheaper one may exist.
        timed_out: bool,
    },
    /// Same report the upgrades view shows for the same budget and slot.
    SuggestUpgrades(Box<UpgradeReport>),
    GuideNextSteps {
        /// Without a [`ProgressPermit`], from the player-stated level or the build's level
        /// only.
        steps: Vec<GuideStep>,
        /// Only with a [`ProgressPermit`].
        progress: Option<SharedProgress>,
    },
    /// The same string the Upgrades view's "Vendor" section copies.
    VendorSearchString(Box<VendorSearch>),
}

/// Why a tool call gave no result. Sent back to the model as the tool's error, so it can
/// tell the player what to do.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum ToolError {
    #[error("tool call limit for this message reached")]
    TooManyCalls,
    #[error(
        "a trade search is not allowed now (one per player message, and only with trade \
         pricing and assistant trade searches on)"
    )]
    TradeNotAllowed,
    #[error("trade rate limit reached; try again in {wait_secs}s")]
    RateLimited { wait_secs: u64 },
    #[error("no build imported")]
    NoBuild,
    #[error("no item checked yet")]
    NoItem,
    #[error("the build has no item in slot {slot}")]
    UnknownSlot { slot: String },
    #[error("{message}")]
    Failed { message: String },
}

/// Limits for one user message. Built only from the settings, so a caller can't hand
/// out more than the player allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnLimits {
    max_tool_calls: u8,
    trade_search: bool,
    share_progress: bool,
    share_passives: bool,
}

impl TurnLimits {
    pub const MAX_TOOL_CALLS: u8 = 8;

    /// The limits for a message, from the settings: one trade search only when trade
    /// pricing and "Let the assistant search trade" are both on.
    pub fn from_settings(trade_enabled: bool, assistant_trade: bool) -> Self {
        Self {
            max_tool_calls: Self::MAX_TOOL_CALLS,
            trade_search: trade_enabled && assistant_trade,
            share_progress: false,
            share_passives: false,
        }
    }

    /// Allows the progress tools to include level, class/ascendancy and zone, when the
    /// player turned on both the game log and sharing it with the AI provider.
    pub fn with_progress_sharing(mut self, log_enabled: bool, share_with_provider: bool) -> Self {
        self.share_progress = log_enabled && share_with_provider;
        self
    }

    /// Allows the progress tools to include the names of the last passives allocated or
    /// refunded and the live passive tree, when the player turned on both the game log and
    /// its own setting for sharing passive changes with the AI provider (separate from
    /// sharing level and zone).
    pub fn with_passive_sharing(mut self, log_enabled: bool, share_with_provider: bool) -> Self {
        self.share_passives = log_enabled && share_with_provider;
        self
    }

    /// Lowers the tool call limit (never above [`TurnLimits::MAX_TOOL_CALLS`]).
    pub fn with_max_tool_calls(mut self, max: u8) -> Self {
        self.max_tool_calls = max.min(Self::MAX_TOOL_CALLS);
        self
    }

    pub fn max_tool_calls(&self) -> u8 {
        self.max_tool_calls
    }

    pub fn trade_search(&self) -> bool {
        self.trade_search
    }

    pub fn share_progress(&self) -> bool {
        self.share_progress
    }

    pub fn share_passives(&self) -> bool {
        self.share_passives
    }
}

/// Permission for one trade search (one search + one fetch). Not `Clone`, not
/// deserializable, and only [`TurnBudget::admit`] creates one, so a trade search by the
/// agent can always be traced to a player message. The shell's function that prices an
/// item for the agent takes it **by value** (#66), so it is spent by the search. It goes
/// to the first `price_item` call of the message; the system prompt says so, so the
/// model picks that call with care.
#[derive(Debug, PartialEq, Eq)]
pub struct TradePermit {
    _private: (),
}

/// Permission to include the character's progress (level, class/ascendancy, zone/area
/// level from the game log) in one tool output. Same construction rules as
/// [`TradePermit`]: only [`TurnBudget::admit`] creates one, for a tool with
/// [`ToolSpec::uses_progress`], when the player opted in.
#[derive(Debug, PartialEq, Eq)]
pub struct ProgressPermit {
    _private: (),
}

impl ProgressPermit {
    /// The progress fields allowed to leave the machine ([`CharacterProgress`] has no
    /// character name). The only way to build a [`SharedProgress`] from progress; spends
    /// the permit. Passive changes are never shared here: they need a [`PassivePermit`].
    pub fn share(self, progress: &CharacterProgress) -> SharedProgress {
        SharedProgress(CharacterProgress {
            passive_changes: Vec::new(),
            ..progress.clone()
        })
    }
}

/// Permission to include the names of the last passives allocated or refunded (from the
/// game log) in one tool output, and to let the tool read the live passive tree. Its own
/// opt-in, separate from [`ProgressPermit`]: only [`TurnBudget::admit`] creates one, for a
/// tool with [`ToolSpec::uses_progress`], when the player turned on the game log and
/// "Share passive changes with the AI provider".
#[derive(Debug, PartialEq, Eq)]
pub struct PassivePermit {
    _private: (),
}

impl PassivePermit {
    /// Adds `changes` to `shared` (or makes progress with only them); `None` when there
    /// is nothing to say. The only way to put passive changes in a [`SharedProgress`].
    pub fn attach(
        self,
        shared: Option<SharedProgress>,
        changes: Vec<PassiveChange>,
    ) -> Option<SharedProgress> {
        if changes.is_empty() {
            return shared;
        }
        let mut progress = shared.map(|s| s.0).unwrap_or_default();
        progress.passive_changes = changes;
        Some(SharedProgress(progress))
    }
}

/// Character progress cleared to go to the AI provider. Private field, no
/// `Deserialize`: only [`ProgressPermit::share`] creates one, so log data can't reach a
/// tool output without the player's opt-in. Serializes as the inner progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct SharedProgress(CharacterProgress);

impl SharedProgress {
    pub fn progress(&self) -> &CharacterProgress {
        &self.0
    }
}

/// What [`TurnBudget::admit`] grants a call.
#[derive(Debug, PartialEq, Eq)]
pub struct Admission {
    /// Present only for a trade tool while the message still has a trade search left.
    pub trade: Option<TradePermit>,
    /// Present only for a progress tool while the player shares progress.
    pub progress: Option<ProgressPermit>,
    /// Present only for a progress tool while the player shares passive changes.
    pub passives: Option<PassivePermit>,
}

/// The tool budget of one user message. Create it when the player sends a message, pass
/// every call through [`TurnBudget::admit`] before running it, drop it with the reply.
#[derive(Debug)]
pub struct TurnBudget {
    calls_left: u8,
    trade_left: u8,
    share_progress: bool,
    share_passives: bool,
}

impl TurnBudget {
    pub fn for_user_message(limits: TurnLimits) -> Self {
        Self {
            calls_left: limits.max_tool_calls,
            trade_left: u8::from(limits.trade_search),
            share_progress: limits.share_progress,
            share_passives: limits.share_passives,
        }
    }

    /// Counts the call against the budget. A trade tool gets the message's trade permit
    /// if it is still unused (it is spent even if the tool ends up not searching, e.g. a
    /// unique priced by poe2scout).
    pub fn admit(&mut self, call: &ToolCall) -> Result<Admission, ToolError> {
        if self.calls_left == 0 {
            return Err(ToolError::TooManyCalls);
        }
        self.calls_left -= 1;
        let trade = if call.name().spec().network == NetworkUse::Trade && self.trade_left > 0 {
            self.trade_left -= 1;
            Some(TradePermit { _private: () })
        } else {
            None
        };
        let progress = (self.share_progress && call.name().spec().uses_progress)
            .then_some(ProgressPermit { _private: () });
        let passives = (self.share_passives && call.name().spec().uses_progress)
            .then_some(PassivePermit { _private: () });
        Ok(Admission {
            trade,
            progress,
            passives,
        })
    }

    pub fn calls_left(&self) -> u8 {
        self.calls_left
    }

    pub fn trade_searches_left(&self) -> u8 {
        self.trade_left
    }
}

/// Runs tool calls against the app state. Implemented by the Tauri shell
/// (`src-tauri/src/agent.rs`), which owns the pricer, the build and the last check; the
/// agent crate only sees this trait. An implementation must not start a trade search
/// without `admission.trade`, nor a build pricing run at all.
pub trait ToolBackend: Send + Sync {
    fn call<'a>(
        &'a self,
        call: &'a ToolCall,
        admission: Admission,
    ) -> BoxFuture<'a, Result<ToolOutput, ToolError>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_schema_is_a_json_object_and_names_match() {
        for tool in ToolName::ALL {
            let spec = tool.spec();
            let schema: serde_json::Value = serde_json::from_str(spec.input_schema)
                .unwrap_or_else(|e| panic!("{}: {e}", spec.name));
            assert_eq!(schema["type"], "object", "{}", spec.name);
            let as_json = serde_json::to_value(tool).unwrap();
            assert_eq!(as_json, spec.name);
        }
    }

    #[test]
    fn only_price_item_can_reach_trade() {
        let trade: Vec<_> = ToolName::ALL
            .into_iter()
            .filter(|t| t.spec().network == NetworkUse::Trade)
            .collect();
        assert_eq!(trade, [ToolName::PriceItem]);
    }

    #[test]
    fn parses_provider_tool_calls() {
        let call: ToolCall = serde_json::from_str(
            r#"{"name":"price_item","input":{"item":{"kind":"slot","slot":"Helmet"}}}"#,
        )
        .unwrap();
        assert_eq!(
            call,
            ToolCall::PriceItem {
                item: ItemRef::Slot {
                    slot: "Helmet".into()
                }
            }
        );
        let call: ToolCall =
            serde_json::from_str(r#"{"name":"build_summary","input":{}}"#).unwrap();
        assert_eq!(call.name(), ToolName::BuildSummary);
        let call: ToolCall =
            serde_json::from_str(r#"{"name":"suggest_upgrades","input":{"budget_divines":2}}"#)
                .unwrap();
        assert_eq!(
            call,
            ToolCall::SuggestUpgrades {
                slot: None,
                budget_divines: Some(2.0),
                limit: None
            }
        );
        let call: ToolCall = serde_json::from_str(
            r#"{"name":"vendor_search_string","input":{"preset":"crafting_bases"}}"#,
        )
        .unwrap();
        assert_eq!(
            call,
            ToolCall::VendorSearchString {
                preset: Some(VendorPreset::CraftingBases)
            }
        );
        let call: ToolCall =
            serde_json::from_str(r#"{"name":"vendor_search_string","input":{}}"#).unwrap();
        assert_eq!(call, ToolCall::VendorSearchString { preset: None });
    }

    #[test]
    fn rejects_unknown_tools_and_bad_inputs() {
        assert!(serde_json::from_str::<ToolCall>(r#"{"name":"send_input","input":{}}"#).is_err());
        assert!(serde_json::from_str::<ToolCall>(r#"{"name":"craft_plan","input":{}}"#).is_err());
        assert!(
            serde_json::from_str::<ToolCall>(
                r#"{"name":"vendor_search_string","input":{"preset":"type_it"}}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<ToolCall>(
                r#"{"name":"price_item","input":{"item":{"kind":"clipboard"}}}"#
            )
            .is_err()
        );
    }

    #[test]
    fn one_trade_permit_per_message_at_most() {
        let price = ToolCall::PriceItem {
            item: ItemRef::LastChecked,
        };
        let mut budget = TurnBudget::for_user_message(TurnLimits::from_settings(true, true));
        assert!(budget.admit(&price).unwrap().trade.is_some());
        assert!(budget.admit(&price).unwrap().trade.is_none());
        assert_eq!(budget.trade_searches_left(), 0);
    }

    #[test]
    fn no_trade_permit_unless_both_settings_are_on() {
        let price = ToolCall::PriceItem {
            item: ItemRef::LastChecked,
        };
        for (trade, assistant) in [(false, false), (true, false), (false, true)] {
            let mut budget =
                TurnBudget::for_user_message(TurnLimits::from_settings(trade, assistant));
            assert!(budget.admit(&price).unwrap().trade.is_none());
        }
    }

    #[test]
    fn local_tools_never_get_a_permit() {
        let mut budget = TurnBudget::for_user_message(TurnLimits::from_settings(true, true));
        assert!(
            budget
                .admit(&ToolCall::BuildCost {})
                .unwrap()
                .trade
                .is_none()
        );
        assert_eq!(budget.trade_searches_left(), 1);
    }

    #[test]
    fn at_most_one_trade_search_and_capped_tool_calls() {
        let budget = TurnBudget::for_user_message(TurnLimits::from_settings(true, true));
        assert_eq!(budget.trade_searches_left(), 1);
        let limits = TurnLimits::from_settings(true, true).with_max_tool_calls(200);
        assert_eq!(limits.max_tool_calls(), TurnLimits::MAX_TOOL_CALLS);
    }

    #[test]
    fn progress_permit_only_with_both_settings_and_for_progress_tools() {
        let guide = ToolCall::GuideNextSteps {
            level: None,
            count: None,
        };
        let off = TurnLimits::from_settings(false, false);
        for (log, share) in [(false, false), (true, false), (false, true)] {
            let mut budget = TurnBudget::for_user_message(off.with_progress_sharing(log, share));
            assert!(budget.admit(&guide).unwrap().progress.is_none());
        }
        let mut budget = TurnBudget::for_user_message(off.with_progress_sharing(true, true));
        assert!(budget.admit(&guide).unwrap().progress.is_some());
        assert!(
            budget
                .admit(&ToolCall::BuildSummary {})
                .unwrap()
                .progress
                .is_some()
        );
        let price = ToolCall::PriceItem {
            item: ItemRef::LastChecked,
        };
        assert!(budget.admit(&price).unwrap().progress.is_none());
    }

    #[test]
    fn shared_progress_serializes_as_the_progress() {
        let mut budget = TurnBudget::for_user_message(
            TurnLimits::from_settings(false, false).with_progress_sharing(true, true),
        );
        let permit = budget
            .admit(&ToolCall::GuideNextSteps {
                level: None,
                count: None,
            })
            .unwrap()
            .progress
            .unwrap();
        let progress = CharacterProgress {
            class: Some("Invoker".into()),
            level: Some(40),
            area: Some("The Grelwood".into()),
            area_level: Some(12),
            ..CharacterProgress::default()
        };
        let output = ToolOutput::GuideNextSteps {
            steps: Vec::new(),
            progress: Some(permit.share(&progress)),
        };
        assert_eq!(
            serde_json::to_value(&output).unwrap(),
            serde_json::json!({
                "tool": "guide_next_steps",
                "result": {"steps": [], "progress": {
                    "class": "Invoker", "level": 40, "area": "The Grelwood", "area_level": 12
                }}
            })
        );
    }

    #[test]
    fn passive_changes_leave_only_through_their_own_permit() {
        let progress = CharacterProgress {
            level: Some(40),
            passive_changes: vec![PassiveChange {
                allocated: true,
                name: "Careful Aim".into(),
            }],
            ..CharacterProgress::default()
        };
        let changes = || progress.passive_changes.clone();
        let call = ToolCall::GuideNextSteps {
            level: None,
            count: None,
        };
        let admit = |level_zone: bool, passives: bool| {
            let limits = TurnLimits::from_settings(false, false)
                .with_progress_sharing(true, level_zone)
                .with_passive_sharing(true, passives);
            TurnBudget::for_user_message(limits).admit(&call).unwrap()
        };
        // Neither opt-in: no permit of either kind.
        let none = admit(false, false);
        assert!(none.progress.is_none() && none.passives.is_none());
        // Level and zone only: the progress goes out, the passive names do not.
        let lz = admit(true, false);
        assert!(lz.passives.is_none());
        let shared = lz.progress.unwrap().share(&progress);
        assert!(shared.progress().passive_changes.is_empty());
        assert_eq!(shared.progress().level, Some(40));
        // Passives only: just the names, no level.
        let p = admit(false, true);
        assert!(p.progress.is_none());
        let only = p.passives.unwrap().attach(None, changes()).unwrap();
        assert_eq!(only.progress().level, None);
        assert_eq!(
            serde_json::to_value(&only).unwrap()["passive_changes"],
            serde_json::json!([{"allocated": true, "name": "Careful Aim"}])
        );
        // Both.
        let both = admit(true, true);
        let shared = both.progress.unwrap().share(&progress);
        let all = both
            .passives
            .unwrap()
            .attach(Some(shared), changes())
            .unwrap();
        assert_eq!(all.progress().level, Some(40));
        assert_eq!(all.progress().passive_changes.len(), 1);
        // A tool that does not use progress gets neither.
        let price = ToolCall::PriceItem {
            item: ItemRef::LastChecked,
        };
        let limits = TurnLimits::from_settings(false, false)
            .with_progress_sharing(true, true)
            .with_passive_sharing(true, true);
        let a = TurnBudget::for_user_message(limits).admit(&price).unwrap();
        assert!(a.progress.is_none() && a.passives.is_none());
        // Nothing to say: the field is left out.
        let none = serde_json::to_value(CharacterProgress::default()).unwrap();
        assert!(none.get("passive_changes").is_none());
    }

    #[test]
    fn tool_errors_are_tagged() {
        assert_eq!(
            serde_json::to_value(ToolError::RateLimited { wait_secs: 5 }).unwrap(),
            serde_json::json!({"error": "rate_limited", "wait_secs": 5})
        );
        assert_eq!(
            serde_json::to_value(ToolError::TradeNotAllowed).unwrap(),
            serde_json::json!({"error": "trade_not_allowed"})
        );
    }

    #[test]
    fn only_guide_and_build_summary_use_progress() {
        let tools: Vec<_> = ToolName::ALL
            .into_iter()
            .filter(|t| t.spec().uses_progress)
            .collect();
        assert_eq!(tools, [ToolName::BuildSummary, ToolName::GuideNextSteps]);
    }

    #[test]
    fn call_limit_stops_the_loop() {
        let mut budget = TurnBudget::for_user_message(
            TurnLimits::from_settings(false, false).with_max_tool_calls(2),
        );
        let call = ToolCall::BuildSummary {};
        assert!(budget.admit(&call).is_ok());
        assert!(budget.admit(&call).is_ok());
        assert_eq!(budget.admit(&call), Err(ToolError::TooManyCalls));
    }
}
