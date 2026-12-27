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
//! Saved per character profile (change `character-profiles`): `profiles.json` in the app
//! config dir, local only, holds every profile of the player (name and league, class, level,
//! last zone, captured gear and its own build) and the active one. This file is the ONE
//! place that decides the active profile: the player's pick (picker, hotkey, Build view),
//! the game log's confirmation (`log_watcher::Identity`) and a login seen in the log (the
//! neutral state, no profile). Everything else reads the active profile from here: its items
//! go on the build (`builds::Overlay`) and its code is the build (`Builds::set_profile`), so
//! the Build, Upgrades, Craft, Wealth and guide views never see another character's data.
//! The files of before profiles (`gear.json`, `builds.json`, `build.json`) are migrated
//! once and kept on disk as `*.migrated`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use domain::capture::{
    CaptureSession, CharacterId, LogSeen, MAX_FILE_BYTES, Offer, Profile, ProfileStore, SaveSkip,
    SessionView, Waiting, WaitingPress, commit_press, idle_expired, panel_alive, route_press,
};
use domain::inventory::PressPlace;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::State;
use crate::builds::{Overlay, write_atomic};

const FILE: &str = "profiles.json";
/// The files of before profiles, migrated once (`ProfileStore::migrate`).
const OLD_GEAR: &str = "gear.json";
const OLD_BUILDS: &str = "builds.json";
const OLD_BUILD: &str = "build.json";
/// Event with the session's [`SessionView`] (`null` when it ended).
const SESSION_EVENT: &str = "capture-state";
/// Event with a short code when a press changed nothing: no item read (`not_item`), the
/// game was not in front (`not_game`: click the game and press again), the
/// slot changed during the press so it was dropped (`retry`), or the walk is already
/// finished and only waits to be saved (`finished`); the view shows the matching text.
const NOTICE_EVENT: &str = "capture-notice";
/// Event with the [`GearInfo`] when the saved gear or the active character changed.
const GEAR_EVENT: &str = "gear-changed";

/// One saved equipped item with what was kept of its F2 press.
pub(crate) struct SavedEquipped {
    pub slot: String,
    pub item: item_parser::Item,
    pub price: Option<domain::Price>,
    pub result: Option<domain::capture::SavedResult>,
}

/// The part of an F2 result kept with the gear (R-INV-013): the quote without its search
/// filters and listings, or why there was no price. Anything else is not kept.
pub(crate) fn saved_result(event: &crate::CheckEvent) -> Option<domain::capture::SavedResult> {
    use domain::capture::{SavedQuote, SavedResult};
    let (quote, no_price) = match event {
        crate::CheckEvent::Priced { quote, .. } => (
            Some(SavedQuote {
                source: quote.source.clone(),
                source_url: quote.source_url.clone(),
                league: quote.league.clone(),
                value: quote.value,
                unit: quote.unit.clone(),
                low: quote.low,
                high: quote.high,
                volume: quote.volume,
                skipped_mods: quote.skipped_mods.clone(),
                icon: quote.icon.clone(),
                fetched_at: quote.fetched_at,
                ninja_unreachable: quote.ninja_unreachable,
                ninja_pair: quote.ninja_pair.clone(),
            }),
            None,
        ),
        crate::CheckEvent::NoPrice { reason, .. } => (None, Some(reason.clone())),
        _ => return None,
    };
    Some(
        SavedResult {
            at: now(),
            quote,
            no_price,
        }
        .trimmed(),
    )
}

/// The F2 result of a saved item shown again (a click on its restored icon): no search
/// filters, so the view offers none; the stored view runs no search anyway.
pub(crate) fn restored_event(
    item: &item_parser::Item,
    saved: &domain::capture::SavedResult,
) -> crate::CheckEvent {
    match &saved.quote {
        Some(q) => crate::CheckEvent::Priced {
            item: item.clone(),
            quote: Box::new(pricing::Quote {
                source: q.source.clone(),
                source_url: q.source_url.clone(),
                league: q.league.clone(),
                value: q.value,
                unit: q.unit.clone(),
                low: q.low,
                high: q.high,
                volume: q.volume,
                skipped_mods: q.skipped_mods.clone(),
                filters: None,
                icon: q.icon.clone(),
                fetched_at: q.fetched_at.or(Some(saved.at)),
                ninja_unreachable: q.ninja_unreachable,
                ninja_pair: q.ninja_pair.clone(),
                samples: Vec::new(),
            }),
            base_price: None,
        },
        None => crate::CheckEvent::NoPrice {
            item: item.clone(),
            reason: saved.no_price.clone().unwrap_or_default(),
            code: None,
            search: None,
            base_price: None,
        },
    }
}

