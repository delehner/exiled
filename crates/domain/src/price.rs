//! Prices as the features exchange them. The `pricing` crate fetches them and converts its
//! own types into these (`crates/pricing/src/to_domain.rs`); upgrades, crafting and the agent
//! only read these.

use serde::{Deserialize, Serialize};

/// Where a price comes from. The UI shows it next to every number, and the agent must cite
/// it (plan, phase 5: "fonte de cada número visível").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceOrigin {
    /// Aggregated price (currency, uniques, gems).
    Poe2scout,
    /// Median of trade listings (ADR 0002, 0005, 0006).
    Trade,
    /// Expected cost of a craft, from our own data: always an estimate (plan, section 7).
    CraftEstimate,
}

/// One price.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub origin: PriceOrigin,
    pub league: Option<String>,
    /// For display, in `unit` (divines above one divine, as in the price check).
    pub value: f64,
    pub unit: String,
    /// Range in `unit` (poe2scout: week low/high; trade: cheapest/most expensive listing
    /// used; craft: p10/p90 or similar, labelled by the producer).
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// `value` in the league's base currency ([`Rates::base_unit`]): the number features
    /// compare and sum. `None` when it can't be converted.
    pub base_value: Option<f64>,
    /// Trade: listings used. poe2scout: daily volume.
    pub listings: Option<u32>,
    /// Trade search or poe2scout page.
    pub url: Option<String>,
}

/// Currency exchange rates of one league: how features turn any price into the base unit.
/// Implemented by `pricing::Snapshot` (poe2scout).
pub trait Rates {
    fn league(&self) -> &str;
    /// The base currency every `base_value` is in (e.g. "Exalted Orb").
    fn base_unit(&self) -> &str;
    /// Base currency per Divine Orb.
    fn divine_price(&self) -> Option<f64>;
    /// Value of one unit of a currency (full name, e.g. "Regal Orb") in the base unit.
    fn value_of(&self, currency: &str) -> Option<f64>;

    /// `value` of `unit` in the base unit.
    fn to_base(&self, value: f64, unit: &str) -> Option<f64> {
        if unit == self.base_unit() {
            return Some(value);
        }
        self.value_of(unit).map(|rate| value * rate)
    }

    /// `base` (in the base unit) in divines, for display of large sums.
    fn to_divines(&self, base: f64) -> Option<f64> {
        self.divine_price().filter(|d| *d > 0.0).map(|d| base / d)
    }
}

/// A build's price, per slot and in total, reduced to what other features read (upgrade
/// ranking, the agent's `build_cost` tool). Produced from `pricing::BuildCost`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildCostSummary {
    pub league: Option<String>,
    /// Base unit of every number below; `None` when poe2scout was unavailable.
    pub unit: Option<String>,
    pub divine_price: Option<f64>,
    pub slots: Vec<SlotCostSummary>,
    /// Totals per tier, in `unit`, compared on the same slots: only the
    /// `compared_slots` priced in all three tiers, so budget ≤ recommended ≤ ideal. With
    /// `not_compared > 0` they are a lower bound of the build's price.
    pub budget: Option<f64>,
    pub recommended: Option<f64>,
    pub ideal: Option<f64>,
    /// Slots priced in all three tiers (the ones the totals above sum).
    #[serde(default)]
    pub compared_slots: usize,
    /// Slots left out of the totals above: not priced in every tier.
    #[serde(default)]
    pub not_compared: usize,
    /// Each tier's own sum, over every slot it has a price for. Tiers may sum different
    /// slots, so these are never compared with one another.
    #[serde(default)]
    pub budget_own: Option<f64>,
    #[serde(default)]
    pub recommended_own: Option<f64>,
    #[serde(default)]
    pub ideal_own: Option<f64>,
    /// Slots left out of each tier's own sum (not priced, or in a currency that can't be
    /// converted).
    pub budget_missing: usize,
    pub recommended_missing: usize,
    pub ideal_missing: usize,
    /// Some slot is missing from a total, or the run was cancelled or stopped: the totals
    /// are a lower bound.
    pub partial: bool,
}

/// One slot of a [`BuildCostSummary`]; tier prices in the summary's `unit`, `None` when
/// that tier is not priced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotCostSummary {
    pub slots: Vec<String>,
    pub name: String,
    pub origin: Option<PriceOrigin>,
    pub budget: Option<f64>,
    pub recommended: Option<f64>,
    pub ideal: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl Rates for Fixed {
        fn league(&self) -> &str {
            "Standard"
        }
        fn base_unit(&self) -> &str {
            "Exalted Orb"
        }
        fn divine_price(&self) -> Option<f64> {
            Some(200.0)
        }
        fn value_of(&self, currency: &str) -> Option<f64> {
            match currency {
                "Divine Orb" => Some(200.0),
                "Chaos Orb" => Some(10.0),
                _ => None,
            }
        }
    }

    #[test]
    fn converts_to_base_and_divines() {
        assert_eq!(Fixed.to_base(3.0, "Exalted Orb"), Some(3.0));
        assert_eq!(Fixed.to_base(2.0, "Divine Orb"), Some(400.0));
        assert_eq!(Fixed.to_base(1.0, "Mirror of Kalandra"), None);
        assert_eq!(Fixed.to_divines(100.0), Some(0.5));
    }
}
