//! Upgrade suggestions: a candidate item against what the build wants in a slot, and the
//! ways to get it (equip the item just checked, buy it, craft it), ranked by gain per cost.
//! Produced by `crates/upgrades`; shown by the price check ("compare to my slot"), the
//! upgrades view and the agent's `suggest_upgrades` tool.

use serde::{Deserialize, Serialize};

use crate::craft::CraftPlanSummary;
use crate::price::Price;

/// One stat of a comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatDelta {
    /// `StatTarget::template`.
    pub template: String,
    /// Value on the item in the slot now (the PoB item until equipped items can be read).
    pub current: Option<f64>,
    /// Value on the candidate.
    pub candidate: Option<f64>,
    /// What the build wants (`StatTarget::min`).
    pub target: Option<f64>,
}

/// A candidate item compared with a slot of the build. Compares stats and weights, never
/// simulated damage (plan, section 8: no DPS reimplementation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotComparison {
    pub slot: String,
    pub deltas: Vec<StatDelta>,
    /// Every wanted stat is at or above its target.
    pub meets_target: bool,
    /// Weighted gain over the current item: > 0 better, < 0 worse. Unitless; only for
    /// ranking within one build.
    pub score: f64,
}

/// How the player would get the upgrade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpgradeSource {
    /// The item the player just price-checked.
    Checked { price: Option<Price> },
    /// Buy on trade at the build cost tier price (cached result, no new search).
    Buy { tier: String, price: Price },
    /// Craft it.
    Craft { plan: Box<CraftPlanSummary> },
}

/// One ranked suggestion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpgradeSuggestion {
    pub comparison: SlotComparison,
    pub source: UpgradeSource,
    /// Cost in the base unit; `None` when not priced.
    pub cost: Option<f64>,
    /// `comparison.score` per divine spent: the ranking key (plan, phase 2: "ganho por
    /// divine gasto").
    pub gain_per_divine: Option<f64>,
}
