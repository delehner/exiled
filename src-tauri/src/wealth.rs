//! Wealth chart: snapshots of the player's gear and currency value over time
//! (`pricing::wealth`), kept in `wealth.json` in the app config dir (capped).
//!
//! Policy: there is no allowed way to read the stash (no memory or screen reading; GGG's
//! account stash OAuth needs an approved app), so the currency counts are typed by the
//! player. The gear value is the last build price already in memory. A snapshot is taken
//! only on the player's click and asks poe2scout for rates (refreshed when stale); never a
//! trade search, never the clipboard. Nothing leaves the machine.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use pricing::{HeldCount, WealthLog, WealthSnapshot};
use serde::Serialize;

use crate::State;

const FILE: &str = "wealth.json";

pub struct Wealth {
    file: PathBuf,
    log: Mutex<WealthLog>,
    /// Serializes the read-modify-write of the file.
    save_lock: tauri::async_runtime::Mutex<()>,
}

impl Wealth {
    /// Reads `wealth.json`; empty when missing or unusable.
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let log = match std::fs::read_to_string(&file) {
            Ok(text) => {
                let (log, ok) = WealthLog::from_json(&text);
                if !ok {
                    log::warn!("wealth file is invalid or from a newer version, starting empty");
                }
                log
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => WealthLog::default(),
            Err(e) => {
                log::warn!("wealth file unreadable, starting empty: {e}");
                WealthLog::default()
            }
        };
        Self {
            file,
            log: Mutex::new(log),
            save_lock: tauri::async_runtime::Mutex::new(()),
        }
    }

