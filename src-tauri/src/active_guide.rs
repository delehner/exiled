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
//! (`guide::active::Queue`). The guide has a window of its own (change
//! `independent-overlay-windows`): the price badge, the inventory icons, a toast, the
//! calibration and the overlay neither hide it nor keep it from showing. Only the
//! "which character?" question makes a prompt wait (it would show the wrong character's
//! marks); a place's prompt that waits too long is dropped.
//!
//! A prompt stays until the player marks it done (✓) or dismisses it (✕), or the log
//! shows it done (`ActiveGuide::relevant`); a new zone's prompt replaces it (it stays in
//! the Guide tab's list). The game closing hides it, and it comes back on the next start while still relevant.
//! Where the player is comes from the log's history read at start; after a restart (an
//! update, a reinstall) the place's window comes back once by itself (`ActiveGuide::resume`,
//! change `guide-survives-restart`). The zones marked done ✓ and the highlights ticked or
//! completed by a live log line (change `guide-window`) are kept per character in
//! `guide-marks.json` in the app config dir ([`MarksFile`], behind
//! `guide::active::MarkStore`, keyed by [`character_id`]): highlight ids only, never a log
//! line.
//!
//! The zone guide hotkey, the tray's **Zone guide** and the Guide tab bring the place's
//! prompt back after ✕ ([`on_hotkey`], [`reopen`]); a log line inside the zone updates the
//! pill on screen at once ([`on_events`]).
//!
//! CPU: work happens only on a log poll that had events, and, while the game runs, on a
//! tick every few seconds that only compares numbers (the tick thread sleeps otherwise).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use guide::active::{
    ActiveGuide, Body, CampaignView, Click, HighlightMarks, MarkStore, MemoryMarks, Pump, PumpGate,
    Signal, Step,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::State;
use crate::hud;

/// Event with the [`GuideState`] when the campaign view changed (zone, level, login).
pub const EVENT: &str = "active-guide";

/// While a prompt waits (the game not on screen, the character question), look again this
/// often.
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
    /// The highlight marks of every character (`guide-marks.json`).
    marks: Mutex<MarksFile>,
}

/// `guide-marks.json`: each character's [`HighlightMarks`] (highlight ids only), the
/// [`MarkStore`] of the shell. The character profiles may replace it with their own store
/// (same trait, same character id).
pub struct MarksFile {
    file: Option<PathBuf>,
    memory: MemoryMarks,
    all: MarksOnDisk,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct MarksOnDisk {
    version: u32,
    characters: std::collections::BTreeMap<String, HighlightMarks>,
    /// The characters by last save, oldest first: the oldest go beyond the limit (a file
    /// without it: in name order, then by use).
    recent: Vec<String>,
}

/// `guide-marks.json` format: 2 since only live log lines complete a to-do (version 1
/// could hold completions made by the history read at start).
const MARKS_VERSION: u32 = 2;

/// A file of an older version: its log completions are dropped (the player's ticks stay).
fn upgraded(mut all: MarksOnDisk) -> MarksOnDisk {
    if all.version < MARKS_VERSION {
        for marks in all.characters.values_mut() {
            marks.logged.clear();
        }
        all.version = MARKS_VERSION;
    }
    all
}

/// Most characters kept (the oldest beyond go).
const MAX_CHARACTERS: usize = 64;

impl MarksFile {
    fn load(file: Option<PathBuf>) -> Self {
        let all = file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str::<MarksOnDisk>(&t).ok())
            .map(upgraded)
            .unwrap_or_default();
        Self {
            file,
            memory: MemoryMarks::default(),
            all,
        }
    }
}

impl MarkStore for MarksFile {
    fn load(&self, character: &str) -> HighlightMarks {
        self.all
            .characters
            .get(character)
            .cloned()
            .unwrap_or_else(|| self.memory.load(character))
    }

