//! Wealth chart: snapshots of the player's gear and currency value over time
//! (`pricing::wealth`), kept in `wealth.json` in the app config dir (capped), one part per
//! league. Every command reads and writes only the league selected in Settings (else the
//! single current league); with none decidable, Wealth asks for one (error code
//! `no_league`, never another league's data).
//! Entries of an older file that name no league join the selected league the first time
//! one is known.
//!
//! Policy: there is no allowed way to read the stash (no memory or screen reading; GGG's
//! account stash OAuth needs an approved app), so the currency counts are typed by the
//! player. The gear value is what the league's characters' equipped (captured) items are
//! worth: per slot, the captured gear's last price run or the F2 price of the item put in
//! it, already in memory (never the build's target price). Each snapshot also keeps each
//! character's own value, for the "Personagem" view (change `character-profiles`): the
//! active profile's only, nothing in the neutral state. A snapshot is taken
//! only on the player's click and asks poe2scout for rates (refreshed when stale); never a
//! trade search, never the clipboard. Nothing leaves the machine.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use pricing::{HeldCount, LeagueWealth, WealthLog, WealthSnapshot};
use serde::Serialize;

use crate::State;

const FILE: &str = "wealth.json";

pub struct Wealth {
    file: PathBuf,
    log: Mutex<WealthLog>,
    /// Serializes the read-modify-write of the file.
    save_lock: tauri::async_runtime::Mutex<()>,
    /// The last count set from a stack, which "Undo" may put back: kept here, never taken
    /// from the webview.
    last_stack: Mutex<Option<UndoRecord>>,
    next_undo_id: AtomicU64,
}

