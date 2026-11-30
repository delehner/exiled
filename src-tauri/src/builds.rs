//! The imported Path of Building (PoE 2) build and its price.
//!
//! The player pastes a PoB export code in the Build view; it is decoded with the `build`
//! crate and only the code is saved, in `build.json` in the app config dir. Build site
//! URLs are never fetched. The code is never logged.
//!
//! Policy (ADR 0006): `price_build` runs only on the player's click on "Price this build".
//! Its trade searches go one at a time through the pricer's rate limiter, with progress
//! (`build-price` events), waits and a cancel button; with trade pricing off in the
//! settings only uniques are priced (poe2scout). One run at a time.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, WebviewWindow};

use crate::{BusyGuard, State};

const FILE: &str = "build.json";
/// Event with a `pricing::BuildProgress` payload while a build is priced.
const PROGRESS_EVENT: &str = "build-price";

/// What `build.json` holds: the export code only.
#[derive(Serialize, Deserialize)]
struct Stored {
    code: String,
}

/// Build state kept by the app.
pub struct Builds {
    file: PathBuf,
    /// Code read from `build.json` at startup, decoded on first use.
    stored_code: Mutex<Option<String>>,
    /// The decoded active build.
    current: Mutex<Option<Arc<build::Build>>>,
    /// Last build price result (also partial ones), until the build changes.
    cost: Mutex<Option<pricing::BuildCost>>,
    busy: AtomicBool,
    cancel: AtomicBool,
}

impl Builds {
    /// Reads the saved code (not decoded yet). A missing or invalid file means no build.
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let stored_code = match std::fs::read_to_string(&file) {
            Ok(text) => match serde_json::from_str::<Stored>(&text) {
                Ok(s) => Some(s.code),
                Err(e) => {
                    log::warn!("build file is invalid, ignoring it: {e}");
                    None
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                log::warn!("build file unreadable, ignoring it: {e}");
                None
            }
        };
        Self {
            file,
            stored_code: Mutex::new(stored_code),
            current: Mutex::new(None),
            cost: Mutex::new(None),
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }

    /// The active build, decoding the saved code the first time.
    async fn active(&self) -> Result<Option<Arc<build::Build>>, String> {
        let current = lock(&self.current).clone();
        if current.is_some() {
            return Ok(current);
        }
        let Some(code) = lock(&self.stored_code).clone() else {
            return Ok(None);
        };
        match decode(code).await {
            Ok(build) => {
                *lock(&self.current) = Some(build.clone());
                Ok(Some(build))
            }
            Err(e) => {
                // A saved code that no longer decodes (e.g. a format change) is dropped
                // from memory; the player imports again.
                *lock(&self.stored_code) = None;
                Err(e)
            }
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn decode(code: String) -> Result<Arc<build::Build>, String> {
    tauri::async_runtime::spawn_blocking(move || build::decode(&code))
        .await
        .map_err(|e| format!("could not decode the build: {e}"))?
        .map(Arc::new)
        .map_err(|e| format!("could not read the build code: {e}"))
}

/// Writes `build.json` atomically (temp file + rename).
fn save(file: &Path, code: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string(&Stored {
        code: code.to_string(),
    })
    .map_err(std::io::Error::other)?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, file)
}

fn remove(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The active build, or `None` when none was imported.
#[tauri::command]
pub async fn get_build(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Option<build::BuildSummary>, String> {
    let state = state.inner().clone();
    Ok(state.builds.active().await?.map(|b| b.summary()))
}

/// Decodes a pasted PoB export code, makes it the active build and saves the code.
#[tauri::command]
pub async fn import_build(
    state: tauri::State<'_, Arc<State>>,
    code: String,
) -> Result<build::BuildSummary, String> {
    let state = state.inner().clone();
    let builds = &state.builds;
    if builds.busy.load(Ordering::SeqCst) {
        return Err("The build is being priced; cancel it first".into());
    }
    let code = code.trim().to_string();
    let decoded = decode(code.clone()).await?;
    let file = builds.file.clone();
    let to_save = code.clone();
    tauri::async_runtime::spawn_blocking(move || save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save the build: {e}"))?
        .map_err(|e| format!("could not save the build: {e}"))?;
    let summary = decoded.summary();
    *lock(&builds.stored_code) = Some(code);
    *lock(&builds.current) = Some(decoded);
    *lock(&builds.cost) = None;
    Ok(summary)
}

/// Forgets the active build and deletes `build.json`.
#[tauri::command]
pub async fn clear_build(state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    let state = state.inner().clone();
    let builds = &state.builds;
    if builds.busy.load(Ordering::SeqCst) {
        return Err("The build is being priced; cancel it first".into());
    }
    let file = builds.file.clone();
    tauri::async_runtime::spawn_blocking(move || remove(&file))
        .await
        .map_err(|e| format!("could not remove the build: {e}"))?
        .map_err(|e| format!("could not remove the build: {e}"))?;
    *lock(&builds.stored_code) = None;
    *lock(&builds.current) = None;
    *lock(&builds.cost) = None;
    Ok(())
}

/// The last build price result for the active build, if any.
#[tauri::command]
pub fn get_build_cost(state: tauri::State<'_, Arc<State>>) -> Option<pricing::BuildCost> {
    lock(&state.builds.cost).clone()
}

/// Prices the active build. Only the "Price this build" button calls it: trade searches
/// one at a time through the rate limiter (progress as `build-price` events), only with
/// trade pricing on (otherwise uniques only), stopped by `cancel_build_price`. Reads no
/// clipboard and sends nothing to the game.
#[tauri::command]
pub async fn price_build(
    window: WebviewWindow,
    state: tauri::State<'_, Arc<State>>,
) -> Result<pricing::BuildCost, String> {
    let state = state.inner().clone();
    let builds = &state.builds;
    let build = builds
        .active()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    if builds.busy.swap(true, Ordering::SeqCst) {
        return Err("The build is already being priced".into());
    }
    let _busy = BusyGuard(&builds.busy);
    builds.cancel.store(false, Ordering::SeqCst);

    let slots: Vec<pricing::BuildSlot> = build
        .equipped_items()
        .into_iter()
        .filter_map(|e| {
            Some(pricing::BuildSlot {
                slots: e.slots,
                item: e.item?,
            })
        })
        .collect();
    let options = pricing::BuildCostOptions {
        trade_enabled: state.settings().trade_enabled,
    };
    let progress = move |p: pricing::BuildProgress| {
        let _ = window.emit(PROGRESS_EVENT, p);
    };
    let cost = state
        .pricer
        .price_build(&slots, options, &builds.cancel, &progress)
        .await;
    log::info!(
        "build priced: {} slots, {} trade searches{}",
        cost.slots.len(),
        cost.searches,
        cost.stopped
            .as_deref()
            .map(|s| format!(", stopped: {s}"))
            .unwrap_or_default()
    );
    // Keep the result only if the build did not change meanwhile (import is refused
    // while busy, so it can't, but stay safe).
    let same = lock(&builds.current)
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, &build));
    if same {
        *lock(&builds.cost) = Some(cost.clone());
    }
    Ok(cost)
}

/// Stops a running build price before its next search (the one in flight finishes).
#[tauri::command]
pub fn cancel_build_price(state: tauri::State<'_, Arc<State>>) {
    state.builds.cancel.store(true, Ordering::SeqCst);
}
