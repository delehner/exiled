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

/// The mini HUD's arrow: a checked piece of gear against what the player has in the best
/// slot it fits (the captured item, else the build's), by the comparison's weighted value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GearTrend {
    Upgrade,
    /// Within a few percent of the slot's value.
    Same,
    Worse,
}

/// [`GearTrend`] and the slot it was found for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearVerdict {
    pub slot: String,
    pub trend: GearTrend,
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

/// Which cost a craft counts with when the whole build is planned. Buying has one price
/// (the trade median of the build cost); a craft is random, so the planner can count its
/// expected cost (mean) or a conservative one (90th percentile).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskView {
    /// Crafts at their expected cost (mean).
    Expected,
    /// Crafts at their 90th percentile cost (`p90`; the mean when there is no p90).
    Conservative,
}

/// How the budget allocation was solved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Solver {
    /// No budget: the best option of every slot.
    Unbounded,
    /// Exact multiple-choice knapsack (dynamic programming); the stats that don't add up
    /// (resistance and attribute needs) did not bind, so the result is optimal.
    ExactDp,
    /// The DP answer improved by a deterministic tabu search, because the stats that don't
    /// add up bound it; good, not proven optimal.
    DpTabu,
}

/// One step of "invest here first".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvestmentStep {
    /// The option chosen for the slot. `cost` is in the plan's view and
    /// `gain_per_divine` is the marginal one (given the steps before it).
    pub suggestion: UpgradeSuggestion,
    /// Gain this step adds after the steps before it (resistances and attributes count
    /// only up to what the build needs).
    pub marginal_gain: f64,
    /// Cost of this step and the ones before it, in the base unit.
    pub cumulative_cost: f64,
    /// What to do: buy (which tier, where the price came from) or the craft plan's steps.
    pub guide: Vec<String>,
    /// `guide` as codes for the overlay's language, one per line.
    #[serde(default)]
    pub guide_texts: Vec<crate::Text>,
}

/// The build-wide plan: one option per slot that maximizes the total gain within the
/// budget, in the order to invest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvestmentPlan {
    pub view: RiskView,
    /// Budget in the base unit; `None` without a budget.
    pub budget: Option<f64>,
    pub base_unit: String,
    pub divine_price: Option<f64>,
    /// Ordered by marginal gain per divine, best first.
    pub steps: Vec<InvestmentStep>,
    /// Sum of the steps' costs in this view, in the base unit.
    pub total_cost: f64,
    /// Gain over the slots as they are now (unitless, same scale as
    /// [`SlotComparison::score`]).
    pub total_gain: f64,
    /// Chance the whole plan costs at most the budget (crafts are random; buys are
    /// fixed). `None` without a budget.
    pub fit_chance: Option<f64>,
    pub solver: Solver,
    /// Options left out because they have no price (e.g. a slot the build cost could not
    /// price, a checked item without a price).
    pub unpriced: Vec<String>,
}

/// Everything the upgrades view and the agent's `suggest_upgrades` tool show: the ranked
/// per-slot suggestions and the build-wide plan in both risk views.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpgradeReport {
    /// Ranked by `gain_per_divine`, best first.
    pub suggestions: Vec<UpgradeSuggestion>,
    /// `None` without rates or build cost to plan with.
    pub expected: Option<InvestmentPlan>,
    pub conservative: Option<InvestmentPlan>,
    /// Why something is missing (no build cost yet, no divine price, budget given in
    /// divines without a divine price...).
    pub notes: Vec<String>,
}

impl UpgradeReport {
    /// Without the overlay's message codes: what the agent reads is the English.
    pub fn english_only(&mut self) {
        let plans = [&mut self.expected, &mut self.conservative];
        let planned = plans
            .into_iter()
            .flatten()
            .flat_map(|plan| plan.steps.iter_mut())
            .flat_map(|step| {
                step.guide_texts.clear();
                std::iter::once(&mut step.suggestion)
            });
        for s in planned.chain(self.suggestions.iter_mut()) {
            if let UpgradeSource::Craft { plan } = &mut s.source {
                plan.english_only();
            }
        }
    }
}
