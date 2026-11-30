//! Where craft options come from. The crafting integration (#67) provides the real
//! source; until then the shell uses [`NoCraftOptions`] and the plan only keeps or buys.

use domain::{BuildProfile, CraftPlanSummary, CraftPlanner, CraftTarget, Rates};

/// Craft plans for the slots of a build, in the rates' base unit. Pure and synchronous;
/// the shell calls it off the UI thread. Must not start a trade search.
pub trait CraftOptionSource: Send + Sync {
    /// One or more plans per non-unique slot it can craft; `CraftPlanSummary::target.slot`
    /// says which slot. Slots it can't plan are left out.
    fn plans(&self, profile: &BuildProfile, rates: &dyn Rates) -> Vec<CraftPlanSummary>;
}

/// No crafting yet: no plans.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCraftOptions;

impl CraftOptionSource for NoCraftOptions {
    fn plans(&self, _profile: &BuildProfile, _rates: &dyn Rates) -> Vec<CraftPlanSummary> {
        Vec::new()
    }
}

/// Plans every non-unique slot with a [`CraftPlanner`] (the crafting engine's adapter),
/// skipping the slots it can't plan.
pub struct PlannerOptions<P>(pub P);

impl<P: CraftPlanner> CraftOptionSource for PlannerOptions<P> {
    fn plans(&self, profile: &BuildProfile, rates: &dyn Rates) -> Vec<CraftPlanSummary> {
        profile
            .slots
            .iter()
            .filter_map(CraftTarget::from_slot)
            .filter(|target| !target.stats.is_empty())
            .filter_map(|target| self.0.plan(&target, rates, None).ok())
            .collect()
    }
}