/// What "Undo" restores, and the count it expects to find.
struct UndoRecord {
    id: u64,
    /// The league the count was set in.
    league: String,
    currency: String,
    previous: Option<HeldCount>,
    now: HeldCount,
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
            last_stack: Mutex::new(None),
            next_undo_id: AtomicU64::new(1),
        }
    }

    async fn update(&self, change: impl FnOnce(&mut WealthLog)) -> Result<WealthLog, WealthError> {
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

/// What the Wealth view shows: the selected league's part only.
#[derive(Serialize)]
pub struct WealthView {
    /// The league shown (the one selected in Settings).
    league: String,
    snapshots: Vec<WealthSnapshot>,
    /// Currencies the form offers.
    currencies: Vec<String>,
    /// The counts to prefill the form with (the last snapshot's, then what was set since).
    last_counts: BTreeMap<String, u64>,
    /// When each count was last set (typed, or taken from a copied stack).
    held: BTreeMap<String, HeldCount>,
    /// The gear value the next snapshot takes: every character of the league's equipped
    /// items (automatic); `None` without poe2scout rates.
    gear: Option<pricing::GearValue>,
    /// The active profile (`None` in the neutral state: the "Personagem" view shows
    /// nothing, never another profile).
    active: Option<String>,
    /// The active profile's own gear value now; `None` without one or without rates.
    active_gear: Option<pricing::GearValue>,
}

/// The league's gear now, and the active profile's name.
struct GearNow {
    gear: Option<pricing::LeagueGear>,
    active: Option<String>,
}

fn view(league: &str, log: &WealthLog, now: GearNow) -> WealthView {
    let active_gear = now.active.as_ref().and_then(|name| {
        now.gear
            .as_ref()
            .and_then(|g| g.characters.get(name).cloned())
    });
    let part = log.view_of(league);
    let mut currencies: Vec<String> = pricing::wealth_currencies().map(String::from).collect();
    // Currencies set from a copied stack (essences, omens...) join the form.
    currencies.extend(
        part.held
            .keys()
            .filter(|name| !currencies.contains(name))
            .cloned()
            .collect::<Vec<_>>(),
    );
    WealthView {
        league: league.to_string(),
        last_counts: part.last_counts(),
        // One spelling for the league shown (an old snapshot may differ in letter case).
        snapshots: part
            .snapshots
            .into_iter()
            .map(|s| WealthSnapshot {
                league: Some(league.to_string()),
                ..s
            })
            .collect(),
        currencies,
        held: part.held,
        gear: now.gear.map(|g| g.total),
        active: now.active,
        active_gear,
    }
}

/// The league Wealth reads and writes now: the one selected in Settings, else the single
/// current league (never a cached snapshot's league; none decidable = `no_league`).
/// Entries of an older file that name no league move into it the first time it is known
/// (saved right away). Never another league.
async fn selected_league(state: &Arc<State>) -> Result<String, WealthError> {
    let league = crate::builds::current_league(state)
        .await
        .filter(|l| !l.trim().is_empty())
        .ok_or_else(|| WealthError::from(pricing::Error::NoLeague))?;
    if !lock(&state.wealth.log).unassigned.is_empty() {
        let mut moved = false;
        state
            .wealth
            .update(|log| moved = log.adopt_unassigned(&league))
            .await?;
        if moved {
            log::info!("wealth entries without a league moved to the selected league");
        }
    }
    Ok(league)
}

/// A gear price run saved before prices were kept on the captured items: its trusted
/// prices go onto the items that still have none (only items it priced, by slot and
/// item). Memory and the saved file only, no request; a no-op once they have prices.
fn adopt_saved_gear_run(state: &State, league: &str) {
    let Some(character) = state.gear.active_name() else {
        return;
    };
    if let Some(cost) = state.builds.current_gear_cost(Some(league)) {
        state.gear.record_run_prices(&character, &cost, true);
    }
}

/// What each character of the league wears is worth in `league` (see
/// `pricing::Snapshot::league_gear`): each captured item's own price. Read-only: the
/// poe2scout rates already in memory, never a request (no gear without them).
fn gear_line(state: &State, league: &str) -> GearNow {
    adopt_saved_gear_run(state, league);
    let (characters, active) = state.gear.league_equipped();
    let gear = state
        .pricer
        .cached_rates()
        .filter(|snap| same_league(Some(&snap.league), league))
        .map(|snap| snap.league_gear(&characters));
    GearNow { gear, active }
}

#[tauri::command]
pub async fn get_wealth(state: tauri::State<'_, Arc<State>>) -> Result<WealthView, WealthError> {
    let state = state.inner().clone();
    let league = selected_league(&state).await?;
    // The active profile as the log and the league say now (never a stale one).
    state.gear.resync(&state);
    let gear = gear_line(&state, &league);
    let log = lock(&state.wealth.log).clone();
    Ok(view(&league, &log, gear))
}

/// Takes a snapshot now: the typed `counts` at poe2scout's prices and the league's
/// characters' equipped items as the gear (each one's value kept too). On the player's
/// click only.
#[tauri::command]
pub async fn add_wealth_snapshot(
    state: tauri::State<'_, Arc<State>>,
    counts: BTreeMap<String, u64>,
) -> Result<WealthView, WealthError> {
    check_counts(&counts)?;
    let state = state.inner().clone();
    let league = selected_league(&state).await?;
    // The profiles of the league just resolved (never the previous league's).
    state.gear.resync(&state);
    adopt_saved_gear_run(&state, &league);
    let (characters, _) = state.gear.league_equipped();
    let snapshot = state
        .pricer
        .wealth_snapshot(counts, &characters)
        .await
        .map_err(WealthError::from)?;
    // Valued with the selected league's prices only (Settings may change meanwhile).
    if !same_league(snapshot.league.as_deref(), &league) {
        return Err(WealthError::league_changed());
    }
    let log = state
        .wealth
        .update(|log| {
            let part = log.league_mut(&league);
            part.hold_snapshot_counts(&snapshot.counts, snapshot.at);
            part.push(snapshot);
        })
        .await?;
    let gear = gear_line(&state, &league);
    Ok(view(&league, &log, gear))
}

/// A Wealth error: the English text (for logs and as a fallback) and, when the overlay
/// has it in the player's language, a code (`error.<code>` in `src/lib/i18n`).
#[derive(Debug, Serialize)]
pub struct WealthError {
    message: String,
    code: Option<pricing::ErrorCode>,
}

impl WealthError {
    /// The league changed in Settings while a snapshot was valued: nothing was saved.
    fn league_changed() -> Self {
        Self {
            message: "the league changed in Settings meanwhile; nothing was saved".into(),
            code: Some(pricing::ErrorCode {
                code: "league_changed",
                params: BTreeMap::new(),
            }),
        }
    }
}

impl From<pricing::Error> for WealthError {
    fn from(e: pricing::Error) -> Self {
        Self {
            message: e.to_string(),
            code: Some(e.code()),
        }
    }
}

impl From<String> for WealthError {
    fn from(message: String) -> Self {
        Self {
            message,
            code: None,
        }
    }
}

impl From<&str> for WealthError {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

/// The most of one currency a snapshot takes (the overlay's field stops there too).
const MAX_COUNT: u64 = 1_000_000_000;
/// The most currencies one snapshot lists.
const MAX_CURRENCIES: usize = 256;

/// Typed counts from the overlay: serde already refuses anything that is not a whole number
/// from 0 up (text, NaN, negatives); here, the size of each count and of the list.
fn check_counts(counts: &BTreeMap<String, u64>) -> Result<(), &'static str> {
    if counts.len() > MAX_CURRENCIES
        || counts
            .keys()
            .any(|name| name.trim().is_empty() || name.len() > 64)
    {
        return Err("those are not Wealth currencies");
    }
    if counts.values().any(|&n| n > MAX_COUNT) {
        return Err("a count must be from 0 to 1,000,000,000");
    }
    Ok(())
}

fn same_league(a: Option<&str>, b: &str) -> bool {
    a.is_some_and(|a| a.trim().eq_ignore_ascii_case(b.trim()))
}

/// The copied item as a Wealth currency: a stackable currency (a `Stack Size: N/M` line)
/// by its English name, which is the key of the counts. What the item view offers.
#[derive(Serialize)]
pub struct WealthTarget {
    currency: String,
    stack: u64,
    held: Option<HeldCount>,
    /// The price check this target is for (see `StackApplied::check_id`).
    check_id: u64,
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
    // What the selected league holds (none known yet: no count to show).
    let held = state.pricer.current_league().and_then(|league| {
        lock(&state.wealth.log)
            .view_of(&league)
            .held
            .get(&currency)
            .copied()
    });
    Some(WealthTarget {
        currency,
        stack,
        held,
        check_id: state.check_id(),
    })
}

/// A count set from a copied stack, with what it was before, for the undo toast.
#[derive(Clone, Serialize)]
pub struct StackApplied {
    /// Which count "Undo" puts back: only the latest one can be undone.
    id: u64,
    /// The price check this was applied for.
    check_id: u64,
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
    check_id: u64,
) -> Result<StackApplied, WealthError> {
    let (currency, stack) = stack_of(item).ok_or("not a stackable currency")?;
    let league = selected_league(state).await?;
    if !known_currency(state, &league, &currency).await {
        return Err("Wealth has no price for this currency".into());
    }
    let mode = if add {
        pricing::StackMode::Add
    } else {
        pricing::StackMode::Replace
    };
    let at = pricing::now_secs();
    let id = state.wealth.next_undo_id.fetch_add(1, Ordering::SeqCst);
    let mut applied = None;
    state
        .wealth
        .update(|log| {
            let part = log.league_mut(&league);
            let before = part.held.get(&currency).copied();
            let count = LeagueWealth::stacked(before, stack, mode);
            let previous = part.set_held(&currency, count, at);
            applied = Some(StackApplied {
                id,
                check_id,
                currency: currency.clone(),
                stack,
                previous,
                now: HeldCount { count, at },
                add,
            });
        })
        .await?;
    let applied = applied.ok_or("could not update Wealth")?;
    *lock(&state.wealth.last_stack) = Some(UndoRecord {
        id,
        league,
        currency: applied.currency.clone(),
        previous: applied.previous,
        now: applied.now,
    });
    Ok(applied)
}

/// A currency Wealth may hold: one it lists, or one poe2scout prices in `league`, so a
/// typo-like name never lands in Wealth.
async fn known_currency(state: &Arc<State>, league: &str, name: &str) -> bool {
    if name.is_empty() || name.len() > 64 {
        return false;
    }
    if pricing::wealth_currencies().any(|c| c == name) {
        return true;
    }
    match state.pricer.rates_snapshot().await {
        Some(rates) => {
            same_league(Some(&rates.league), league) && rates.currency_value(name).is_some()
        }
        None => false,
    }
}

/// "Update in Wealth" on the player's click, in the mode chosen in the item view.
#[tauri::command]
pub async fn wealth_apply_stack(
    state: tauri::State<'_, Arc<State>>,
    add: bool,
) -> Result<StackApplied, WealthError> {
    let state = state.inner().clone();
    let checked = state.last_checked().ok_or("no item")?;
    apply_stack(&state, &checked.item, add, checked.id).await
}

/// Undo of the last count set from a stack: puts back what the currency held before. The
/// webview only names which one (`id`); what to restore is the app's own record, and
/// nothing is undone when the count is no longer the one the stack set.
#[tauri::command]
pub async fn wealth_undo_stack(
    state: tauri::State<'_, Arc<State>>,
    id: u64,
) -> Result<(), WealthError> {
    let state = state.inner().clone();
    let record = {
        let mut last = lock(&state.wealth.last_stack);
        match last.take() {
            Some(r) if r.id == id => r,
            other => {
                *last = other;
                return Err("nothing to undo".into());
            }
        }
    };
    if !known_currency(&state, &record.league, &record.currency).await {
        return Err("invalid currency".into());
    }
    let mut result = Ok(());
    state
        .wealth
        .update(|log| {
            // In the league the count was set in, whatever is selected now.
            result = log
                .league_mut(&record.league)
                .undo_held(&record.currency, record.now, record.previous)
                .map_err(WealthError::from);
        })
        .await?;
    result
}

/// Deletes the snapshot taken at `at` (Unix seconds) in the selected league.
#[tauri::command]
pub async fn delete_wealth_snapshot(
    state: tauri::State<'_, Arc<State>>,
    at: u64,
) -> Result<WealthView, WealthError> {
    let state = state.inner().clone();
    let league = selected_league(&state).await?;
    let log = state
        .wealth
        .update(|log| {
            log.league_mut(&league).remove(at);
        })
        .await?;
    let gear = gear_line(&state, &league);
    Ok(view(&league, &log, gear))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_counts_are_bounded() {
        let one = |name: &str, n: u64| BTreeMap::from([(name.to_string(), n)]);
        assert!(check_counts(&one("Chaos Orb", 0)).is_ok());
        assert!(check_counts(&one("Chaos Orb", MAX_COUNT)).is_ok());
        assert!(check_counts(&one("Chaos Orb", MAX_COUNT + 1)).is_err());
        assert!(check_counts(&one(" ", 1)).is_err());
        assert!(check_counts(&one(&"x".repeat(65), 1)).is_err());
        // Text, NaN and negatives never get here: serde refuses them for a u64.
        assert!(
            serde_json::from_str::<BTreeMap<String, u64>>(r#"{"Chaos Orb":"0dsadasd"}"#).is_err()
        );
        assert!(serde_json::from_str::<BTreeMap<String, u64>>(r#"{"Chaos Orb":-1}"#).is_err());
        assert!(serde_json::from_str::<BTreeMap<String, u64>>(r#"{"Chaos Orb":1.5}"#).is_err());
    }
}