    fn save(&mut self, character: &str, marks: &HighlightMarks) {
        self.memory.save(character, marks);
        self.all.version = MARKS_VERSION;
        self.all
            .characters
            .insert(character.to_string(), marks.clone());
        evict(&mut self.all, character);
        let Some(file) = &self.file else {
            return;
        };
        match serde_json::to_vec_pretty(&self.all) {
            Ok(bytes) => {
                let tmp = file.with_extension("json.tmp");
                let written =
                    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, file));
                if let Err(e) = written {
                    log::warn!("active guide: could not save the highlight marks: {e}");
                }
            }
            Err(e) => log::warn!("active guide: could not write the highlight marks: {e}"),
        }
    }
}

/// Puts `character` last in the recency list and drops the least recently saved
/// characters beyond [`MAX_CHARACTERS`] (never `character` itself).
fn evict(all: &mut MarksOnDisk, character: &str) {
    let MarksOnDisk {
        characters, recent, ..
    } = all;
    recent.retain(|c| c != character && characters.contains_key(c));
    for c in characters.keys() {
        if c != character && !recent.contains(c) {
            recent.insert(0, c.clone());
        }
    }
    recent.push(character.to_string());
    while characters.len() > MAX_CHARACTERS && recent.len() > 1 {
        let oldest = recent.remove(0);
        characters.remove(&oldest);
    }
}

/// The id the highlight marks are kept under: the active character (`gear.rs`), local only.
/// The one place the character profiles change to give their own id.
pub fn character_id(app: &AppHandle) -> Option<String> {
    app.try_state::<Arc<State>>()?.gear.active_name()
}

/// The active character is only recognized by the login's first zone (change
/// `auto-reconfirm-character`): a later level-up or death may show it was someone else.
fn recognized_by_zone(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<Arc<State>>() else {
        return false;
    };
    match state.game_log.status() {
        crate::game_log::LogStatus::Watching(s) => {
            s.progress.source == Some(log_watcher::Source::Zone) && !s.progress.unsure
        }
        _ => false,
    }
}

struct Inner {
    guide: ActiveGuide,
    /// The waiting prompts and the one on screen (or covered for a moment by the badge, a
    /// toast or the game being closed), with its pill id.
    pump: Pump,
    /// A retry is scheduled; another one is not needed.
    retrying: bool,
    /// One pump at a time (`guide::active::PumpGate`).
    gate: PumpGate,
    /// The character whose marks the guide holds (`None`: none known yet).
    character: Option<String>,
    /// `character` is only recognized by its zone after a login (change
    /// `auto-reconfirm-character`): its marks when it was, so what is marked meanwhile can
    /// move to the right character if the log shows another one in the same login.
    provisional: Option<HighlightMarks>,
}

impl Default for ActiveGuideState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                guide: {
                    // Nobody confirmed yet: nothing marked until a character is.
                    let mut guide = ActiveGuide::new();
                    guide.set_owner_known(false);
                    guide
                },
                pump: Pump::default(),
                retrying: false,
                gate: PumpGate::default(),
                character: None,
                provisional: None,
            }),
            in_game: Mutex::new(false),
            wake: Condvar::new(),
            start: Instant::now(),
            next_id: AtomicU64::new(1),
            marks: Mutex::new(MarksFile::load(None)),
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
        // Compared with the place's to-dos and dropped (never kept or logged).
        E::NpcLine { speaker, text } => Some(Signal::Npc {
            speaker: speaker.clone(),
            text: text.clone(),
        }),
        E::SystemLine { text } => Some(Signal::System(text.clone())),
        E::AreaGenerated { .. } | E::Death { .. } | E::OtherPlayer { .. } => None,
    }
}

/// Registers the state and starts the idle tick: its own small thread, parked on a condvar
/// while the game is not running (woken by `lifecycle` through [`set_in_game`]).
pub fn init(app: &AppHandle) {
    let file = app
        .path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("guide-marks.json"));
    app.manage(ActiveGuideState {
        marks: Mutex::new(MarksFile::load(file)),
        ..ActiveGuideState::default()
    });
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

