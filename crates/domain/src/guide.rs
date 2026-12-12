//! The build guide: steps from the imported build (passives order, gems, gear by act),
//! positioned by the character's progress. Produced by `crates/guide`.

use serde::{Deserialize, Serialize};

use crate::build::SlotTarget;

/// One step of the guide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuideStep {
    /// Stable id within one build (for "done" marks kept by the UI).
    pub id: String,
    /// Character level the step is for, when it is tied to one.
    pub level: Option<u32>,
    /// Campaign act, when known from the zone data.
    pub act: Option<u8>,
    pub kind: GuideStepKind,
    /// Readable text, e.g. "Allocate Heart of the Warrior (2 points)".
    pub text: String,
    /// `text` as a code for the overlay's language (`rust.<code>`); names from the build and
    /// the tree data stay as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<crate::Text>,
}

/// What the step asks the player to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GuideStepKind {
    /// Allocate these passive nodes (PoB node ids), in order.
    Passives {
        nodes: Vec<u32>,
    },
    /// Ascendancy points.
    Ascendancy {
        nodes: Vec<u32>,
    },
    Gem {
        name: String,
        action: GemAction,
    },
    /// Look for an item for a slot; links to the price check, upgrades and crafting.
    Gear {
        target: Box<SlotTarget>,
    },
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemAction {
    Add,
    Remove,
    /// Replace a gem (the old one is in the step text).
    Swap,
}

/// The guide at the character's current point.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuidePosition {
    /// Level the position was computed for (from the log, the player or the build).
    pub level: Option<u32>,
    pub area: Option<String>,
    /// Steps before the position.
    pub done: usize,
    /// The next steps, at most a handful: the overlay shows only what is next.
    pub next: Vec<GuideStep>,
}

/// What to wear in a slot at the character's level on the way to the build's item: the
/// guide's gear progression (`upgrades::progression`). The finished build's item is the
/// long-term goal; the "now" target is an affordable item with the slot's key stats at a
/// share of the goal's values that the character can wear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GearProgression {
    /// PoB slot names of the goal item, canonical first.
    pub slots: Vec<String>,
    /// Character level the "now" target is for.
    pub level: u32,
    /// Share of the goal's values the "now" target asks for (0..=1).
    pub fraction: f64,
    /// Readable "now" target, e.g. "A rare Ring you can wear at level 30: +27 total
    /// maximum Life, +12% total to Fire Resistance".
    pub now_text: String,
    /// `now_text` as a code for the overlay's language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now_message: Option<crate::Text>,
    /// The key stats of the "now" target, at most a handful, life and resistances first.
    pub now_stats: Vec<GearStat>,
    /// The finished build's item.
    pub goal: SlotTarget,
    /// Level requirement of the goal item, when the item says.
    pub goal_level: Option<u32>,
    /// The goal item's requirement is at most `level`: it can be worn now (if affordable).
    pub goal_wearable: bool,
    /// Budget tier price of the goal from the last "Price this build", in `goal_unit`.
    pub goal_budget: Option<f64>,
    pub goal_unit: Option<String>,
}

/// One key stat of a [`GearProgression`] "now" target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GearStat {
    /// The stat key (a pseudo total such as "+# total maximum Life", else the line's
    /// template).
    pub stat: String,
    /// Minimum to look for; `None` for lines without a number.
    pub min: Option<f64>,
    /// The stat with its minimum filled in, for display.
    pub label: String,
}
