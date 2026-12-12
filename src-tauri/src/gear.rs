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
//! Only an equipped item is saved (change `gear-equipped-only`): a press counts only when
//! the cursor was on that equipment slot of a calibrated inventory
//! (`domain::inventory::press_place`); bag items are priced, never saved. Outside a
//! capture, a press on an equipment slot saves the item in the active character's slot.
//!
//! Saved per character (name and class from the game log, or typed by the player when the
//! log does not know them) in `gear.json` in the app config dir, local only. The active
//! character's items are put on the build (`builds::Overlay`), so the Build, Upgrades and
//! Craft views see them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use domain::capture::{
    CaptureSession, CharacterGear, CharacterId, GearStore, MAX_FILE_BYTES, Offer, SaveSkip,
    SessionView, commit_press, idle_expired, panel_alive, route_press,
};
use domain::inventory::PressPlace;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::State;
use crate::builds::{Overlay, write_atomic};

const FILE: &str = "gear.json";
/// Event with the session's [`SessionView`] (`null` when it ended).
const SESSION_EVENT: &str = "capture-state";
/// Event with a short code when a press changed nothing: no item read (`not_item`), the
/// game was not in front (`not_game`: click the game and press again), the
/// slot changed during the press so it was dropped (`retry`), or the walk is already
/// finished and only waits to be saved (`finished`); the view shows the matching text.
const NOTICE_EVENT: &str = "capture-notice";
/// Event with the [`GearInfo`] when the saved gear or the active character changed.
const GEAR_EVENT: &str = "gear-changed";

/// Gear state kept by the app.
pub struct Gear {
    file: PathBuf,
    inner: Mutex<Inner>,
    /// Sequence number of the last snapshot written; one write at a time, and an older
    /// snapshot never overwrites a newer one.
    written: Mutex<u64>,
}

#[derive(Default)]
struct Inner {
    store: GearStore,
    session: Option<CaptureSession>,
    /// Numbers the snapshots of `store` handed to [`Gear::save`].
    seq: u64,
    /// Seconds of the last press that gave an item, click or command of the running capture
    /// (a press that read nothing does not keep it alive).
    touched: u64,
    /// Seconds of the capture panel's last beat: while the panel is not on screen, F2 goes to
    /// the item view.
    beat: u64,
    /// Numbers the sessions, so an idle watcher serves only the one it was started for.
    session_id: u64,
    /// The character the game log named at the last report; the saved gear follows the log
    /// only when this changes, so a pick by hand survives the reports in between.
    last_log: Option<(String, String)>,
    /// The recent presses saved from an equipment slot (check id, character, slot), for
    /// their prices when they arrive; the newest last, at most [`PRESSED_KEPT`].
    pressed: Vec<(u64, String, String)>,
}

/// How many saved presses wait for their price (a walk over the whole equipment).
const PRESSED_KEPT: usize = 32;

/// What the item view says about a press on an equipment slot (change
/// `gear-equipped-only`): saved in `slot`, or not saved because no character is active.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GearNote {
    Saved { slot: String },
    NoCharacter,
}

/// What a press made of: the error of a press that read no item.
pub enum PressError {
    /// Another press that uses the clipboard or keyboard was still running.
    NoText,
    /// The copy gave nothing and the game was not the foreground window, so no Ctrl+C was
    /// sent: the overlay (or another window) has the focus.
    GameNotInFront,
    Parse(item_parser::ParseError),
}