/// The guide's or the question's window hid (a click, the prompt done, the game closing), or
/// the game came back: the prompt that stays, or the next one, may show. Run off the
/// caller's stack (the HUD may hold its locks).
pub fn hud_free(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // The "which character?" question goes first: the marks wait for the answer
        // (change `auto-reconfirm-character`).
        if !crate::character_prompt::pump(&app) {
            pump(&app);
        }
    });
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
        let marks = inner.guide.marks();
        inner.guide = ActiveGuide::new();
        inner.guide.set_marked(&marked);
        inner.guide.set_marks(&marks);
        let known = inner.character.is_some();
        inner.guide.set_owner_known(known);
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
    let character = character_id(app);
    let zone = recognized_by_zone(app);
    // The active character is already the one at the end of this batch (`game_log.rs`):
    // the lines before a login belong to whoever played before, so the switch waits for
    // the login line; without one, the batch is the active character's.
    let login_at = events
        .iter()
        .position(|e| matches!(signal(e), Some(Signal::Login)));
    let mut changed = false;
    let (update, marks) = {
        let now = g.now();
        let mut inner = g.lock();
        if login_at.is_none() {
            sync_character(&g, &mut inner, character.clone(), zone, false);
        }
        let mut before = inner.guide.marks();
        for (i, event) in events.iter().enumerate() {
            let Some(signal) = signal(event) else {
                continue;
            };
            // The history read at start: whose lines they were is not known, so NPC and
            // system lines check nothing off (the zones and levels still count).
            if backfill && matches!(signal, Signal::Npc { .. } | Signal::System(_)) {
                continue;
            }
            if Some(i) == login_at {
                // Saves the previous character's marks, loads the new one's.
                sync_character(&g, &mut inner, character.clone(), zone, true);
                before = inner.guide.marks();
            }
            changed |= matches!(
                signal,
                Signal::Zone(_) | Signal::Level { .. } | Signal::Login
            );
            for prompt in inner.guide.observe(&signal, now, live, &cfg, steps) {
                inner.pump.queue.push(now, prompt);
            }
        }
        // History read while the game is closed: yesterday's place, not where the player
        // will be; its window must not come back when the game starts.
        if backfill && !crate::lifecycle::in_game(app) {
            inner.guide.cancel_resume();
        }
        let after = inner.guide.marks();
        let marks = (after != before).then_some(after);
        changed |= marks.is_some();
        // A line inside the zone (a boss, a level) may have checked a to-do off: the pill
        // on screen shows it now, not on the next zone (change `guide-window`).
        let Inner { guide, pump, .. } = &mut *inner;
        (pump.refresh_current(guide), marks)
    };
    if let (Some(marks), Some(character)) = (marks, character) {
        save_marks(&g, &character, &marks);
    }
    if changed {
        emit_state(app);
    }
    if let Some((pill, prompt)) = update {
        hud::update_guide(app, pill, prompt);
    }
    pump(app);
}

