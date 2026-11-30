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
