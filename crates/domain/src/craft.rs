//! The crafting boundary: what other features ask the crafting engine and what they get
//! back. The engine (`crates/crafting`, issue #57) keeps its own detailed model (mod pools,
//! methods, simulator, decision tree); it implements [`CraftPlanner`] by converting from
//! these types, so upgrades, the UI and the agent never depend on its internals.

use serde::{Deserialize, Serialize};

use crate::build::{SlotTarget, StatTarget};
use crate::price::Rates;
use crate::telemetry::WeightsOrigin;

/// The item to craft: a base and the stats it must reach.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftTarget {
    /// The build slot it is for, when it comes from the build.
    pub slot: Option<String>,
    pub item_class: Option<String>,
    pub base_type: Option<String>,
    /// Lowest item level that can roll every wanted tier; `None` lets the engine decide.
    pub min_item_level: Option<u32>,
    /// Stats to reach. Implicit, rune and enchant lines are left to the engine to ignore or
    /// treat as fixed.
    pub stats: Vec<StatTarget>,
}

impl CraftTarget {
    /// The craft target for a slot of the build, or `None` for a unique (bought, never
    /// crafted).
    pub fn from_slot(target: &SlotTarget) -> Option<Self> {
        if target.is_unique() {
            return None;
        }
        Some(Self {
            slot: target.slot().map(str::to_string),
            item_class: target.item_class.clone(),
            base_type: target.base_type.clone(),
            min_item_level: None,
            stats: target.stats.clone(),
        })
    }
}

/// A craft plan as other features show it. All costs are in [`Rates::base_unit`] of the
/// rates the plan was made with, and are estimates (plan, section 7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftPlanSummary {
    pub target: CraftTarget,
    /// Strategy name as the engine labels it (e.g. "Essence spam").
    pub method: String,
    pub base_unit: String,
    /// Expected total cost (base item + currencies), `None` when a price is missing.
    pub expected_cost: Option<f64>,
    /// Median and 90th percentile of the total cost: the risk the UI shows next to the mean.
    pub p50: Option<f64>,
    pub p90: Option<f64>,
    /// Chance one attempt reaches the target.
    pub success_chance: Option<f64>,
    pub expected_attempts: Option<f64>,
    /// Readable steps with decision points ("if X, stop; else continue with Y").
    pub steps: Vec<String>,
    /// Currencies whose price was missing, so `expected_cost` may be low or absent.
    pub unpriced: Vec<String>,
    /// League and data version of the mod data the plan used (`data/`).
    pub data_version: String,
    /// Where the probabilities came from (uniform, learned locally, server aggregates).
    pub weights: WeightsOrigin,
}

/// Why no plan came out.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CraftError {
    #[error("no crafting data for this base or item class")]
    UnknownBase,
    #[error("no crafting data for this league")]
    NoData,
    #[error("the target can't be reached with the supported methods")]
    Unreachable,
    #[error("not supported yet: {0}")]
    Unsupported(String),
}

/// The crafting engine as other features use it. Pure and synchronous: callers pass the
/// rates (live poe2scout prices) and run it off the UI thread if it is slow.
pub trait CraftPlanner: Send + Sync {
    /// The best plan for `target` with the methods the engine supports.
    fn plan(&self, target: &CraftTarget, rates: &dyn Rates)
    -> Result<CraftPlanSummary, CraftError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(unique: bool) -> SlotTarget {
        SlotTarget {
            slots: vec!["Ring 1".into()],
            name: "Ring".into(),
            item_class: Some("Rings".into()),
            base_type: Some("Gold Ring".into()),
            rarity: Some(if unique { "unique" } else { "rare" }.into()),
            unique_name: unique.then(|| "Some Unique".to_string()),
            stats: Vec::new(),
        }
    }

    #[test]
    fn uniques_are_not_crafted() {
        assert!(CraftTarget::from_slot(&target(true)).is_none());
        let craft = CraftTarget::from_slot(&target(false)).unwrap();
        assert_eq!(craft.slot.as_deref(), Some("Ring 1"));
        assert_eq!(craft.base_type.as_deref(), Some("Gold Ring"));
    }
}
