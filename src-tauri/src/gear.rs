//! Guided gear capture (`domain::capture`): the character's equipment, item by item, with
//! the price-check hotkey.
//!
//! Policy (CLAUDE.md, non-negotiables, ADR 0007): the game cannot be read, so the player
//! hovers each slot of the character panel and presses the price-check hotkey. Every press
//! is the single, manual Ctrl+C the hotkey always sends (`capture::item_text`, called once
//! per press in `price_check`); while a session is active the parsed item goes to the slot
//! asked for instead of the item view. Nothing here sends input, reads the screen or
//! notices the panel opening: the app says so in the UI, and shows how old each slot is.
//!
//! Saved per character (name and class from the game log, or typed by the player when the
//! log does not know them) in `gear.json` in the app config dir, local only. The active
//! character's items are put on the build (`builds::Overlay`), so the Build, Upgrades and
//! Craft views see them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use domain::capture::{
    CaptureSession, CharacterGear, CharacterId, GearStore, Offer, SessionView, route_press,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::State;
use crate::builds::{Overlay, write_atomic};

const FILE: &str = "gear.json";
/// Event with the session's [`SessionView`] (`null` when it ended).
const SESSION_EVENT: &str = "capture-state";
/// Event with a short code when a press gave no item (`not_item`) or the item did not fit
/// (`mismatch`); the view shows the matching text.
const NOTICE_EVENT: &str = "capture-notice";
/// Event with the [`GearInfo`] when the saved gear or the active character changed.
const GEAR_EVENT: &str = "gear-changed";

/// Gear state kept by the app.
pub struct Gear {
    file: PathBuf,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    store: GearStore,
    session: Option<CaptureSession>,
}

/// What a press made of: the error of a press that read no item.
pub enum PressError {
    /// The copy was not allowed or produced no text (game not in front, setting off...).
    NoText,
    Parse(item_parser::ParseError),
}

