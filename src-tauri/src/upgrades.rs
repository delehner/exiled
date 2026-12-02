//! Upgrade suggestions (issue #65): compare the last checked item with a slot of the
//! build, rank the ways to improve each slot by gain per divine, and plan the whole build
//! within a budget (`crates/upgrades`).
//!
//! Policy (ADR 0006, `docs/architecture.md`, "Policy matrix"): only data already in
//! memory: the build, its last "Price this build" result, the last checked item (the
//! shell's single `last_check`, with its quote) and the poe2scout rates
//! (`Pricer::rates_snapshot`, refreshed as a price check does). Craft options come from
//! the crafting engine's planner (`crafting.rs` sets it when the league data loads; the
//! report loads it the first time): local apart from poe2scout. Never a trade search,
//! never a clipboard read. Without a build price the view asks for the "Price this
//! build" click.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use domain::{CraftPlanSummary, SlotComparison, SlotTarget, UpgradeReport};
use serde::Serialize;
use tauri::AppHandle;
use upgrades::{CraftOptionSource, NoCraftOptions};

use crate::State;

/// The upgrades' state: where craft options come from (the crafting engine's planner
/// once the league data is loaded, no craft options before or when it can't load), the
/// craft plans already computed, and the run state of the view's report. The checked
/// item is the shell's `last_check`.
pub struct Upgrades {
    /// The source and its version (bumped on every change, so cached plans of an older
    /// planner or older weights are never reused).
    craft_source: RwLock<(u64, Arc<dyn CraftOptionSource>)>,
    /// Craft plans per slot target, for one (rates snapshot, source version).
    plans: Mutex<PlanCache>,
    /// One report computes at a time: a second one (the agent while the view plans, a
    /// double click) waits and then reuses the cached plans instead of planning again.
    running: tauri::async_runtime::Mutex<()>,
    /// Id of the view's latest report; an older one stops planning between slots.
    view_generation: AtomicU64,
    /// Best gain per slot of the last full report (no slot filter), for the Build view's
    /// upgrade-need colours. Read-only for the Build view: it never computes a report.
    needs: Mutex<Option<Vec<SlotNeed>>>,
}

/// The best suggestion's gain for one slot in the last full report.
#[derive(Clone, Serialize)]
pub struct SlotNeed {
    slot: String,
    score: f64,
}

impl Upgrades {
    /// The captured gear changed: the slots' needs of the last report no longer apply.
    pub(crate) fn forget_needs(&self) {
        *self.needs.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            craft_source: RwLock::new((0, Arc::new(NoCraftOptions))),
            plans: Mutex::default(),
            running: tauri::async_runtime::Mutex::new(()),
            view_generation: AtomicU64::new(0),
            needs: Mutex::new(None),
        }
    }
}

/// What cached craft plans were computed with: the rates snapshot (a refresh is another
/// one) and the planner version.
#[derive(Clone)]
struct PlanKey {
    rates: Arc<pricing::Snapshot>,
    source: u64,
}

impl PartialEq for PlanKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.rates, &other.rates) && self.source == other.source
    }
}

#[derive(Default)]
struct PlanCache {
    /// `None` until the first plan.
    key: Option<PlanKey>,
    /// Plans of each slot target planned so far (empty = nothing to craft there).
    by_target: Vec<(SlotTarget, Vec<CraftPlanSummary>)>,
}

impl PlanCache {
    fn get(&self, target: &SlotTarget) -> Option<&Vec<CraftPlanSummary>> {
        self.by_target
            .iter()
            .find(|(t, _)| t == target)
            .map(|(_, p)| p)
    }
}

