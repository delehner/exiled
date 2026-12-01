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
//! CPU: work happens only on a log poll that had events, and, while the game runs, on a
//! tick every few seconds that only compares numbers (the tick thread sleeps otherwise).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use guide::active::{ActiveGuide, Body, CampaignView, Queue, Signal};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::State;
use crate::hud::{self, Showing};

/// Event with the [`GuideState`] when the campaign view changed (zone, level, login).
pub const EVENT: &str = "active-guide";

/// How long a prompt stays: a map's two lines a bit longer.
const SHOW_FOR: Duration = Duration::from_secs(5);
const SHOW_MAP_FOR: Duration = Duration::from_secs(9);
/// The fade after a prompt, before the next one.
const GAP: Duration = Duration::from_millis(600);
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
    queue: Queue,
    /// A pump is scheduled; another one is not needed.
    pumping: bool,
}

impl Default for ActiveGuideState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                guide: ActiveGuide::new(),
                queue: Queue::default(),
                pumping: false,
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
        E::CharacterSelect => Some(Signal::Login),
        E::AreaGenerated { .. } | E::Death { .. } => None,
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

/// The game started (`true`) or closed: wakes or parks the tick thread.
pub fn set_in_game(app: &AppHandle, playing: bool) {
    if let Some(g) = guide_state(app) {
        *g.in_game.lock().unwrap_or_else(PoisonError::into_inner) = playing;
        g.wake.notify_all();
    }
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
    {
        let mut inner = g.lock();
        inner.guide = ActiveGuide::new();
        inner.queue.clear();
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
                inner.queue.push(now, prompt);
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
        g.lock().queue.clear();
        return;
    }
    let Some(settings) = settings(app) else {
        return;
    };
    let now = g.now();
    let prompt = g.lock().guide.tick(now, &settings.config());
    if let Some(prompt) = prompt {
        g.lock().queue.push(now, prompt);
        pump(app);
    }
}

/// Shows the next waiting prompt when the HUD is free, and schedules the one after it. The
/// prompt leaves the queue only once the HUD showed it (`hud::guide` refuses while the F2
/// badge, the inventory icons or the calibration are up); a refused one stays first and is
/// tried again shortly, until it goes stale. Its cooldown starts when it is shown.
fn pump(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    if !crate::lifecycle::in_game(app) || settings(app).is_none() {
        g.lock().queue.clear();
        return;
    }
    let candidate = {
        let mut inner = g.lock();
        if inner.pumping {
            return;
        }
        let now = g.now();
        let Some(head) = inner.queue.peek(now).cloned() else {
            return;
        };
        inner.pumping = true;
        // Another prompt (shown out first) or a short toast: wait.
        (!matches!(hud::showing(app), Some(Showing::Guide | Showing::Toast))).then_some(head)
    };
    let wait = match candidate {
        Some(prompt) => {
            let show_for = if matches!(prompt.body, Body::Map { .. }) {
                SHOW_MAP_FOR
            } else {
                SHOW_FOR
            };
            let id = g.next_id.fetch_add(1, Ordering::SeqCst);
            if hud::guide(app, id, prompt.clone(), show_for) {
                // The prompt's kind and category only: never an area or a line of the log.
                log::info!(
                    "active guide: prompt {id} shown ({:?}, {})",
                    prompt.category,
                    body_kind(&prompt.body)
                );
                let now = g.now();
                let mut inner = g.lock();
                if inner.queue.peek(now).is_some_and(|p| p.key == prompt.key) {
                    inner.queue.pop(now);
                }
                inner.guide.shown(&prompt, now);
                show_for + GAP
            } else {
                RETRY
            }
        }
        None => RETRY,
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(wait).await;
        if let Some(g) = guide_state(&app) {
            g.lock().pumping = false;
        }
        pump(&app);
    });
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

/// The game closed: nothing waits for the next session.
pub fn exited(app: &AppHandle) {
    set_in_game(app, false);
    if let Some(g) = guide_state(app) {
        g.lock().queue.clear();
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