    async fn update(&self, change: impl FnOnce(&mut WealthLog)) -> Result<WealthLog, String> {
        let _guard = self.save_lock.lock().await;
        let mut log = lock(&self.log).clone();
        change(&mut log);
        let text = log.to_json();
        let file = self.file.clone();
        tauri::async_runtime::spawn_blocking(move || crate::builds::write_atomic(&file, &text))
            .await
            .map_err(|e| format!("could not save the wealth chart: {e}"))?
            .map_err(|e| format!("could not save the wealth chart: {e}"))?;
        *lock(&self.log) = log.clone();
        Ok(log)
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the Wealth view shows.
#[derive(Serialize)]
pub struct WealthView {
    snapshots: Vec<WealthSnapshot>,
    /// Currencies the form offers.
    currencies: Vec<String>,
    /// The counts to prefill the form with (the last snapshot's, then what was set since).
    last_counts: BTreeMap<String, u64>,
    /// When each count was last set (typed, or taken from a copied stack).
    held: BTreeMap<String, HeldCount>,
    /// The gear value the next snapshot takes, from the last build price (automatic).
    gear: Option<GearLine>,
}

/// The gear line of Wealth: nothing to type, it comes from "Price this build".
#[derive(Serialize)]
pub struct GearLine {
    /// Recommended total, in `unit`.
    value: f64,
    unit: String,
    /// Slots without a price in `value`.
    missing: usize,
    /// When the build price ended (Unix seconds).
    priced_at: Option<u64>,
}

fn view(log: &WealthLog, gear: Option<GearLine>) -> WealthView {
    let mut currencies: Vec<String> = pricing::wealth_currencies().map(String::from).collect();
    // Currencies set from a copied stack (essences, omens...) join the form.
    currencies.extend(
        log.held
            .keys()
            .filter(|name| !currencies.contains(name))
            .cloned()
            .collect::<Vec<_>>(),
    );
    WealthView {
        snapshots: log.snapshots.clone(),
        currencies,
        last_counts: log.last_counts(),
        held: log.held.clone(),
        gear,
    }
}

async fn gear_line(state: &Arc<State>) -> Option<GearLine> {
    let league = crate::builds::current_league(state).await;
    let cost = state.builds.current_cost(league.as_deref())?;
    Some(GearLine {
        value: cost.totals.recommended.value,
        unit: cost.unit.clone()?,
        missing: cost.totals.recommended.missing,
        priced_at: Some(cost.priced_at).filter(|t| *t > 0),
    })
}

#[tauri::command]
pub async fn get_wealth(state: tauri::State<'_, Arc<State>>) -> Result<WealthView, String> {
    let state = state.inner().clone();
    let gear = gear_line(&state).await;
    let log = lock(&state.wealth.log).clone();
    Ok(view(&log, gear))
}

/// Takes a snapshot now: the typed `counts` at poe2scout's prices and the last build
/// price as the gear value. On the player's click only.
#[tauri::command]
pub async fn add_wealth_snapshot(
    state: tauri::State<'_, Arc<State>>,
    counts: BTreeMap<String, u64>,
) -> Result<WealthView, String> {
    let state = state.inner().clone();
    let league = crate::builds::current_league(&state).await;
    let gear = state.builds.current_cost(league.as_deref());
    let snapshot = state
        .pricer
        .wealth_snapshot(counts, gear.as_ref())
        .await
        .map_err(|e| e.to_string())?;
    let log = state
        .wealth
        .update(|log| {
            log.hold_snapshot_counts(&snapshot.counts, snapshot.at);
            log.push(snapshot);
        })
        .await?;
    Ok(view(&log, gear_line(&state).await))
}

/// The copied item as a Wealth currency: a stackable currency (a `Stack Size: N/M` line)
/// by its English name, which is the key of the counts. What the item view offers.
#[derive(Serialize)]
pub struct WealthTarget {
    currency: String,
    stack: u64,
    held: Option<HeldCount>,
}

/// The currency and stack of an item, when it is a stackable currency.
pub(crate) fn stack_of(item: &item_parser::Item) -> Option<(String, u64)> {
    let stack = item.stack_size?;
    if item.rarity != item_parser::Rarity::Currency || item.base_type.len() > 64 {
        return None;
    }
    let name = item.base_type.trim();
    (!name.is_empty() && stack.current > 0).then(|| (name.to_string(), u64::from(stack.current)))
}

/// Memory only: whether the last checked item can update Wealth, and what Wealth holds of
/// it now. No request, no clipboard.
#[tauri::command]
pub fn get_wealth_target(state: tauri::State<'_, Arc<State>>) -> Option<WealthTarget> {
    let (currency, stack) = stack_of(&state.last_check()?)?;
    let held = lock(&state.wealth.log).held.get(&currency).copied();
    Some(WealthTarget {
        currency,
        stack,
        held,
    })
}

/// A count set from a copied stack, with what it was before, for the undo toast.
#[derive(Clone, Serialize)]
pub struct StackApplied {
    currency: String,
    stack: u64,
    previous: Option<HeldCount>,
    now: HeldCount,
    add: bool,
}

/// Sets the Wealth count of the item's currency to its stack (`add` = adds it to the count
/// instead). The name must be a currency poe2scout prices (or one the form already
/// offers), so a typo-like name never lands in Wealth. No request beyond the poe2scout
/// snapshot a price check also uses; never a trade search or a clipboard read.
pub(crate) async fn apply_stack(
    state: &Arc<State>,
    item: &item_parser::Item,
    add: bool,
) -> Result<StackApplied, String> {
    let (currency, stack) = stack_of(item).ok_or("not a stackable currency")?;
    if !pricing::wealth_currencies().any(|c| c == currency) {
        let priced = match state.pricer.rates_snapshot().await {
            Some(rates) => rates.currency_value(&currency).is_some(),
            None => false,
        };
        if !priced {
            return Err("Wealth has no price for this currency".into());
        }
    }
    let mode = if add {
        pricing::StackMode::Add
    } else {
        pricing::StackMode::Replace
    };
    let at = pricing::now_secs();
    let mut applied = None;
    state
        .wealth
        .update(|log| {
            let before = log.held.get(&currency).copied();
            let count = WealthLog::stacked(before, stack, mode);
            let previous = log.set_held(&currency, count, at);
            applied = Some(StackApplied {
                currency: currency.clone(),
                stack,
                previous,
                now: HeldCount { count, at },
                add,
            });
        })
        .await?;
    applied.ok_or_else(|| "could not update Wealth".into())
}

/// "Update in Wealth" on the player's click, in the mode chosen in the item view.
#[tauri::command]
pub async fn wealth_apply_stack(
    state: tauri::State<'_, Arc<State>>,
    add: bool,
) -> Result<StackApplied, String> {
    let state = state.inner().clone();
    let item = state.last_check().ok_or("no item")?;
    apply_stack(&state, &item, add).await
}

/// Undo of a count set from a stack: puts back what the currency held before.
#[tauri::command]
pub async fn wealth_undo_stack(
    state: tauri::State<'_, Arc<State>>,
    currency: String,
    previous: Option<HeldCount>,
) -> Result<(), String> {
    let state = state.inner().clone();
    if currency.is_empty() || currency.len() > 64 {
        return Err("invalid currency".into());
    }
    state
        .wealth
        .update(|log| log.restore_held(&currency, previous))
        .await?;
    Ok(())
}

/// Deletes the snapshot taken at `at` (Unix seconds).
#[tauri::command]
pub async fn delete_wealth_snapshot(
    state: tauri::State<'_, Arc<State>>,
    at: u64,
) -> Result<WealthView, String> {
    let state = state.inner().clone();
    let log = state
        .wealth
        .update(|log| {
            log.remove(at);
        })
        .await?;
    Ok(view(&log, gear_line(&state).await))
}