/// The guide holds the marks of `character`: when another character plays, the previous
/// one's marks are saved and the new one's loaded (under the guide's lock).
///
/// `zone`: `character` is only recognized by the login's first zone (change
/// `auto-reconfirm-character`); its marks then are kept as a baseline. When another
/// character takes over in the same login (a level-up, a death, a "yes" or a pick; not a
/// `login` line), what was marked since the baseline was really the new character's: the
/// old one gets its baseline back and the new one gets those changes. A proof of the same
/// character (no longer `zone`) keeps them where they are.
fn sync_character(
    g: &ActiveGuideState,
    inner: &mut Inner,
    character: Option<String>,
    zone: bool,
    login: bool,
) {
    // No confirmed character (the neutral state): nothing is ticked, completed or saved.
    inner.guide.set_owner_known(character.is_some());
    if inner.character == character {
        if !zone {
            inner.provisional = None;
        } else if (login || inner.provisional.is_none()) && character.is_some() {
            // A new login starts a new baseline: the last login's marks stay put.
            inner.provisional = Some(inner.guide.marks());
        }
        return;
    }
    let mut store = g.marks.lock().unwrap_or_else(PoisonError::into_inner);
    let baseline = inner.provisional.take();
    let moved = match (baseline, inner.character.as_deref(), character.as_deref()) {
        (Some(baseline), Some(old), Some(_)) if !login => {
            let delta = inner.guide.marks().since(&baseline);
            store.save(old, &baseline);
            Some(delta).filter(|d| !d.is_empty())
        }
        (_, old, _) => {
            if let Some(old) = old {
                store.save(old, &inner.guide.marks());
            }
            None
        }
    };
    let mut marks = character
        .as_deref()
        .map(|c| store.load(c))
        .unwrap_or_default();
    if let (Some(delta), Some(new)) = (moved, character.as_deref()) {
        // Counts only: never an id, an area or a name in the log.
        log::info!("active guide: marks made under a zone guess moved to the proven character");
        delta.apply(&mut marks);
        store.save(new, &marks);
    }
    inner.guide.set_marks(&marks);
    if zone && character.is_some() {
        inner.provisional = Some(marks);
    }
    inner.character = character;
}

fn save_marks(g: &ActiveGuideState, character: &str, marks: &HighlightMarks) {
    g.marks
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .save(character, marks);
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
/// dismissed; it leaves the queue only once the HUD showed it (`hud::guide` refuses only
/// while the game is not on screen), and a refused one is tried again shortly. Its cooldown
/// starts when it is first shown.
fn pump(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    // One at a time: a call while one runs makes it run once more (QA B15: two pumps showed
    // the same prompt twice, and the pill on screen and the pump disagreed).
    if !g.lock().gate.enter() {
        return;
    }
    // A panic in a run must not leave the gate shut for good (the guide would never show
    // again until a restart): the gate opens on the way out, whatever happens.
    struct Open<'a>(&'a ActiveGuideState);
    impl Drop for Open<'_> {
        fn drop(&mut self) {
            if std::thread::panicking() {
                self.0.lock().gate = PumpGate::default();
            }
        }
    }
    let _open = Open(&g);
    loop {
        pump_once(app, &g);
        if !g.lock().gate.leave() {
            break;
        }
    }
}