/// Gear state kept by the app.
pub struct Gear {
    file: PathBuf,
    inner: Mutex<Inner>,
    /// Sequence number of the last snapshot written; one write at a time, and an older
    /// snapshot never overwrites a newer one.
    written: Mutex<u64>,
    /// The app, set once at start (`set_app`): a league change found in the background
    /// tells the overlay (`gear-changed`), so no view keeps a profile that is gone.
    app: std::sync::OnceLock<AppHandle>,
}

#[derive(Default)]
struct Inner {
    store: ProfileStore,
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
    /// The recent presses saved from an equipment slot (check id, character, slot), for
    /// their prices when they arrive; the newest last, at most [`PRESSED_KEPT`].
    pressed: Vec<(u64, String, String)>,
    /// Presses on an equipment slot that found no character to save to (several profiles,
    /// none ever active): saved as soon as a profile becomes active (change
    /// `f2-equipped-always-saves`, [`Gear::save_waiting`]).
    waiting: Waiting,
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
    /// Reads `profiles.json`; without it, migrates the files of before profiles once. A
    /// missing or invalid file is an empty store (logged without its content).
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let store = match read_json::<ProfileStore>(&file, "profiles") {
            Some(store) => store.sanitized(),
            None if file.exists() => ProfileStore::default(),
            None => migrate(config_dir, &file),
        };
        Self {
            file,
            inner: Mutex::new(Inner {
                store,
                ..Inner::default()
            }),
            written: Mutex::new(0),
            app: std::sync::OnceLock::new(),
        }
    }

    /// Gives the store the app handle, for the events of [`Gear::resync`].
    pub(crate) fn set_app(&self, app: AppHandle) {
        let _ = self.app.set(app);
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
                // An unknown place is a press with the game not in front (the default layout
                // places every other one, change `f2-equipped-always-saves`).
                Offer::NotEquipped { uncalibrated, .. } => {
                    let _ = app.emit(
                        NOTICE_EVENT,
                        if *uncalibrated {
                            "not_game"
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
                .map(Profile::id)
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
                // A newer press saved that slot: an older one waiting for it never lands.
                inner.waiting.saved(at);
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
                log::info!("gear: the item pressed on {slot} saved to the character's gear");
                self.commit();
                self.push_to_builds(state);
                let _ = app.emit(GEAR_EVENT, self.info(state));
                Some(GearNote::Saved {
                    slot: slot.to_owned(),
                })
            }
            Err(SaveSkip::NoCharacter) => {
                log::info!(
                    "gear: equipped item waits for the character: several profiles, none \
                     active before"
                );
                lock(&self.inner).waiting.push(WaitingPress {
                    check_id,
                    at,
                    item: item.clone(),
                    price: None,
                    pressed_at: now(),
                });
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
                // Still waiting for the character: the price goes with it.
                None => {
                    inner.waiting.set_price(check_id, price);
                    false
                }
            }
        };
        if changed {
            self.commit();
        }
    }

    /// The F2 result of press `check_id` arrived: the trimmed result goes on the item that
    /// press saved, while the slot still holds it, and saves (R-INV-013).
    pub fn result_pressed(
        &self,
        check_id: u64,
        item: &item_parser::Item,
        result: domain::capture::SavedResult,
    ) {
        let changed = {
            let mut inner = lock(&self.inner);
            match inner
                .pressed
                .iter()
                .find(|(id, ..)| *id == check_id)
                .cloned()
            {
                Some((_, name, slot)) => inner.store.set_result_of(&name, &slot, item, result),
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
        inner.waiting.repoint(old, new);
    }

    /// A profile is active now (the player's pick, the log's proof, a finished capture):
    /// the equipped items pressed while nobody could be chosen go into its gear, with their
    /// prices, unless too old (`domain::capture::Waiting`).
    fn save_waiting(&self, app: &AppHandle, state: &Arc<State>) {
        let waiting = {
            let mut inner = lock(&self.inner);
            if inner.waiting.is_empty() || inner.store.active.is_none() {
                return;
            }
            inner.waiting.take_fresh(now())
        };
        for press in waiting {
            self.save_pressed(app, state, press.at, &press.item, press.check_id);
            if let Some(price) = press.price {
                self.price_pressed(press.check_id, &press.item, price);
            }
        }
    }

    /// Every profile of the current league with its equipped slots (Wealth's "Liga" view
    /// sums them), and the active profile's name (`None` in the neutral state: the
    /// "Personagem" view then shows nothing). One lock, so both agree.
    pub(crate) fn league_equipped(&self) -> (Vec<pricing::CharacterSlots>, Option<String>) {
        let inner = lock(&self.inner);
        let store = &inner.store;
        let characters = store
            .roster()
            .map(|p| pricing::CharacterSlots {
                name: p.name.clone(),
                slots: p
                    .slots
                    .iter()
                    .map(|(slot, c)| pricing::EquippedSlot {
                        slot: slot.clone(),
                        price: c.price.clone(),
                    })
                    .collect(),
            })
            .collect();
        let active = store.active_gear().map(|p| p.name.clone());
        (characters, active)
    }

    /// Puts the trusted prices of a price run of `character`'s captured gear on the items
    /// it priced (`ProfileStore::set_run_prices`: per slot and item, so an item changed later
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

    /// The active character's saved equipped items with the price and the F2 result each
    /// one has (the inventory icons come back from them after a restart, R-INV-013).
    pub(crate) fn equipped_items(&self) -> Vec<SavedEquipped> {
        lock(&self.inner)
            .store
            .active_gear()
            .map(|p| {
                p.slots
                    .iter()
                    .map(|(slot, c)| SavedEquipped {
                        slot: slot.clone(),
                        item: c.item.clone(),
                        price: c.price.clone(),
                        result: c.result.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The active character's name (`passives.rs` keys the live tree by it).
    pub(crate) fn active_name(&self) -> Option<String> {
        lock(&self.inner).store.active.clone()
    }

    /// The active character's name and league (`get_build` tells the overlay whose build).
    pub(crate) fn active_key(&self) -> Option<domain::capture::ProfileKey> {
        lock(&self.inner).store.active_key()
    }

    /// Puts the active character's gear on the build; call after a change of the store
    /// and once at start.
    pub fn push_to_builds(&self, state: &State) {
        if self.sync_league(state) {
            self.commit();
        }
        let (overlay, name, code) = {
            let inner = lock(&self.inner);
            let active = inner.store.active_gear();
            (
                overlay_of(active),
                active.map(|c| c.name.clone()),
                active
                    .and_then(|c| c.build.as_ref())
                    .map(|b| b.code.clone()),
            )
        };
        // The build is the active profile's own (change `character-profiles`), or none.
        if state.builds.set_profile(name, code) {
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
    fn save(&self, seq: u64, store: &ProfileStore) {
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

    /// The app's league may have changed (Settings, the detected league): the store follows
    /// it, and with a league that lacks the active profile, nobody's build or gear stays.
    pub(crate) fn resync(&self, state: &State) {
        if self.sync_league(state) {
            self.commit();
            self.push_to_builds(state);
            // Every view follows (Wealth's "Character", the Build view): none keeps a
            // profile of the old league.
            if let Some(app) = self.app.get() {
                let _ = app.emit(GEAR_EVENT, self.info(state));
            }
        }
    }

    /// The store follows the app's league (`Pricer::current_league`, when decidable): `true`
    /// when anything changed (the caller saves). A league without the active profile leaves
    /// none active.
    fn sync_league(&self, state: &State) -> bool {
        // Not decidable yet (offline start, no league list): the scope stays as saved, so
        // the player's pick survives until the league is known again.
        let Some(league) = state.pricer.current_league() else {
            return false;
        };
        let league = Some(league);
        let mut inner = lock(&self.inner);
        if inner.store.league == league {
            return false;
        }
        inner.store.set_league(league.as_deref());
        true
    }

    /// The game log's progress (with the player's own character worked out by
    /// `log_watcher::Identity`, changes `character-from-log` and `character-profiles`):
    /// a character the log proves (a known name's level-up or death, the player's "yes" or
    /// pick) is remembered (an EMPTY profile when new) and made active; a login or client
    /// start not followed by a proof leaves NO profile active (the neutral state), so the
    /// previous character's data is never shown as the current one. With neither (no login
    /// in what was read), the player's own pick stays.
    pub fn follow_log(&self, app: &AppHandle, _reported: &log_watcher::Progress) {
        let state = self.state(app);
        let mut changed = self.sync_league(&state);
        {
            // The log's status read again under the gear lock (order gear → log): a report
            // built before a pick never undoes it.
            let mut inner = lock(&self.inner);
            let crate::game_log::LogStatus::Watching(snapshot) = state.game_log.status() else {
                return;
            };
            let progress = snapshot.progress;
            let proven = match (&progress.character, &progress.class, progress.source) {
                (Some(name), Some(class), Some(_)) if !progress.manual => {
                    CharacterId::new(name, class)
                }
                _ => None,
            };
            let login_at = progress.login_at.as_deref();
            let seen = match &proven {
                Some(id) => LogSeen::Proven {
                    id,
                    level: progress.level,
                    area: progress.area.as_deref(),
                    area_level: progress.area_level,
                    login_at,
                },
                None if progress.unsure => LogSeen::Unsure { login_at },
                None => LogSeen::Nothing,
            };
            changed |= inner.store.follow_log(seen, now());
        }
        if changed {
            self.commit();
            self.push_to_builds(&state);
            let _ = app.emit(GEAR_EVENT, self.info(&state));
        }
        // The log proved who plays: what waited for a character goes to them.
        self.save_waiting(app, &state);
    }

    /// Who a pick names: a profile of the league (a league-less one of that name is
    /// adopted first) with its saved class, else a new character with `class`. Call it
    /// before telling the log's detection, then [`Gear::pick`].
    pub fn resolve(
        &self,
        app: &AppHandle,
        name: &str,
        class: Option<&str>,
    ) -> Result<CharacterId, String> {
        let state = self.state(app);
        if self.sync_league(&state) {
            self.commit();
        }
        let mut inner = lock(&self.inner);
        let name = name.trim();
        if inner.store.adopt(name) {
            drop(inner);
            self.commit();
            inner = lock(&self.inner);
        }
        let saved = inner.store.character(name).map(|c| c.class.clone());
        let class = log_watcher::pick_class(saved.as_deref(), class)?;
        CharacterId::new(name, &class).ok_or_else(|| "invalid character".to_string())
    }

    /// The player picked character `id` ([`Gear::resolve`]; picker, hotkey, Build view;
    /// change `character-profiles`): its profile (created EMPTY when new) becomes the
    /// active one.
    pub fn pick(
        &self,
        app: &AppHandle,
        id: &CharacterId,
        level: Option<u32>,
    ) -> Result<(), String> {
        let state = self.state(app);
        let login_at = match state.game_log.status() {
            crate::game_log::LogStatus::Watching(s) => s.progress.login_at,
            _ => None,
        };
        {
            let mut inner = lock(&self.inner);
            inner.store.remember(id, level, None, None, now());
            if !inner.store.activate(Some(&id.name)) {
                return Err("too many characters saved: forget one first".into());
            }
            // Chosen after this login: reading the same login again (a restart) keeps it.
            inner.store.active_login = login_at;
        }
        self.commit();
        self.push_to_builds(&state);
        let _ = app.emit(GEAR_EVENT, self.info(&state));
        // The equipped items pressed while nobody could be chosen go to this character now.
        self.save_waiting(app, &state);
        Ok(())
    }

    /// The active profile's build changes (import, copy, removal): `false` without an active
    /// profile (nothing is saved for nobody). Saves and puts it on the build.
    pub(crate) fn set_build(
        &self,
        state: &State,
        name: &str,
        build: Option<domain::capture::ProfileBuild>,
    ) -> bool {
        if !lock(&self.inner).store.set_build_of(name, build) {
            return false;
        }
        self.commit();
        self.push_to_builds(state);
        true
    }

    /// "Copy a build from another character": the source's build becomes the active
    /// profile's own copy. `false` without an active profile or that source.
    pub(crate) fn copy_build(&self, state: &State, name: &str, id: &str) -> bool {
        if !lock(&self.inner).store.copy_build_to(name, id, now()) {
            return false;
        }
        self.commit();
        self.push_to_builds(state);
        true
    }

    /// What "Copy a build from another character" lists, and the codes of those without a
    /// label yet (to decode once).
    pub(crate) fn copy_sources(&self) -> Vec<domain::capture::BuildSource> {
        lock(&self.inner).store.copy_sources()
    }

    /// Builds of profiles (and archived ones) without a label: their source id and code.
    pub(crate) fn unlabelled(&self) -> Vec<(String, String)> {
        let inner = lock(&self.inner);
        inner
            .store
            .copy_sources()
            .into_iter()
            .chain(
                inner
                    .store
                    .active_gear()
                    .filter(|c| c.build.is_some())
                    .map(|c| domain::capture::BuildSource {
                        id: format!("p:{}:{}", c.league.as_deref().unwrap_or(""), c.name),
                        owner: Some(c.name.clone()),
                        league: c.league.clone(),
                        label: c.build.as_ref().and_then(|b| b.label.clone()),
                        saved_at: 0,
                        archived: false,
                    }),
            )
            .filter(|s| s.label.is_none())
            .filter_map(|s| {
                let code = inner.store.source_build(&s.id)?.code;
                Some((s.id, code))
            })
            .collect()
    }

    /// Sets the labels decoded for [`Gear::unlabelled`].
    pub(crate) fn set_labels(&self, labels: Vec<(String, String)>) {
        if labels.is_empty() {
            return;
        }
        {
            let mut inner = lock(&self.inner);
            for (id, label) in labels {
                inner.store.set_source_label(&id, label);
            }
        }
        self.commit();
    }

    /// The player's known characters, for the log's character detection.
    pub fn roster(&self) -> Vec<log_watcher::KnownCharacter> {
        lock(&self.inner)
            .store
            .known()
            .map(|c| log_watcher::KnownCharacter {
                name: c.name.clone(),
                class: c.class.clone(),
                level: c.level,
                last_area: c.last_area.clone(),
                last_area_level: c.last_area_level,
            })
            .collect()
    }

    /// The league's characters (name, class, level, last played) for the in-game "which
    /// character?" question (change `auto-reconfirm-character`): the player's own only.
    pub fn recent_roster(&self) -> Vec<(String, String, Option<u32>, u64)> {
        lock(&self.inner)
            .store
            .roster()
            .map(|c| (c.name.clone(), c.class.clone(), c.level, c.updated_at))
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
            league: inner.store.league.clone(),
            characters: inner.store.roster().map(CharacterInfo::from).collect(),
            unplaced: inner.store.unplaced().map(CharacterInfo::from).collect(),
            unsure: log_unsure(state),
            session: inner.session.as_ref().map(CaptureSession::view),
            log_character: log.as_ref().map(|(id, _)| id.clone()),
            log_class: log_class(state),
            has_code: state.builds.has_code(),
            now: now(),
        }
    }
}

/// Reads a JSON file of ours; `None` when missing, too big or invalid (logged with the
/// position only: the content may hold build codes).
fn read_json<T: serde::de::DeserializeOwned>(file: &Path, what: &str) -> Option<T> {
    if std::fs::metadata(file).is_ok_and(|m| m.len() > MAX_FILE_BYTES) {
        log::warn!("{what} file is too big, ignoring it");
        return None;
    }
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::warn!("{what} file unreadable, ignoring it: {e}");
            return None;
        }
    };
    match serde_json::from_str::<T>(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            log::warn!(
                "{what} file is invalid (line {}, column {}), ignoring it",
                e.line(),
                e.column()
            );
            None
        }
    }
}

/// The one-time move to `profiles.json` (change `character-profiles`): the old gear records
/// become league-less profiles with their linked builds; builds without an owner go to the
/// archive. The old files are renamed to `*.migrated` (kept) once the new file is written.
fn migrate(config_dir: &Path, file: &Path) -> ProfileStore {
    #[derive(serde::Deserialize)]
    struct OldBuild {
        code: String,
    }
    let old = [OLD_GEAR, OLD_BUILDS, OLD_BUILD].map(|n| config_dir.join(n));
    if !old.iter().any(|f| f.exists()) {
        return ProfileStore::default();
    }
    let gear = read_json::<ProfileStore>(&old[0], "old gear");
    let lib = read_json::<domain::build_link::BuildLibrary>(&old[1], "old builds")
        .map(domain::build_link::BuildLibrary::sanitized);
    let legacy = read_json::<OldBuild>(&old[2], "old build").map(|b| b.code);
    let store = ProfileStore::migrate(gear, lib.as_ref(), legacy, now());
    let text = match serde_json::to_string(&store) {
        Ok(text) => text,
        Err(e) => {
            log::warn!("could not encode the migrated profiles: {e}");
            return store;
        }
    };
    match write_atomic(file, &text) {
        Ok(()) => {
            for f in old.iter().filter(|f| f.exists()) {
                let mut kept = f.clone().into_os_string();
                kept.push(".migrated");
                if let Err(e) = std::fs::rename(f, &kept) {
                    log::warn!("could not keep the old file aside: {e}");
                }
            }
            log::info!(
                "migrated to profiles: {} profiles, {} archived builds",
                store.characters.len(),
                store.archive.len()
            );
        }
        Err(e) => log::warn!("could not save the migrated profiles, keeping the old files: {e}"),
    }
    store
}

/// The overlay for the active character's gear; `None` without one.
fn overlay_of(gear: Option<&Profile>) -> Option<Overlay> {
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
    /// The active profile in `league` (`None`: the neutral "which character?" state).
    active: Option<String>,
    /// The app's league: the profiles listed are this league's.
    league: Option<String>,
    characters: Vec<CharacterInfo>,
    /// Profiles migrated from before profiles, league unknown: picking one adopts it.
    unplaced: Vec<CharacterInfo>,
    /// The game log showed a login and nobody was proven or picked since.
    unsure: bool,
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
    league: Option<String>,
    has_build: bool,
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

impl From<&Profile> for CharacterInfo {
    fn from(g: &Profile) -> Self {
        Self {
            name: g.name.clone(),
            class: g.class.clone(),
            level: g.level,
            league: g.league.clone(),
            has_build: g.build.is_some(),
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

/// The log showed a login and nobody was proven or picked since.
fn log_unsure(state: &State) -> bool {
    match state.game_log.status() {
        crate::game_log::LogStatus::Watching(s) => s.progress.unsure,
        _ => false,
    }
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
        // The capture's character is the player's choice: the detection takes it too (order
        // gear → log), so the next log report does not undo it.
        let c = &result.character;
        state.game_log.picked(app, &c.name, &c.class, level);
        let login_at = match state.game_log.status() {
            crate::game_log::LogStatus::Watching(s) => s.progress.login_at,
            _ => None,
        };
        inner.store.apply(&result, level, now());
        inner.store.active_login = login_at;
    }
    gear.commit();
    gear.push_to_builds(state);
    set_hud(app, false);
    let _ = app.emit(SESSION_EVENT, None::<SessionView>);
    let _ = app.emit(GEAR_EVENT, gear.info(state));
    // The capture's character is active now: what waited for a character goes to them.
    gear.save_waiting(app, state);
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
    if state.gear.sync_league(&state) {
        state.gear.commit();
        state.gear.push_to_builds(&state);
    }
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
                .map(Profile::id)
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

/// The player chooses the active profile (`None`: nobody, the neutral state). The choice is
/// the source of truth (change `character-profiles`): the game log's detection takes it as
/// the current character until the next login it sees.
#[tauri::command]
pub fn set_active_character(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    name: Option<String>,
) -> Result<(), String> {
    let Some(name) = name else {
        lock(&state.gear.inner).store.activate(None);
        state.game_log.clear_character(&app);
        state.gear.commit();
        state.gear.push_to_builds(&state);
        let _ = app.emit(GEAR_EVENT, state.gear.info(&state));
        crate::active_guide::on_character_picked(&app);
        return Ok(());
    };
    let id = state.gear.resolve(&app, &name, None)?;
    if state.gear.record(&id.name).is_none() {
        return Err("that character has no profile".into());
    }
    let level = state.gear.record(&id.name).and_then(|(_, l)| l);
    // The detection first, so a log report in between never undoes the pick.
    state.game_log.picked(&app, &id.name, &id.class, level);
    let picked = state.gear.pick(&app, &id, level);
    // The zone guide's marks follow the pick (change `guide-window`).
    crate::active_guide::on_character_picked(&app);
    picked
}

/// Deletes a character's captured gear.
#[tauri::command]
pub fn forget_character(app: AppHandle, state: tauri::State<'_, Arc<State>>, name: String) {
    let was_active = {
        let mut inner = lock(&state.gear.inner);
        let was = inner.store.active.as_deref() == Some(name.as_str());
        inner.store.forget(&name);
        was
    };
    if was_active {
        // The detection forgets it too, so the next report does not bring it back empty.
        state.game_log.clear_character(&app);
    }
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

#[cfg(test)]
mod saved_result_tests {
    use super::*;

    fn quote() -> pricing::Quote {
        pricing::Quote {
            source: "trade".into(),
            source_url: Some("https://example.test/search".into()),
            league: "Standard".into(),
            value: 12.5,
            unit: "Exalted Orb".into(),
            low: Some(10.0),
            high: Some(20.0),
            volume: Some(7),
            skipped_mods: vec!["+# to something".into()],
            filters: None,
            icon: None,
            fetched_at: Some(40),
            ninja_unreachable: false,
            ninja_pair: None,
            samples: vec![1.0, 2.0],
        }
    }

    fn ring() -> item_parser::Item {
        item_parser::parse(
            "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 80\n",
        )
        .expect("fixture parses")
    }

    #[test]
    fn rule_a_saved_f2_result_brings_back_the_price_and_the_details() {
        // R-INV-013: what the F2 result kept on disk rebuilds, without a search, the event the
        // details view shows for the restored icon.
        let item = ring();
        let event = crate::CheckEvent::Priced {
            item: item.clone(),
            quote: Box::new(quote()),
            base_price: None,
        };
        let saved = saved_result(&event).expect("a priced result is kept");
        let back = restored_event(&item, &saved);
        let crate::CheckEvent::Priced {
            quote: q, item: i, ..
        } = back
        else {
            panic!("a priced result comes back priced");
        };
        assert_eq!(i, item);
        assert_eq!(
            (q.value, q.unit.as_str(), q.volume),
            (12.5, "Exalted Orb", Some(7))
        );
        assert_eq!(q.skipped_mods, vec!["+# to something".to_string()]);
        assert!(
            q.filters.is_none() && q.samples.is_empty(),
            "no search data is kept"
        );
        // A press that found no price comes back as such.
        let none = crate::CheckEvent::NoPrice {
            item: item.clone(),
            reason: "no listings found on trade for this item".into(),
            code: None,
            search: None,
            base_price: None,
        };
        let saved = saved_result(&none).unwrap();
        assert!(matches!(
            restored_event(&item, &saved),
            crate::CheckEvent::NoPrice { reason, .. } if reason.starts_with("no listings")
        ));
        // Other results (parsed, not an item) are never kept.
        assert!(saved_result(&crate::CheckEvent::NotAnItem).is_none());
    }
}
