//! The active guide (change `active-guide`): turns the game log's events into short prompts
//! in the mini HUD, without opening the overlay. The rules live in `guide::active` (pure,
//! tested with synthetic log lines); this module feeds it and shows what it says.
//!
//! Policy (CLAUDE.md): it only uses what the game log already shows the player and only
//! while **Read game log** is on (it gets its events from `game_log.rs`, nothing else is
//! read). It keeps nothing on disk, logs no log line, no chat and no character name (the
//! name of a level-up line is dropped in [`signal`]), sends nothing anywhere and never
//! sends input to the game. The HUD never takes the focus and shows only while Path of
//! Exile 2 runs (`lifecycle`); one prompt is visible at a time, a few wait
//! (`guide::active::Queue`), and a prompt never covers a price badge, the inventory icons
//! or the calibration: it waits, and is dropped when it gets old.
//!
//! A prompt stays until the player marks it done (✓) or dismisses it (✕), or the log
//! shows it done (`ActiveGuide::relevant`); a new zone's prompt replaces it (it stays in
//! the Guide tab's list). The badge or a toast cover it for a moment, then it comes back;
//! the game closing hides it, and it comes back on the next start while still relevant.
//! The zones marked done are kept in memory for the app's run (nothing on disk: the log's
//! history rebuilds the rest).
//!
//! CPU: work happens only on a log poll that had events, and, while the game runs, on a
//! tick every few seconds that only compares numbers (the tick thread sleeps otherwise).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use guide::active::{ActiveGuide, Body, CampaignView, Pump, Signal, Step};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::State;
use crate::hud;

/// Event with the [`GuideState`] when the campaign view changed (zone, level, login).
pub const EVENT: &str = "active-guide";

/// While the HUD is busy with something else, look again this often.
const RETRY: Duration = Duration::from_millis(1500);
/// The idle-in-town check.
const TICK: Duration = Duration::from_secs(10);

/// What the Guide tab shows and the settings it follows.
#[derive(Debug, Clone, Serialize)]
pub struct GuideState {
    /// Read game log and the active guide are both on.
    pub active: bool,
    pub campaign: CampaignView,
}

pub struct ActiveGuideState {
    inner: Mutex<Inner>,
    /// Whether Path of Exile 2 runs, for the tick thread: it sleeps on `wake` while not.
    in_game: Mutex<bool>,
    wake: Condvar,
    start: Instant,
    /// Bumped for every prompt shown (the HUD's pill id).
    next_id: AtomicU64,
}

struct Inner {
    guide: ActiveGuide,
    /// The waiting prompts and the one on screen (or covered for a moment by the badge, a
    /// toast or the game being closed), with its pill id.
    pump: Pump,
    /// A retry is scheduled; another one is not needed.
    retrying: bool,
}

impl Default for ActiveGuideState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                guide: ActiveGuide::new(),
                pump: Pump::default(),
                retrying: false,
            }),
            in_game: Mutex::new(false),
            wake: Condvar::new(),
            start: Instant::now(),
            next_id: AtomicU64::new(1),
        }
    }
}

impl ActiveGuideState {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_secs()
    }
}

/// The guide's signal for a log event; `None` for events it does not use. The character
/// name of a level-up line is dropped here.
pub fn signal(event: &log_watcher::Event) -> Option<Signal> {
    use log_watcher::Event as E;
    match event {
        E::ZoneEntered { area } => Some(Signal::Zone(area.clone())),
        E::LevelUp { level, class, .. } => Some(Signal::Level {
            level: *level,
            class: class.clone(),
        }),
        E::PassiveAllocated { .. } => Some(Signal::Allocated),
        E::PassiveUnallocated { .. } => Some(Signal::Unallocated),
        E::CharacterSelect | E::ClientOpened => Some(Signal::Login),
        E::AreaGenerated { .. } | E::Death { .. } | E::OtherPlayer { .. } => None,
    }
}