fn pump_once(app: &AppHandle, g: &ActiveGuideState) {
    if !crate::lifecycle::in_game(app) {
        return;
    }
    let Some(cfg) = settings(app).map(|s| s.config()) else {
        let closed = {
            let mut inner = g.lock();
            inner.pump.queue.clear();
            inner.pump.take_current()
        };
        if let Some((id, _)) = closed {
            hud::hide_guide(app, id);
        }
        return;
    };
    let on_screen = hud::guide_id(app);
    // The guide's window is its own, but it waits for the open overlay (it would sit on top
    // and take its clicks; the overlay has the Guide tab, change `independent-overlay-windows`)
    // and for the "which character?" question (change `auto-reconfirm-character`: the marks
    // would be the wrong character's).
    let free = domain::hud_windows::guide_may_show(
        hud::overlay_open(app),
        crate::character_prompt::pending(app),
    );
    let now = g.now();
    let next = {
        let mut inner = g.lock();
        let Inner { guide, pump, .. } = &mut *inner;
        // After a restart (update, reinstall) with the player still in the place the
        // history put them in: its window comes back once, with the character's marks
        // (change `guide-survives-restart`).
        if let Some(prompt) = guide.resume(&cfg) {
            log::info!(
                "active guide: {} prompt back after the restart",
                body_kind(&prompt.body)
            );
            pump.reopen(now, prompt);
        }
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
    let character = character_id(app);
    let zone = recognized_by_zone(app);
    let (closed, marks) = {
        let mut inner = g.lock();
        sync_character(&g, &mut inner, character.clone(), zone, false);
        let before = inner.guide.marks();
        if done {
            inner.guide.mark_done(key);
        } else {
            inner.guide.dismiss(key);
        }
        let after = inner.guide.marks();
        (inner.pump.close(key), (after != before).then_some(after))
    };
    // ✓ on a zone is kept for the character (change `guide-window`).
    if marks.is_some() && character.is_some() {
        save_later(app);
    }
    emit_state(app);
    match closed {
        Some(id) => hud::hide_guide(app, id),
        None => pump(app),
    }
}

/// A tick on a highlight (the Guide tab's card or zone list, the pill's or the panel's
/// row; `id` from the data, any zone): done or not, whatever the log says. Kept for the
/// active character (`guide-marks.json`, change `guide-window`).
#[tauri::command]
pub fn active_guide_tick(app: AppHandle, id: String, done: bool) {
    apply_click(&app, &Click::Highlight { id, done });
}

/// The player's ✓ on a zone of the Guide tab's list (any zone), set or cleared. Kept for
/// the active character like the ticks.
#[tauri::command]
pub fn active_guide_mark_zone(app: AppHandle, area: String, done: bool) {
    apply_click(&app, &Click::Zone { area, done });
}

/// A click from either view (change `guide-window`): the same marks for the confirmed
/// character, saved, and shown at once in the Guide tab and in the in-game window. With
/// no confirmed character nothing changes or is written.
fn apply_click(app: &AppHandle, click: &Click) {
    let Some(g) = guide_state(app) else {
        return;
    };
    let character = character_id(app);
    let zone = recognized_by_zone(app);
    let (update, marks) = {
        let mut inner = g.lock();
        sync_character(&g, &mut inner, character.clone(), zone, false);
        let before = inner.guide.marks();
        let Inner { guide, pump, .. } = &mut *inner;
        let update = guide::active::click(guide, pump, click);
        let after = guide.marks();
        (update, (after != before).then_some(after))
    };
    // Kept for the character, off the main thread; the marks are read there, so a later
    // save never writes older marks over newer ones.
    if character.is_some() && marks.is_some() {
        save_later(app);
    }
    emit_state(app);
    // The pill on screen shows the tick too: its content is replaced in place (same id, so
    // no new measure; the rows only reorder, the height stays). A zone ✓ may close it.
    if let Some((pill, prompt)) = update {
        hud::update_guide(app, pill, prompt);
    }
    if matches!(click, Click::Zone { .. }) {
        pump(app);
    }
}

/// The player picked a character (or nobody) in the picker (`gear::set_active_character`):
/// the guide holds that character's marks now, and the Guide tab and the pill on screen show
/// them at once. Only the picker calls this: a character the log names switches with its
/// login line (`on_events`), so the lines before it stay with whoever played them.
pub fn on_character_picked(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    let character = character_id(app);
    let zone = recognized_by_zone(app);
    let update = {
        let mut inner = g.lock();
        sync_character(&g, &mut inner, character, zone, false);
        let Inner { guide, pump, .. } = &mut *inner;
        pump.refresh_current(guide)
    };
    emit_state(app);
    if let Some((pill, prompt)) = update {
        hud::update_guide(app, pill, prompt);
    }
    // A pick after a restart: the place's window may come back now, with these marks (off
    // the command's stack, like the HUD's other callers).
    hud_free(app);
}

/// Saves the active character's marks off the main thread, reading them there, so a
/// later save never writes older marks over newer ones.
fn save_later(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(g) = guide_state(&app) {
            let inner = g.lock();
            if let Some(c) = inner.character.as_deref() {
                save_marks(&g, c, &inner.guide.marks());
            }
        }
    });
}