impl Upgrades {
    fn craft_source(&self) -> (u64, Arc<dyn CraftOptionSource>) {
        self.craft_source
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Where craft options come from; `crafting::planner` sets the engine's.
    pub fn set_craft_source(&self, source: Arc<dyn CraftOptionSource>) {
        let mut current = self
            .craft_source
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        *current = (current.0 + 1, source);
    }
}

/// Why a report stopped before the end: a newer view request replaced it.
pub const REPORT_REPLACED: &str = "replaced by a newer request";
/// Why a report stopped before the end: the player stopped it (the chat's Stop).
pub const REPORT_CANCELLED: &str = "cancelled";

/// What the upgrades view needs to know before asking for anything.
#[derive(Serialize)]
pub struct UpgradeContext {
    has_build: bool,
    /// A "Price this build" result exists (else the view offers the button).
    has_cost: bool,
    /// The build's slots, canonical names, in slot order.
    slots: Vec<String>,
    checked: Option<CheckedInfo>,
}

#[derive(Serialize)]
pub struct CheckedInfo {
    name: String,
    /// Slots of the build it can be compared with (e.g. "Ring 1" and "Ring 2").
    slots: Vec<String>,
}

/// The last checked item side by side with a slot.
#[derive(Serialize)]
pub struct CompareResult {
    /// The build's item in the slot.
    target_name: String,
    candidate_name: String,
    comparison: SlotComparison,
}

/// The build, its slots and the last checked item, from memory.
#[tauri::command]
pub async fn get_upgrade_context(
    state: tauri::State<'_, Arc<State>>,
) -> Result<UpgradeContext, String> {
    let state = state.inner().clone();
    let built = state.builds.profile_and_cost().await?;
    let checked = state.last_checked();
    let (has_build, has_cost, slots, checked) = match &built {
        Some((profile, cost)) => (
            true,
            cost.is_some(),
            profile
                .slots
                .iter()
                .filter_map(|s| s.slot().map(str::to_string))
                .collect(),
            checked.map(|c| CheckedInfo {
                name: item_name(&c.item),
                slots: upgrades::slots_for(&profile.slots, c.item.item_class.as_deref())
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            }),
        ),
        None => (
            false,
            false,
            Vec::new(),
            checked.map(|c| CheckedInfo {
                name: item_name(&c.item),
                slots: Vec::new(),
            }),
        ),
    };
    Ok(UpgradeContext {
        has_build,
        has_cost,
        slots,
        checked,
    })
}

/// Compares the last checked item with `slot` of the build. No request.
#[tauri::command]
pub async fn compare_with_slot(
    state: tauri::State<'_, Arc<State>>,
    slot: String,
) -> Result<CompareResult, String> {
    let state = state.inner().clone();
    let (profile, _) = state
        .builds
        .profile_and_cost()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    let checked = state
        .last_checked()
        .ok_or_else(|| "Price-check an item first".to_string())?;
    let target = profile
        .slot(&slot)
        .ok_or_else(|| format!("The build has no item in {slot}"))?;
    let comparison = upgrades::compare_slot(&profile, &slot, &checked.item)
        .ok_or_else(|| format!("This item can't go in {slot}"))?;
    Ok(CompareResult {
        target_name: target.name.clone(),
        candidate_name: item_name(&checked.item),
        comparison,
    })
}

/// The slots' best gains from the last full upgrades report, or `None` when there is none
/// (nothing computed yet, or a report for one slot only). Reads memory: it never starts a
/// report, a download or craft planning and does not touch the view's report state.
#[tauri::command]
pub fn get_upgrade_needs(state: tauri::State<'_, Arc<State>>) -> Option<Vec<SlotNeed>> {
    state
        .upgrades
        .needs
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Suggestions and the build-wide plan for an optional budget and slot. The budget comes
/// as `budget` in `budget_unit` (converted once to divines, the planner's unit, at the
/// current poe2scout rates; refused when the unit has no price), or as `budget_divines`.
/// Only data in memory and the poe2scout rates; never a trade search.
#[tauri::command]
pub async fn suggest_upgrades(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    budget_divines: Option<f64>,
    budget: Option<f64>,
    budget_unit: Option<String>,
    slot: Option<String>,
) -> Result<UpgradeReport, String> {
    let state = state.inner().clone();
    check_budget(budget)?;
    check_budget(budget_divines)?;
    let budget_divines = match (budget, budget_unit.as_deref()) {
        (Some(amount), Some(unit)) => Some(
            state
                .pricer
                .convert(amount, unit, "Divine Orb")
                .await
                .map_err(|e| e.to_string())?,
        ),
        _ => budget_divines,
    };
    // A newer view request (another budget, slot or click) replaces this one: it stops
    // planning between slots.
    let id = state
        .upgrades
        .view_generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    let replaced = {
        let state = state.clone();
        move || {
            (state.upgrades.view_generation.load(Ordering::SeqCst) != id).then_some(REPORT_REPLACED)
        }
    };
    report(&app, &state, budget_divines, slot, &replaced).await
}

/// The most a typed budget may be, in any unit (the overlay's field stops there too).
pub(crate) const BUDGET_MAX: f64 = 10_000_000.0;

/// A typed budget is a finite number from 0 to [`BUDGET_MAX`] (or none): NaN, infinities and
/// negatives never reach the conversion or the planner.
pub(crate) fn check_budget(budget: Option<f64>) -> Result<(), String> {
    match budget {
        Some(b) if !b.is_finite() || !(0.0..=BUDGET_MAX).contains(&b) => {
            Err("The budget must be a number from 0 to 10,000,000".into())
        }
        _ => Ok(()),
    }
}

/// The report the view and the agent's `suggest_upgrades` tool share, so both give the
/// same answer for the same budget and slot. Craft plans are computed only for the slots
/// the report needs (the one asked for, else every slot), cached per slot target for the
/// same rates and planner, and planned one slot at a time: `stopped` (checked between
/// slots) stops it with the reason it returns ([`REPORT_REPLACED`], [`REPORT_CANCELLED`]).
/// Reports run one at a time.
pub async fn report(
    app: &AppHandle,
    state: &Arc<State>,
    budget_divines: Option<f64>,
    slot: Option<String>,
    stopped: &(dyn Fn() -> Option<&'static str> + Send + Sync),
) -> Result<UpgradeReport, String> {
    if budget_divines.is_some_and(|b| !b.is_finite() || b < 0.0) {
        return Err("The budget must be zero or more divines".into());
    }
    let _one_at_a_time = state.upgrades.running.lock().await;
    if let Some(reason) = stopped() {
        return Err(reason.into());
    }
    let (profile, cost) = state
        .builds
        .profile_and_cost()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    let checked = state.last_checked();
    let rates = state.pricer.rates_snapshot().await;
    // Loads the crafting data the first time (it sets the craft source); without it the
    // plan only keeps or buys.
    if let Some(r) = &rates
        && let Err(e) =
            crate::crafting::ensure_planner(app, state, domain::Rates::league(r.as_ref())).await
    {
        log::warn!("upgrades without craft options: {e}");
    }
    let (version, source) = state.upgrades.craft_source();
    let plans = match &rates {
        Some(r) => {
            let key = PlanKey {
                rates: r.clone(),
                source: version,
            };
            // Only the targets this report needs: the asked slot, else every slot.
            let wanted: Vec<SlotTarget> = profile
                .slots
                .iter()
                .filter(|t| {
                    slot.as_deref()
                        .is_none_or(|s| t.slots.iter().any(|x| x.eq_ignore_ascii_case(s)))
                })
                .cloned()
                .collect();
            craft_plans(state, key, &profile, wanted, source, r.clone(), stopped).await?
        }
        None => Vec::new(),
    };
    let full = slot.is_none();
    // With an imported build and captured gear, the targets are the build's items and the
    // current items are the captured ones; otherwise every slot counts as empty, as before.
    let equipped: Vec<(String, item_parser::Item)> = if state.builds.has_code() {
        state
            .builds
            .gear_items()
            .map(|(items, _)| items)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let state_for_needs = state.clone();
    let computed = tauri::async_runtime::spawn_blocking(move || {
        let rates_ref = rates.as_deref().map(|r| r as &dyn domain::Rates);
        let price = checked.as_ref().and_then(|c| c.price(rates_ref));
        upgrades::report(&upgrades::Inputs {
            profile: &profile,
            cost: cost.as_ref(),
            checked: checked.as_ref().map(|c| (&c.item, price.as_ref())),
            plans: &plans,
            rates: rates_ref,
            equipped: &equipped,
            budget_divines,
            slot: slot.as_deref(),
        })
    })
    .await
    .map_err(|e| format!("could not compute the upgrades: {e}"))?;
    if full {
        let mut best: Vec<SlotNeed> = Vec::new();
        for s in &computed.suggestions {
            match best.iter_mut().find(|n| n.slot == s.comparison.slot) {
                Some(n) => n.score = n.score.max(s.comparison.score),
                None => best.push(SlotNeed {
                    slot: s.comparison.slot.clone(),
                    score: s.comparison.score,
                }),
            }
        }
        *state_for_needs
            .upgrades
            .needs
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(best);
    }
    Ok(computed)
}

fn item_name(item: &item_parser::Item) -> String {
    item.name.clone().unwrap_or_else(|| item.base_type.clone())
}

/// Craft plans for `wanted`, from the cache when this rates snapshot and planner already
/// planned a target, else planned now one target at a time off the UI thread, stopping
/// with the reason `stopped` gives.
async fn craft_plans(
    state: &Arc<State>,
    key: PlanKey,
    profile: &domain::BuildProfile,
    wanted: Vec<SlotTarget>,
    source: Arc<dyn CraftOptionSource>,
    rates: Arc<pricing::Snapshot>,
    stopped: &(dyn Fn() -> Option<&'static str> + Send + Sync),
) -> Result<Vec<CraftPlanSummary>, String> {
    {
        let mut cache = state
            .upgrades
            .plans
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if cache.key.as_ref() != Some(&key) {
            *cache = PlanCache {
                key: Some(key.clone()),
                by_target: Vec::new(),
            };
        }
    }
    let mut out = Vec::new();
    for target in wanted {
        let cached = state
            .upgrades
            .plans
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&target)
            .cloned();
        let plans = match cached {
            Some(plans) => plans,
            None => {
                if let Some(reason) = stopped() {
                    return Err(reason.into());
                }
                let one = domain::BuildProfile {
                    slots: vec![target.clone()],
                    ..profile.clone()
                };
                let (source, rates) = (source.clone(), rates.clone());
                let plans = tauri::async_runtime::spawn_blocking(move || {
                    source.plans(&one, rates.as_ref() as &dyn domain::Rates)
                })
                .await
                .map_err(|e| format!("could not plan the crafts: {e}"))?;
                let mut cache = state
                    .upgrades
                    .plans
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if cache.key.as_ref() == Some(&key) {
                    cache.by_target.push((target, plans.clone()));
                }
                plans
            }
        };
        out.extend(plans);
    }
    Ok(out)
}