/// Registers the state and starts the idle tick: its own small thread, parked on a condvar
/// while the game is not running (woken by `lifecycle` through [`set_in_game`]).
pub fn init(app: &AppHandle) {
    app.manage(ActiveGuideState::default());
    set_in_game(app, crate::lifecycle::in_game(app));
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("active-guide".into())
        .spawn(move || {
            loop {
                let Some(g) = guide_state(&app) else {
                    return;
                };
                let playing = g.in_game.lock().unwrap_or_else(PoisonError::into_inner);
                // Parked until the game runs; then one tick every TICK (woken early when the
                // game closes, which parks it again).
                let playing = g
                    .wake
                    .wait_while(playing, |p| !*p)
                    .unwrap_or_else(PoisonError::into_inner);
                let (playing, _) = g
                    .wake
                    .wait_timeout(playing, TICK)
                    .unwrap_or_else(PoisonError::into_inner);
                let tick_now = *playing;
                drop(playing);
                if tick_now {
                    tick(&app);
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("could not start the active guide's tick: {e}");
    }
}

/// The game started (`true`) or closed: wakes or parks the tick thread; on a start, a
/// prompt still pending comes back. `lifecycle` stores `in_game` before calling this, and
/// the pump runs on a task after it, so it never sees the game as not running yet; a pump
/// that still did would be redone by the tick thread, woken here, on its next tick.
pub fn set_in_game(app: &AppHandle, playing: bool) {
    if let Some(g) = guide_state(app) {
        *g.in_game.lock().unwrap_or_else(PoisonError::into_inner) = playing;
        g.wake.notify_all();
    }
    if playing {
        hud_free(app);
    }
}

/// The HUD hid (a timer, a click, the game closing): the prompt that stays, or the next
/// one, may show. Run off the caller's stack (the HUD may hold its locks).
pub fn hud_free(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { pump(&app) });
}

fn guide_state(app: &AppHandle) -> Option<tauri::State<'_, ActiveGuideState>> {
    app.try_state::<ActiveGuideState>()
}

fn settings(app: &AppHandle) -> Option<crate::settings::ActiveGuideSettings> {
    let state = app.try_state::<Arc<State>>()?;
    let s = state.settings();
    (s.log_enabled && s.active_guide.enabled).then_some(s.active_guide)
}

/// A new log watcher started (setting changed, path changed): the state starts over from
/// its backfill.
pub fn on_log_restart(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    let closed = {
        let mut inner = g.lock();
        let marked = inner.guide.marked();
        let ticked = inner.guide.ticked();
        inner.guide = ActiveGuide::new();
        inner.guide.set_marked(&marked);
        inner.guide.set_ticked(&ticked);
        inner.pump.queue.clear();
        inner.pump.take_current()
    };
    if let Some((id, _)) = closed {
        hud::hide_guide(app, id);
    }
    emit_state(app);
}

/// The events of one log poll (`game_log.rs`). `backfill`: the history read when the
/// watcher started; it updates the state but shows nothing.
pub fn on_events(app: &AppHandle, events: &[log_watcher::Event], backfill: bool) {
    let Some(g) = guide_state(app) else {
        return;
    };
    let settings = settings(app);
    let cfg = settings.map(|s| s.config()).unwrap_or_default();
    // The build's steps only when the guide was already computed (the Guide tab was
    // opened); nothing is built or downloaded for a log line.
    let build = app
        .try_state::<Arc<State>>()
        .and_then(|s| s.guide.cached_steps())
        .map(|(_, steps)| steps);
    let empty = Vec::new();
    let steps = build.as_deref().unwrap_or(&empty);
    let live = !backfill && settings.is_some() && crate::lifecycle::in_game(app);
    let mut changed = false;
    {
        let now = g.now();
        let mut inner = g.lock();
        for event in events {
            let Some(signal) = signal(event) else {
                continue;
            };
            changed |= !matches!(signal, Signal::Allocated | Signal::Unallocated);
            for prompt in inner.guide.observe(&signal, now, live, &cfg, steps) {
                inner.pump.queue.push(now, prompt);
            }
        }
    }
    if changed {
        emit_state(app);
    }
    pump(app);
}

fn tick(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    if !crate::lifecycle::in_game(app) {
        g.lock().pump.queue.clear();
        return;
    }
    let Some(settings) = settings(app) else {
        return;
    };
    let now = g.now();
    let prompt = g.lock().guide.tick(now, &settings.config());
    if let Some(prompt) = prompt {
        g.lock().pump.queue.push(now, prompt);
    }
    // Also closes a prompt the time made irrelevant, and brings back a covered one.
    pump(app);
}

/// Shows, keeps, replaces or closes the guide's prompt. A prompt stays until it is done or
/// dismissed; it leaves the queue only once the HUD showed it (`hud::guide` refuses while
/// the F2 badge, the inventory icons or the calibration are up), and a refused one is tried
/// again shortly. Its cooldown starts when it is first shown.
fn pump(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    if !crate::lifecycle::in_game(app) {
        return;
    }
    if settings(app).is_none() {
        let closed = {
            let mut inner = g.lock();
            inner.pump.queue.clear();
            inner.pump.take_current()
        };
        if let Some((id, _)) = closed {
            hud::hide_guide(app, id);
        }
        return;
    }
    let on_screen = hud::guide_id(app);
    let free = hud::showing(app).is_none() && !overlay_open(app);
    let now = g.now();
    let next = {
        let mut inner = g.lock();
        let Inner { guide, pump, .. } = &mut *inner;
        pump.next(guide, on_screen, free, now)
    };
    match next {
        Step::Idle => {}
        Step::Wait => retry(app),
        Step::Close(id) => {
            log::info!("active guide: prompt {id} done");
            hud::hide_guide(app, id);
            emit_state(app);
        }
        Step::Show(prompt) => {
            let id = g.next_id.fetch_add(1, Ordering::SeqCst);
            if hud::guide(app, id, prompt.clone()) {
                // The prompt's kind and category only: never an area or a line of the log.
                log::info!(
                    "active guide: prompt {id} shown ({:?}, {})",
                    prompt.category,
                    body_kind(&prompt.body)
                );
                let now = g.now();
                // Checked again under the lock: the HUD drew it outside the lock, and a zone
                // entered meanwhile must not leave this (now old) pill on screen.
                let fits = {
                    let mut inner = g.lock();
                    let Inner { guide, pump, .. } = &mut *inner;
                    pump.shown(guide, id, prompt, now)
                };
                emit_state(app);
                if !fits {
                    log::info!("active guide: prompt {id} outdated as it showed");
                    hud::hide_guide(app, id);
                    retry(app);
                }
            } else {
                retry(app);
            }
        }
    }
}

/// Looks again in a moment (at most one retry waits).
fn retry(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    {
        let mut inner = g.lock();
        if inner.retrying {
            return;
        }
        inner.retrying = true;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(RETRY).await;
        if let Some(g) = guide_state(&app) {
            g.lock().retrying = false;
        }
        pump(&app);
    });
}