impl Gear {
    /// Reads `gear.json`; a missing or invalid file is an empty store (logged without its
    /// content).
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let too_big = std::fs::metadata(&file).is_ok_and(|m| m.len() > MAX_FILE_BYTES);
        let read = if too_big {
            log::warn!("gear file is too big, ignoring it");
            Ok(String::new())
        } else {
            std::fs::read_to_string(&file)
        };
        let store = match read {
            Ok(text) if too_big || text.is_empty() => GearStore::default(),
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
                ..Inner::default()
            }),
            written: Mutex::new(0),
        }
    }

    /// The press of the hotkey, with `read` the whole capture of it (called exactly once,
    /// capture or not). `Capture` means the press fed the session and nothing else may
    /// happen with the item; `Hub` hands the result back to the item view.
    pub fn route(
        &self,
        app: &AppHandle,
        at: PressPlace,
        read: impl FnOnce() -> Result<item_parser::Item, PressError>,
    ) -> domain::capture::Routed<item_parser::Item, PressError> {
        // The read can take a while (the clipboard wait): not under the lock. The session
        // is worked on as a copy and kept only if it was not changed meanwhile.
        self.drop_if_panel_gone(app);
        let before = lock(&self.inner).session.clone();
        let mut working = before.clone();
        let not_game = std::cell::Cell::new(false);
        let routed = route_press(
            working.as_mut(),
            at,
            || {
                let r = read();
                not_game.set(matches!(r, Err(PressError::GameNotInFront)));
                r
            },
            |e| matches!(e, PressError::NoText),
        );
        if let domain::capture::Routed::Capture(offer) = &routed {
            if matches!(offer, Offer::Ignored) {
                return routed;
            }
            let mut inner = lock(&self.inner);
            if !commit_press(&mut inner.session, &before, working) {
                drop(inner);
                let _ = app.emit(NOTICE_EVENT, "retry");
                return routed;
            }
            if matches!(offer, Offer::Stored { .. } | Offer::Mismatch { .. }) {
                inner.touched = now();
            }
            let view = inner.session.as_ref().map(CaptureSession::view);
            let single_done = view.as_ref().is_some_and(|v| v.single && v.done);
            drop(inner);
            let _ = app.emit(SESSION_EVENT, view);
            match offer {
                Offer::NotAnItem => {
                    let _ = app.emit(
                        NOTICE_EVENT,
                        if not_game.get() {
                            "not_game"
                        } else {
                            "not_item"
                        },
                    );
                }
                Offer::Inactive => {
                    let _ = app.emit(NOTICE_EVENT, "finished");
                }
                // Not pressed on the slot's place in the equipment: nothing stored (change
                // `gear-equipped-only`).
                Offer::NotEquipped { uncalibrated, .. } => {
                    let _ = app.emit(
                        NOTICE_EVENT,
                        if *uncalibrated {
                            "uncalibrated"
                        } else {
                            "not_equipped"
                        },
                    );
                }
                _ => {}
            }
            if single_done {
                finish(app, &self.state(app), false);
            }
        }
        routed
    }

    /// A capture whose panel stopped beating is not visibly active: end it, so the press goes
    /// to the item view.
    fn drop_if_panel_gone(&self, app: &AppHandle) {
        let gone = {
            let mut inner = lock(&self.inner);
            let gone = inner.session.is_some() && !panel_alive(inner.beat, now());
            if gone {
                inner.session = None;
            }
            gone
        };
        if gone {
            set_hud(app, false);
            let _ = app.emit(SESSION_EVENT, None::<SessionView>);
        }
    }

    fn state(&self, app: &AppHandle) -> Arc<State> {
        app.state::<Arc<State>>().inner().clone()
    }

    /// "Use as my current item": `item` goes to `slot` of the active character's gear.
    pub fn use_item(
        &self,
        app: &AppHandle,
        state: &Arc<State>,
        slot: &str,
        item: item_parser::Item,
        price: Option<domain::Price>,
        who: Option<CharacterId>,
    ) -> Result<(), domain::capture::UseError> {
        {
            let mut inner = lock(&self.inner);
            // The active character, else the one the player named, else the log's: the gear
            // can be built item by item with no capture before.
            let id = inner
                .store
                .active_gear()
                .map(CharacterGear::id)
                .or(who)
                .or_else(|| log_character(state).map(|(id, _)| id))
                .ok_or(domain::capture::UseError::NoCharacter)?;
            inner.store.use_item_for(&id, slot, item, now())?;
            inner.store.set_price(&id.name, slot, price);
        }
        self.commit();
        self.push_to_builds(state);
        let _ = app.emit(GEAR_EVENT, self.info(state));
        Ok(())
    }

    /// A price-check press that went to the item view (change `gear-equipped-only`): an item
    /// pressed on an equipment slot replaces that slot's item in the active character's gear,
    /// with no click; anything else saves nothing. The press's price, when it comes, goes
    /// on the item with [`Gear::price_pressed`]. What the item view says about it.
    pub fn save_pressed(
        &self,
        app: &AppHandle,
        state: &Arc<State>,
        at: PressPlace,
        item: &item_parser::Item,
        check_id: u64,
    ) -> Option<GearNote> {
        let saved = {
            let mut inner = lock(&self.inner);
            let saved = inner.store.save_pressed(at, item, now());
            if let Ok((name, slot)) = &saved {
                // A newer press on the same slot takes its place.
                inner.pressed.retain(|(_, n, s)| !(n == name && s == slot));
                inner
                    .pressed
                    .push((check_id, name.clone(), (*slot).to_owned()));
                let extra = inner.pressed.len().saturating_sub(PRESSED_KEPT);
                inner.pressed.drain(..extra);
            }
            saved
        };
        match saved {
            Ok((_, slot)) => {
                log::info!("gear: the item pressed on {slot} saved to the active character");
                self.commit();
                self.push_to_builds(state);
                let _ = app.emit(GEAR_EVENT, self.info(state));
                Some(GearNote::Saved {
                    slot: slot.to_owned(),
                })
            }
            Err(SaveSkip::NoCharacter) => {
                log::info!("gear: equipped item not saved: no active character");
                Some(GearNote::NoCharacter)
            }
            Err(SaveSkip::Misfit) => {
                log::info!("gear: equipped item not saved: its class does not fit the slot");
                None
            }
            Err(SaveSkip::NotEquipped) => None,
        }
    }

    /// The price of press `check_id` arrived: it goes on the item that press saved, while the
    /// slot still holds it.
    pub fn price_pressed(&self, check_id: u64, item: &item_parser::Item, price: domain::Price) {
        let changed = {
            let mut inner = lock(&self.inner);
            match inner
                .pressed
                .iter()
                .find(|(id, ..)| *id == check_id)
                .cloned()
            {
                Some((_, name, slot)) => inner.store.set_price_of(&name, &slot, item, price),
                None => false,
            }
        };
        if changed {
            self.commit();
        }
    }

    /// A stored press shown again under a new check id (`inventory::inventory_open`): a
    /// "Check price" there still prices the item that press saved.
    pub fn repoint_pressed(&self, old: u64, new: u64) {
        let mut inner = lock(&self.inner);
        if let Some(p) = inner.pressed.iter_mut().find(|(id, ..)| *id == old) {
            p.0 = new;
        }
    }

    /// The active character's equipped slots, each with the F2 price the item put in it
    /// had (Wealth's gear value); empty without captured gear.
    pub(crate) fn equipped(&self) -> Vec<pricing::EquippedSlot> {
        lock(&self.inner)
            .store
            .active_gear()
            .map(|g| {
                g.slots
                    .iter()
                    .map(|(slot, c)| pricing::EquippedSlot {
                        slot: slot.clone(),
                        price: c.price.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Puts the trusted prices of a price run of `character`'s captured gear on the items
    /// it priced (`GearStore::set_run_prices`: per slot and item, so an item changed later
    /// drops only its own price), and saves when any changed. `only_missing`: only items
    /// without a price (copying a run saved before prices were kept on the items).
    pub(crate) fn record_run_prices(
        &self,
        character: &str,
        cost: &pricing::BuildCost,
        only_missing: bool,
    ) {
        let prices = pricing::run_prices(cost);
        if prices.is_empty() {
            return;
        }
        let changed = lock(&self.inner)
            .store
            .set_run_prices(character, &prices, only_missing);
        if changed > 0 {
            self.commit();
        }
    }

    /// The active character's name (`passives.rs` keys the live tree by it).
    pub(crate) fn active_name(&self) -> Option<String> {
        lock(&self.inner).store.active.clone()
    }

    /// Puts the active character's gear on the build; call after a change of the store
    /// and once at start.
    pub fn push_to_builds(&self, state: &State) {
        let overlay = overlay_of(lock(&self.inner).store.active_gear());
        // The build follows the character (change `build-per-character`): its own, or none.
        if state.builds.set_character(self.active_name()) {
            crate::builds::after_switch(state, None);
        }
        state.builds.set_overlay(overlay);
        state.crafting.on_build_changed();
        state.upgrades.forget_needs();
    }

    /// Takes a numbered snapshot of the store (under the lock) and writes it.
    fn commit(&self) {
        let (seq, store) = {
            let mut inner = lock(&self.inner);
            inner.seq += 1;
            (inner.seq, inner.store.clone())
        };
        self.save(seq, &store);
    }

    /// Writes snapshot `seq`, one write at a time; a snapshot older than the last one
    /// written is dropped.
    fn save(&self, seq: u64, store: &GearStore) {
        let mut written = lock(&self.written);
        if seq <= *written {
            return;
        }
        let text = match serde_json::to_string(store) {
            Ok(text) => text,
            Err(e) => {
                log::warn!("could not encode the gear: {e}");
                return;
            }
        };
        match write_atomic(&self.file, &text) {
            Ok(()) => *written = seq,
            Err(e) => log::warn!("could not save the gear: {e}"),
        }
    }

    /// The game log's progress (with the player's own character worked out by
    /// `log_watcher::Identity`, change `character-from-log`): the named character's record
    /// is created when missing and kept current (class, level, last zone), and when the
    /// character is not the one named at the last report, its record becomes the active
    /// one. Between changes the active character is left alone, so a pick by hand stays.
    pub fn follow_log(&self, app: &AppHandle, progress: &log_watcher::Progress) {
        let state = self.state(app);
        let named = match (&progress.character, &progress.class) {
            (Some(name), Some(class)) if !progress.manual => CharacterId::new(name, class),
            _ => None,
        };
        let changed = {
            let mut inner = lock(&self.inner);
            let mut changed = named.as_ref().is_some_and(|id| {
                inner.store.remember(
                    id,
                    progress.level,
                    progress.area.as_deref(),
                    progress.area_level,
                    now(),
                )
            });
            let now_named = named.map(|id| (id.name, id.class));
            if inner.last_log != now_named {
                inner.last_log.clone_from(&now_named);
                if let Some((name, class)) = now_named {
                    let found = inner.store.for_log(&name, &class).map(|c| c.name.clone());
                    if found.as_deref() != inner.store.active.as_deref() {
                        inner.store.activate(found.as_deref());
                        changed = true;
                    }
                }
            }
            changed
        };
        if changed {
            self.commit();
            self.push_to_builds(&state);
            let _ = app.emit(GEAR_EVENT, self.info(&state));
        }
    }

    /// The player's known characters, for the log's character detection.
    pub fn roster(&self) -> Vec<log_watcher::KnownCharacter> {
        lock(&self.inner)
            .store
            .characters
            .iter()
            .map(|c| log_watcher::KnownCharacter {
                name: c.name.clone(),
                class: c.class.clone(),
                level: c.level,
                last_area: c.last_area.clone(),
                last_area_level: c.last_area_level,
            })
            .collect()
    }

    /// The saved record of `name`: its class and level.
    pub fn record(&self, name: &str) -> Option<(String, Option<u32>)> {
        lock(&self.inner)
            .store
            .character(name)
            .map(|c| (c.class.clone(), c.level))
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
    {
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
    }
    gear.commit();
    gear.push_to_builds(state);
    set_hud(app, false);
    let _ = app.emit(SESSION_EVENT, None::<SessionView>);
    let _ = app.emit(GEAR_EVENT, gear.info(state));
}

/// One slot of the Build view's "current vs build" comparison.
#[derive(Serialize)]
pub struct SlotCompare {
    slot: String,
    /// The captured item (the character's), when there is one.
    current: Option<String>,
    current_rarity: Option<item_parser::Rarity>,
    /// The build's item for the slot (the Path of Building one), when there is one.
    build: Option<String>,
    build_rarity: Option<String>,
    /// The captured item against what the build wants of the slot (stats and weights only).
    comparison: Option<domain::SlotComparison>,
}

/// The captured items next to the build's, slot by slot, with the stat differences. Memory
/// only: no request, no clipboard.
#[tauri::command]
pub async fn compare_gear(state: tauri::State<'_, Arc<State>>) -> Result<Vec<SlotCompare>, String> {
    let state = state.inner().clone();
    let Some((profile, _)) = state.builds.profile_and_cost().await? else {
        return Ok(Vec::new());
    };
    let (items, _) = state.builds.gear_items().unwrap_or_default();
    let mut slots: Vec<String> = profile
        .slots
        .iter()
        .flat_map(|t| t.slots.iter().cloned())
        .chain(items.iter().map(|(s, _)| s.clone()))
        .collect();
    slots.sort_by_key(|s| domain::slot::slot_rank(s));
    slots.dedup();
    Ok(slots
        .into_iter()
        .map(|slot| {
            let target = profile.slot(&slot);
            let item = items.iter().find(|(s, _)| *s == slot).map(|(_, i)| i);
            SlotCompare {
                current: item.map(|i| i.name.clone().unwrap_or_else(|| i.base_type.clone())),
                current_rarity: item.map(|i| i.rarity),
                build: target.map(|t| t.name.clone()),
                build_rarity: target.and_then(|t| t.rarity.clone()),
                comparison: item.and_then(|i| upgrades::compare_slot(&profile, &slot, i)),
                slot,
            }
        })
        .collect())
}

/// The captured gear as equipped items, for the Build view's "current" side.
#[tauri::command]
pub fn get_current_equipment(state: tauri::State<'_, Arc<State>>) -> Vec<build::EquippedItem> {
    state.builds.gear_equipment()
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
    let id = {
        let mut inner = lock(&state.gear.inner);
        inner.session = Some(session);
        inner.touched = now();
        inner.beat = now();
        inner.session_id += 1;
        inner.session_id
    };
    set_hud(&app, true);
    let _ = app.emit(SESSION_EVENT, Some(&view));
    watch_idle(app, id);
    Ok(view)
}

/// The capture panel is on screen: F2 keeps going to the capture. Without these beats the
/// capture ends at the next press.
#[tauri::command]
pub fn capture_heartbeat(state: tauri::State<'_, Arc<State>>) {
    lock(&state.gear.inner).beat = now();
}

/// How often the idle watcher looks at the running capture.
const IDLE_CHECK: std::time::Duration = std::time::Duration::from_secs(15);

/// Cancels capture `id` after [`domain::capture::IDLE_SECS`] without a press or click, so
/// a forgotten walk never keeps taking the hotkey. Ends with its session.
fn watch_idle(app: AppHandle, id: u64) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio_sleep(IDLE_CHECK).await;
            let Some(state) = app.try_state::<Arc<State>>() else {
                return;
            };
            let expired = {
                let inner = lock(&state.gear.inner);
                if inner.session.is_none() || inner.session_id != id {
                    return;
                }
                idle_expired(inner.touched, now())
            };
            if expired {
                cancel(&app);
                return;
            }
        }
    });
}

async fn tokio_sleep(d: std::time::Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// While a capture runs the overlay must not take the keyboard focus: the single Ctrl+C of
/// each press goes to the game only while the game is the foreground window, and a click on
/// the overlay's buttons (Skip, Back) would otherwise make the overlay the foreground. A
/// non-focusable window takes clicks without being activated. Nothing is sent to the game.
fn set_hud<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.set_focusable(!on);
    }
}