/// The zone guide hotkey (`hotkey::Action::ZoneGuide`, change `guide-window`): hides the
/// guide's window when it shows (like ✕: the zone's state stays in memory), else brings
/// back the prompt of the place the player is in. Nothing is sent to the game.
pub fn on_hotkey(app: &AppHandle) {
    let on_screen = hud::guide_id(app);
    let current = guide_state(app).and_then(|g| {
        g.lock()
            .pump
            .current()
            .filter(|(id, _)| Some(*id) == on_screen)
            .map(|(_, p)| p.key.clone())
    });
    match current {
        Some(key) => close(app, &key, false),
        None => reopen(app),
    }
}

/// Brings back the prompt of the place the player is in (the hotkey, the tray's **Zone
/// guide**, the Guide tab's button), even after ✕ or ✓; it shows at once in its own window,
/// whatever else is open (the F2 badge, the icons, a toast, the overlay). A toast says so
/// when the guide is off or has nothing for this place.
pub fn reopen(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    if settings(app).is_none() {
        hud::toast(app, hud::Toast::GuideOff);
        return;
    }
    let prompt = {
        let now = g.now();
        let mut inner = g.lock();
        let Inner { guide, pump, .. } = &mut *inner;
        let prompt = guide.reopen();
        if let Some(p) = &prompt {
            pump.reopen(now, p.clone());
        }
        prompt
    };
    match prompt {
        Some(p) => {
            log::info!("active guide: {} prompt brought back", body_kind(&p.body));
            emit_state(app);
            pump(app);
        }
        None => hud::toast(app, hud::Toast::GuideNothing),
    }
}

/// The layout or the place changed (`hud_guide_layout`, `guide_window_reset`): the prompt
/// on screen shows again as a new pill (measured and placed anew).
pub fn reshow(app: &AppHandle) {
    let Some(g) = guide_state(app) else {
        return;
    };
    let on_screen = hud::guide_id(app);
    let prompt = {
        let inner = g.lock();
        inner
            .pump
            .current()
            .filter(|(id, _)| Some(*id) == on_screen)
            .map(|(_, p)| p.clone())
    };
    let Some(prompt) = prompt else {
        return;
    };
    let id = g.next_id.fetch_add(1, Ordering::SeqCst);
    if hud::guide(app, id, prompt.clone()) {
        let now = g.now();
        let fits = {
            let mut inner = g.lock();
            let Inner { guide, pump, .. } = &mut *inner;
            pump.shown(guide, id, prompt, now)
        };
        if !fits {
            hud::hide_guide(app, id);
        }
    }
}