fn overlay_open(app: &AppHandle) -> bool {
    app.get_webview_window(crate::OVERLAY)
        .is_some_and(|w| w.is_visible().unwrap_or(false))
}

/// ✓ on the prompt `key` (the pill or the Guide tab): the zone, trial or level step is
/// marked done in the guide (checked in the Guide tab) and the prompt closes.
#[tauri::command]
pub fn active_guide_done(app: AppHandle, key: String) {
    close(&app, &key, true);
}

/// ✕ on the prompt `key`: it closes and stays away until the next zone or level.
#[tauri::command]
pub fn active_guide_dismiss(app: AppHandle, key: String) {
    close(&app, &key, false);
}

fn close(app: &AppHandle, key: &str, done: bool) {
    let Some(g) = guide_state(app) else {
        return;
    };
    let closed = {
        let mut inner = g.lock();
        if done {
            inner.guide.mark_done(key);
        } else {
            inner.guide.dismiss(key);
        }
        inner.pump.close(key)
    };
    emit_state(app);
    match closed {
        Some(id) => hud::hide_guide(app, id),
        None => pump(app),
    }
}

/// A tick on a highlight of the Guide tab's card (`id` from the data): done or not. Kept in
/// memory for the app's run, like the zones marked done.
#[tauri::command]
pub fn active_guide_tick(app: AppHandle, id: String, done: bool) {
    let Some(g) = guide_state(&app) else {
        return;
    };
    let update = {
        let mut inner = g.lock();
        let Inner { guide, pump, .. } = &mut *inner;
        guide.tick_highlight(&id, done);
        pump.refresh_current(guide)
    };
    emit_state(&app);
    // The pill on screen shows the tick too: its content is replaced in place (same id, so
    // no new measure; the rows only reorder, the height stays).
    if let Some((pill, prompt)) = update {
        hud::update_guide(&app, pill, prompt);
    }
}

/// A prompt's kind for the app log (no area, no name).
fn body_kind(body: &Body) -> &'static str {
    match body {
        Body::Zone { .. } => "zone",
        Body::Town { .. } => "town",
        Body::LevelUp { .. } => "level_up",
        Body::Trial { .. } => "trial",
        Body::Reward { .. } => "reward",
        Body::SkippedSide { .. } => "skipped_side",
        Body::Waypoint { .. } => "waypoint",
        Body::Passives { .. } => "passives",
        Body::Map { .. } => "map",
        Body::Content { .. } => "content",
    }
}

/// The game closed: the pill is hidden with the HUD (`lifecycle`); the prompt on screen is
/// kept for the next start, the ones waiting are dropped.
pub fn exited(app: &AppHandle) {
    set_in_game(app, false);
    if let Some(g) = guide_state(app) {
        g.lock().pump.queue.clear();
    }
}

fn current(app: &AppHandle) -> GuideState {
    let campaign = guide_state(app)
        .map(|g| g.lock().guide.view())
        .unwrap_or_default();
    GuideState {
        active: settings(app).is_some(),
        campaign,
    }
}

fn emit_state(app: &AppHandle) {
    let _ = app.emit_to(crate::OVERLAY, EVENT, current(app));
}

async fn sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// The campaign step for the Guide tab: the act, the zone the player is in and the
/// objectives checked off from the log.
#[tauri::command]
pub fn get_active_guide(app: AppHandle) -> GuideState {
    current(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_character_name_never_reaches_the_guide() {
        let s = signal(&log_watcher::Event::LevelUp {
            character: "Test_Char".into(),
            class: "Warrior".into(),
            level: 3,
        });
        assert_eq!(
            s,
            Some(Signal::Level {
                level: 3,
                class: "Warrior".into()
            })
        );
        assert_eq!(
            signal(&log_watcher::Event::Death {
                character: "Test_Char".into()
            }),
            None
        );
    }
}