impl Gear {
    /// Reads `gear.json`; a missing or invalid file is an empty store (logged without its
    /// content).
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let store = match std::fs::read_to_string(&file) {
            Ok(text) => match serde_json::from_str::<GearStore>(&text) {
                Ok(store) => store.sanitized(),
                Err(e) => {
                    log::warn!(
                        "gear file is invalid (line {}, column {}), ignoring it",
                        e.line(),
                        e.column()
                    );
                    GearStore::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => GearStore::default(),
            Err(e) => {
                log::warn!("gear file unreadable, ignoring it: {e}");
                GearStore::default()
            }
        };
        Self {
            file,
            inner: Mutex::new(Inner {
                store,
                session: None,
            }),
        }
    }

    /// The press of the hotkey, with `read` the whole capture of it (called exactly once,
    /// capture or not). `Capture` means the press fed the session and nothing else may
    /// happen with the item; `Hub` hands the result back to the item view.
    pub fn route<E>(
        &self,
        app: &AppHandle,
        read: impl FnOnce() -> Result<item_parser::Item, E>,
    ) -> domain::capture::Routed<item_parser::Item, E> {
        // The read can take a while (the clipboard wait): not under the lock. The session
        // is worked on as a copy and kept only if it was not changed meanwhile.
        let before = lock(&self.inner).session.clone();
        let mut working = before.clone();
        let routed = route_press(working.as_mut(), read);
        if let domain::capture::Routed::Capture(offer) = &routed {
            let mut inner = lock(&self.inner);
            if inner.session == before {
                inner.session = working;
                let view = inner.session.as_ref().map(CaptureSession::view);
                let single_done = inner
                    .session
                    .as_ref()
                    .is_some_and(|s| s.is_done() && s.view().single);
                drop(inner);
                let _ = app.emit(SESSION_EVENT, view);
                if matches!(offer, Offer::NotAnItem) {
                    let _ = app.emit(NOTICE_EVENT, "not_item");
                } else if matches!(offer, Offer::Mismatch { .. }) {
                    let _ = app.emit(NOTICE_EVENT, "mismatch");
                }
                if single_done {
                    finish(app, &self.state(app), false);
                }
            }
        }
        routed
    }

    fn state(&self, app: &AppHandle) -> Arc<State> {
        app.state::<Arc<State>>().inner().clone()
    }

    /// The active character's name (`passives.rs` keys the live tree by it).
    pub(crate) fn active_name(&self) -> Option<String> {
        lock(&self.inner).store.active.clone()
    }

    /// Puts the active character's gear on the build; call after a change of the store
    /// and once at start.
    pub fn push_to_builds(&self, state: &State) {
        let overlay = overlay_of(lock(&self.inner).store.active_gear());
        state.builds.set_overlay(overlay);
        state.crafting.on_build_changed();
        state.upgrades.forget_needs();
    }

    fn save(&self, store: &GearStore) {
        let text = match serde_json::to_string(store) {
            Ok(text) => text,
            Err(e) => {
                log::warn!("could not encode the gear: {e}");
                return;
            }
        };
        if let Err(e) = write_atomic(&self.file, &text) {
            log::warn!("could not save the gear: {e}");
        }
    }

    /// The game log named a character (`name`, `class`): its saved gear becomes the active
    /// one, and when there is none the previous character's gear is taken off (it is
    /// another character now). A log that names nobody changes nothing.
    pub fn follow_log(&self, app: &AppHandle, name: &str, class: &str) {
        let state = self.state(app);
        let changed = {
            let mut inner = lock(&self.inner);
            let found = inner.store.for_log(name, class).map(|c| c.name.clone());
            if found.as_deref() == inner.store.active.as_deref() {
                false
            } else {
                inner.store.activate(found.as_deref());
                let store = inner.store.clone();
                drop(inner);
                self.save(&store);
                true
            }
        };
        if changed {
            self.push_to_builds(&state);
            let _ = app.emit(GEAR_EVENT, self.info(&state));
        }
    }

    fn info(&self, state: &State) -> GearInfo {
        let inner = lock(&self.inner);
        let log = log_character(state);
        GearInfo {
            active: inner.store.active.clone(),
            characters: inner
                .store
                .characters
                .iter()
                .map(CharacterInfo::from)
                .collect(),
            session: inner.session.as_ref().map(CaptureSession::view),
            log_character: log.as_ref().map(|(id, _)| id.clone()),
            log_class: log_class(state),
            has_code: state.builds.has_code(),
            now: now(),
        }
    }
}

/// The overlay for the active character's gear; `None` without one.
fn overlay_of(gear: Option<&CharacterGear>) -> Option<Overlay> {
    let g = gear?;
    let items = g.items();
    let empty: Vec<String> = g.empty.iter().cloned().collect();
    let fingerprint = pricing::code_hash(&format!(
        "{}|{}",
        serde_json::to_string(&items).unwrap_or_default(),
        empty.join(",")
    ));
    Some(Overlay {
        class: g.class.clone(),
        level: g.level,
        items,
        empty,
        fingerprint,
    })
}

/// What the Build view shows about the saved gear and the running capture.
#[derive(Clone, Serialize)]
pub struct GearInfo {
    active: Option<String>,
    characters: Vec<CharacterInfo>,
    session: Option<SessionView>,
    /// The character the game log names now, when it does.
    log_character: Option<CharacterId>,
    /// The class the log or the hand-set picker shows, when the log names no character.
    log_class: Option<String>,
    /// The build has an imported Path of Building code.
    has_code: bool,
    /// Seconds since the Unix epoch, for "captured N days ago".
    now: u64,
}

#[derive(Clone, Serialize)]
struct CharacterInfo {
    name: String,
    class: String,
    level: Option<u32>,
    updated_at: u64,
    /// Captured slots and when.
    slots: Vec<SlotInfo>,
    empty: Vec<String>,
}

#[derive(Clone, Serialize)]
struct SlotInfo {
    slot: String,
    captured_at: u64,
}

impl From<&CharacterGear> for CharacterInfo {
    fn from(g: &CharacterGear) -> Self {
        Self {
            name: g.name.clone(),
            class: g.class.clone(),
            level: g.level,
            updated_at: g.updated_at,
            slots: g
                .slots
                .iter()
                .map(|(slot, c)| SlotInfo {
                    slot: slot.clone(),
                    captured_at: c.captured_at,
                })
                .collect(),
            empty: g.empty.iter().cloned().collect(),
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The character the game log names (and its level), when it does.
fn log_character(state: &State) -> Option<(CharacterId, Option<u32>)> {
    let crate::game_log::LogStatus::Watching(snapshot) = state.game_log.status() else {
        return None;
    };
    let p = snapshot.progress;
    if p.manual {
        return None;
    }
    Some((
        CharacterId::new(p.character.as_deref()?, p.class.as_deref()?)?,
        p.level,
    ))
}

/// The class the log or the picker shows while no character is named.
fn log_class(state: &State) -> Option<String> {
    match state.game_log.status() {
        crate::game_log::LogStatus::Watching(s) => s.progress.class,
        _ => None,
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Saves what the session captured and makes it the active gear. `early`: the player
/// finishes before the last slot (the slots not reached stay as they were).
fn finish(app: &AppHandle, state: &Arc<State>, early: bool) {
    let gear = &state.gear;
    let store = {
        let mut inner = lock(&gear.inner);
        let Some(session) = inner.session.take() else {
            return;
        };
        let result = if early {
            session.partial_result()
        } else {
            session.result().unwrap_or_else(|| session.partial_result())
        };
        let level = log_character(state)
            .filter(|(id, _)| *id == result.character)
            .and_then(|(_, level)| level);
        inner.store.apply(&result, level, now());
        inner.store.clone()
    };
    gear.save(&store);
    gear.push_to_builds(state);
    let _ = app.emit(SESSION_EVENT, None::<SessionView>);
    let _ = app.emit(GEAR_EVENT, gear.info(state));
}

#[tauri::command]
pub fn get_gear(state: tauri::State<'_, Arc<State>>) -> GearInfo {
    state.gear.info(&state)
}

/// Starts the guided walk (or, with `slot`, a recapture of that one slot for the active
/// character). The character is the one the log names, else `name` and `class` the player
/// gave; without any of them the view asks first. Never sends anything to the game: the
/// presses that follow are the player's own.
#[tauri::command]
pub fn capture_start(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    name: Option<String>,
    class: Option<String>,
    slot: Option<String>,
) -> Result<SessionView, String> {
    let id = match (name.as_deref(), class.as_deref(), &slot) {
        (Some(n), Some(c), _) => {
            CharacterId::new(n, c).ok_or_else(|| "invalid character".to_string())?
        }
        (_, _, Some(_)) => {
            let inner = lock(&state.gear.inner);
            inner
                .store
                .active_gear()
                .map(CharacterGear::id)
                .ok_or_else(|| "no_character".to_string())?
        }
        _ => log_character(&state)
            .map(|(id, _)| id)
            .ok_or_else(|| "unknown_character".to_string())?,
    };
    let session = match &slot {
        Some(s) => {
            if !domain::capture::CAPTURE_SLOTS.contains(&s.as_str()) {
                return Err("invalid slot".into());
            }
            CaptureSession::single(id, s)
        }
        None => CaptureSession::full(id),
    };
    let view = session.view();
    lock(&state.gear.inner).session = Some(session);
    let _ = app.emit(SESSION_EVENT, Some(&view));
    Ok(view)
}

fn with_session<R>(
    app: &AppHandle,
    state: &Arc<State>,
    f: impl FnOnce(&mut CaptureSession) -> R,
) -> Result<R, String> {
    let (out, view, done_single) = {
        let mut inner = lock(&state.gear.inner);
        let session = inner
            .session
            .as_mut()
            .ok_or_else(|| "no capture is running".to_string())?;
        let out = f(session);
        let view = session.view();
        (out, view.clone(), view.single && view.done)
    };
    let _ = app.emit(SESSION_EVENT, Some(&view));
    if done_single {
        finish(app, state, false);
    }
    Ok(out)
}

#[tauri::command]
pub fn capture_skip(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    with_session(&app, &state, CaptureSession::skip)
}

#[tauri::command]
pub fn capture_back(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    with_session(&app, &state, CaptureSession::back)
}

#[tauri::command]
pub fn capture_redo(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    slot: String,
) -> Result<(), String> {
    with_session(&app, &state, |s| s.redo(&slot))?
        .then_some(())
        .ok_or_else(|| "that slot is not in the walk".to_string())
}

/// Keeps the item that did not fit the slot.
#[tauri::command]
pub fn capture_confirm(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    with_session(&app, &state, CaptureSession::confirm_mismatch)?;
    Ok(())
}

/// Drops the item that did not fit; the same slot waits for another press.
#[tauri::command]
pub fn capture_reject(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    with_session(&app, &state, CaptureSession::reject_mismatch)?;
    Ok(())
}

/// Ends the walk without saving anything.
#[tauri::command]
pub fn capture_cancel(app: AppHandle, state: tauri::State<'_, Arc<State>>) {
    lock(&state.gear.inner).session = None;
    let _ = app.emit(SESSION_EVENT, None::<SessionView>);
}

/// Saves the walk: the captured slots become the character's gear. `early` saves what was
/// captured so far.
#[tauri::command]
pub fn capture_finish(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    early: bool,
) -> Result<(), String> {
    {
        let inner = lock(&state.gear.inner);
        let session = inner
            .session
            .as_ref()
            .ok_or_else(|| "no capture is running".to_string())?;
        if !early && !session.is_done() {
            return Err("slots are left".into());
        }
    }
    finish(&app, &state, early);
    Ok(())
}

/// Chooses whose gear the build shows (`None`: no captured gear).
#[tauri::command]
pub fn set_active_character(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    name: Option<String>,
) -> Result<(), String> {
    let store = {
        let mut inner = lock(&state.gear.inner);
        if !inner.store.activate(name.as_deref()) {
            return Err("that character has no captured gear".into());
        }
        inner.store.clone()
    };
    state.gear.save(&store);
    state.gear.push_to_builds(&state);
    let _ = app.emit(GEAR_EVENT, state.gear.info(&state));
    Ok(())
}

/// Deletes a character's captured gear.
#[tauri::command]
pub fn forget_character(app: AppHandle, state: tauri::State<'_, Arc<State>>, name: String) {
    let store = {
        let mut inner = lock(&state.gear.inner);
        inner.store.forget(&name);
        inner.store.clone()
    };
    state.gear.save(&store);
    state.gear.push_to_builds(&state);
    let _ = app.emit(GEAR_EVENT, state.gear.info(&state));
}

/// Lets the log's progress pick the character (called by the log watcher's reports).
pub fn on_log_progress(app: &AppHandle, progress: &log_watcher::Progress) {
    if progress.manual {
        return;
    }
    if let (Some(name), Some(class)) = (&progress.character, &progress.class)
        && let Some(state) = app.try_state::<Arc<State>>()
    {
        state.gear.follow_log(app, name, class);
    }
}