/// The Guide tab's **Show in game** button: [`reopen`].
#[tauri::command]
pub fn active_guide_show(app: AppHandle) {
    reopen(&app);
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
        let mut inner = g.lock();
        inner.pump.queue.clear();
        inner.guide.cancel_resume();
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

    #[test]
    fn the_least_recently_saved_character_goes_never_the_one_saved() {
        let mut all = MarksOnDisk::default();
        for n in 0..MAX_CHARACTERS {
            let name = format!("Char_{n:02}");
            all.characters
                .insert(name.clone(), HighlightMarks::default());
            evict(&mut all, &name);
        }
        // A name first in order is kept: the oldest save goes.
        all.characters
            .insert("Aaron".into(), HighlightMarks::default());
        evict(&mut all, "Aaron");
        assert_eq!(all.characters.len(), MAX_CHARACTERS);
        assert!(all.characters.contains_key("Aaron"));
        assert!(!all.characters.contains_key("Char_00"));
        assert_eq!(all.recent.last().map(String::as_str), Some("Aaron"));
    }

    #[test]
    fn the_marks_file_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("exiled-guide-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("guide-marks.json");
        let _ = std::fs::remove_file(&file);
        let marks = HighlightMarks {
            ticked: vec![("grelwood:quest".into(), true)],
            logged: vec!["cemetery-of-the-eternals:boss".into()],
            zones: vec!["Clearfell".into()],
        };
        let mut store = MarksFile::load(Some(file.clone()));
        store.save("A_Char", &marks);
        // The app starts again (an update, a reinstall): the same file, the same marks.
        let again = MarksFile::load(Some(file.clone()));
        assert_eq!(again.load("A_Char"), marks);
        assert_eq!(again.load("B_Char"), HighlightMarks::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_version_1_file_loses_its_log_completions_but_keeps_the_ticks() {
        let old: MarksOnDisk = serde_json::from_str(
            r#"{"version":1,"characters":{"A_Char":{"ticked":[["clearfell:reward",true]],"logged":["riverbank:boss"]}}}"#,
        )
        .unwrap();
        let all = upgraded(old);
        let marks = &all.characters["A_Char"];
        assert!(marks.logged.is_empty());
        assert_eq!(marks.ticked, vec![("clearfell:reward".to_string(), true)]);
        assert_eq!(all.version, MARKS_VERSION);
    }

    /// Change `auto-reconfirm-character`: what is marked while the character is only
    /// recognized by its zone goes to the character the log proves next in the same login.
    #[test]
    fn marks_under_a_wrong_zone_guess_move_to_the_proven_character() {
        let g = ActiveGuideState::default();
        let mut inner = g.lock();
        let a = Some("A_Char".to_string());
        let b = Some("B_Char".to_string());
        // A, proven earlier, has one tick; B has one of its own.
        g.marks.lock().unwrap().save(
            "A_Char",
            &HighlightMarks {
                ticked: vec![("old:a".into(), true)],
                ..HighlightMarks::default()
            },
        );
        g.marks.lock().unwrap().save(
            "B_Char",
            &HighlightMarks {
                ticked: vec![("old:b".into(), true)],
                ..HighlightMarks::default()
            },
        );
        // After the login, A is recognized by the zone; the player ticks two to-dos.
        sync_character(&g, &mut inner, a.clone(), true, true);
        inner.guide.tick_highlight("grelwood:one", true);
        inner.guide.tick_highlight("grelwood:two", true);
        // B levels up in the same login: B was playing.
        sync_character(&g, &mut inner, b.clone(), false, false);
        let store = g.marks.lock().unwrap();
        assert_eq!(
            store.load("A_Char").ticked,
            vec![("old:a".to_string(), true)]
        );
        assert_eq!(
            store.load("B_Char").ticked,
            vec![
                ("grelwood:one".to_string(), true),
                ("grelwood:two".to_string(), true),
                ("old:b".to_string(), true),
            ]
        );
        drop(store);
        assert_eq!(inner.guide.marks().ticked.len(), 3);
        assert!(inner.provisional.is_none());
    }

    #[test]
    fn marks_under_a_right_zone_guess_stay_and_a_login_keeps_them() {
        let g = ActiveGuideState::default();
        let mut inner = g.lock();
        let a = Some("A_Char".to_string());
        sync_character(&g, &mut inner, a.clone(), true, true);
        inner.guide.tick_highlight("grelwood:one", true);
        // A's own level-up: the same character, now proven.
        sync_character(&g, &mut inner, a.clone(), false, false);
        assert!(inner.provisional.is_none());
        sync_character(&g, &mut inner, Some("B_Char".into()), false, false);
        assert_eq!(
            g.marks.lock().unwrap().load("A_Char").ticked,
            vec![("grelwood:one".to_string(), true)]
        );
        // A zone guess ended by a login line: the marks stay with whoever was active.
        let g = ActiveGuideState::default();
        let mut inner = g.lock();
        sync_character(&g, &mut inner, a, true, true);
        inner.guide.tick_highlight("grelwood:one", true);
        sync_character(&g, &mut inner, None, false, true);
        assert_eq!(
            g.marks.lock().unwrap().load("A_Char").ticked,
            vec![("grelwood:one".to_string(), true)]
        );
    }
}
