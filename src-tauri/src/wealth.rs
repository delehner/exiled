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

use pricing::{WealthLog, WealthSnapshot};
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
    currencies: Vec<&'static str>,
    /// The last snapshot's counts, to prefill the form.
    last_counts: BTreeMap<String, u64>,
}

fn view(log: &WealthLog) -> WealthView {
    WealthView {
        snapshots: log.snapshots.clone(),
        currencies: pricing::wealth_currencies().collect(),
        last_counts: log.last_counts(),
    }
}

#[tauri::command]
pub fn get_wealth(state: tauri::State<'_, Arc<State>>) -> WealthView {
    view(&lock(&state.wealth.log))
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
    let log = state.wealth.update(|log| log.push(snapshot)).await?;
    Ok(view(&log))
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
    Ok(view(&log))
}
