//! Upgrade suggestions (issue #65): compare the last checked item with a slot of the
//! build, rank the ways to improve each slot by gain per divine, and plan the whole build
//! within a budget (`crates/upgrades`).
//!
//! Policy (ADR 0006, `docs/architecture.md`, "Policy matrix"): only data already in
//! memory: the build, its last "Price this build" result, the last checked item and the
//! poe2scout rates (`Pricer::rates_snapshot`, refreshed as a price check does). Never a
//! trade search, never a clipboard read. Without a build price the view asks for the
//! "Price this build" click.

use std::sync::{Arc, Mutex, PoisonError, RwLock};

use domain::{SlotComparison, UpgradeReport};
use serde::Serialize;
use upgrades::{CraftOptionSource, NoCraftOptions};

use crate::{CheckEvent, State};

/// The upgrades' state: the last checked item (until #63 adds the shared `last_check`)
/// and where craft options come from (#67 sets the crafting engine's).
pub struct Upgrades {
    last_checked: Mutex<Option<Checked>>,
    craft_source: RwLock<Arc<dyn CraftOptionSource>>,
}

/// The last price-checked item (parsed, never the clipboard text) and its quote.
#[derive(Clone)]
struct Checked {
    item: item_parser::Item,
    quote: Option<pricing::Quote>,
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            last_checked: Mutex::new(None),
            craft_source: RwLock::new(Arc::new(NoCraftOptions)),
        }
    }
}

impl Upgrades {
    /// Keeps the item of a price check (and its price, when there is one).
    pub fn remember_check(&self, event: &CheckEvent) {
        let checked = match event {
            CheckEvent::Priced { item, quote } => Some(Checked {
                item: item.clone(),
                quote: Some((**quote).clone()),
            }),
            CheckEvent::NoPrice { item, .. } | CheckEvent::Parsed { item } => Some(Checked {
                item: item.clone(),
                quote: None,
            }),
            CheckEvent::NotAnItem => None,
        };
        *self
            .last_checked
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = checked;
    }

    fn checked(&self) -> Option<Checked> {
        self.last_checked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn craft_source(&self) -> Arc<dyn CraftOptionSource> {
        self.craft_source
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Where craft options come from; the crafting integration (#67) sets the engine's.
    #[allow(dead_code)]
    pub fn set_craft_source(&self, source: Arc<dyn CraftOptionSource>) {
        *self
            .craft_source
            .write()
            .unwrap_or_else(PoisonError::into_inner) = source;
    }
}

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
    let checked = state.upgrades.checked();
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
        .upgrades
        .checked()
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

/// Suggestions and the build-wide plan for an optional budget (divines) and slot. Only
/// data in memory and the poe2scout rates; never a trade search.
#[tauri::command]
pub async fn suggest_upgrades(
    state: tauri::State<'_, Arc<State>>,
    budget_divines: Option<f64>,
    slot: Option<String>,
) -> Result<UpgradeReport, String> {
    let state = state.inner().clone();
    report(&state, budget_divines, slot).await
}

/// The report the view and the agent's `suggest_upgrades` tool (#66) share, so both give
/// the same answer for the same budget and slot.
pub async fn report(
    state: &Arc<State>,
    budget_divines: Option<f64>,
    slot: Option<String>,
) -> Result<UpgradeReport, String> {
    if budget_divines.is_some_and(|b| !b.is_finite() || b < 0.0) {
        return Err("The budget must be zero or more divines".into());
    }
    let (profile, cost) = state
        .builds
        .profile_and_cost()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    let checked = state.upgrades.checked();
    let source = state.upgrades.craft_source();
    let rates = state.pricer.rates_snapshot().await;
    tauri::async_runtime::spawn_blocking(move || {
        let rates_ref = rates.as_deref().map(|r| r as &dyn domain::Rates);
        let plans = match rates_ref {
            Some(r) => source.plans(&profile, r),
            None => Vec::new(),
        };
        let price = checked
            .as_ref()
            .and_then(|c| c.quote.as_ref())
            .map(|q| q.to_price(rates_ref));
        upgrades::report(&upgrades::Inputs {
            profile: &profile,
            cost: cost.as_ref(),
            checked: checked.as_ref().map(|c| (&c.item, price.as_ref())),
            plans: &plans,
            rates: rates_ref,
            equipped: &[],
            budget_divines,
            slot: slot.as_deref(),
        })
    })
    .await
    .map_err(|e| format!("could not compute the upgrades: {e}"))
}

fn item_name(item: &item_parser::Item) -> String {
    item.name.clone().unwrap_or_else(|| item.base_type.clone())
}