/// Ends the running capture without saving (the overlay was hidden, the player left the
/// Build view, the capture sat idle).
pub fn cancel<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let had = lock(&state.gear.inner).session.take().is_some();
    if had {
        set_hud(app, false);
        let _ = app.emit(SESSION_EVENT, None::<SessionView>);
    }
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
        inner.touched = now();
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

/// Says the current slot holds nothing.
#[tauri::command]
pub fn capture_empty(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    with_session(&app, &state, CaptureSession::mark_empty)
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
pub fn capture_cancel(app: AppHandle) {
    cancel(&app);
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
    {
        let mut inner = lock(&state.gear.inner);
        if !inner.store.activate(name.as_deref()) {
            return Err("that character has no captured gear".into());
        }
    }
    state.gear.commit();
    state.gear.push_to_builds(&state);
    let _ = app.emit(GEAR_EVENT, state.gear.info(&state));
    Ok(())
}

/// Deletes a character's captured gear.
#[tauri::command]
pub fn forget_character(app: AppHandle, state: tauri::State<'_, Arc<State>>, name: String) {
    lock(&state.gear.inner).store.forget(&name);
    state.builds.forget_character(&name);
    state.gear.commit();
    state.gear.push_to_builds(&state);
    let _ = app.emit(GEAR_EVENT, state.gear.info(&state));
}

/// Takes one slot of the active character back to what the imported build has.
#[tauri::command]
pub fn gear_restore(app: AppHandle, state: tauri::State<'_, Arc<State>>, slot: String) {
    {
        let mut inner = lock(&state.gear.inner);
        if let Some(name) = inner.store.active.clone() {
            inner.store.restore(&name, &slot);
        }
    }
    state.gear.commit();
    state.gear.push_to_builds(&state);
    let _ = app.emit(GEAR_EVENT, state.gear.info(&state));
}

/// Lets the log's progress pick the character (called by the log watcher's reports); it
/// only acts when the character the log names changes.
pub fn on_log_progress(app: &AppHandle, progress: &log_watcher::Progress) {
    if let Some(state) = app.try_state::<Arc<State>>() {
        state.gear.follow_log(app, progress);
    }
}
