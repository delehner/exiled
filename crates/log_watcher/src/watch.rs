//! Tailer + parser + current state, and a background polling thread.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use crate::parse::{Event, parse_line};
use crate::tail::{TailOptions, Tailer};

/// What the log says about the current character and area. Fields stay `None` until a
/// matching line was read.
///
/// The log has no character id: here `character`, `class` and `level` are the last
/// level-up line's, whoever it was (a party member too). Which one is the player's own is
/// worked out by [`crate::Identity`], whose [`apply_to`](crate::Identity::apply_to) gives
/// the progress the app shows. It does not name the character that is picked on the character
/// select screen either, so a login or a return to that screen (`Event::CharacterSelect`)
/// forgets the character, level, class and area, and only the next level-up fills them in
/// again: never the previous character's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub character: Option<String>,
    pub class: Option<String>,
    pub level: Option<u32>,
    pub area: Option<String>,
    pub area_level: Option<u32>,
    /// How many times the log showed a login or the character select screen. Only ever
    /// grows; a change means "another character may be playing now".
    pub switches: u32,
    /// The character, class and level come from the player's hand, not from the log
    /// (set by the app on top of this, never by [`Progress::apply`]).
    pub manual: bool,
    /// How the character was found (`identity`); `None` while it is unknown. Set by the
    /// app through [`crate::Identity::apply_to`], never by [`Progress::apply`].
    pub source: Option<crate::identity::Source>,
    /// A level-up that may be the player's or a party member's: the overlay asks once.
    pub confirm: Option<crate::identity::Candidate>,
    /// A login or client start was seen and no character was proven or picked since: the
    /// app shows the neutral "which character?" state (change `character-profiles`). Set
    /// through [`crate::Identity::apply_to`].
    pub unsure: bool,
    /// A known character the login's first zone points at: the picker's first option only.
    pub suggestion: Option<String>,
    pub hint: Option<crate::identity::Hint>,
    /// The login's first zone recognized nobody: the app asks in game which character plays
    /// (change `auto-reconfirm-character`). Set through [`crate::Identity::apply_to`].
    pub ask: bool,
    /// The time stamp (`YYYY/MM/DD HH:MM:SS`, the log's local time) of the last login or
    /// client start read, so the app can tell a login that came after the player's pick
    /// from one replayed by the backfill. Set by [`LogWatcher::poll`]; not sent to the UI.
    #[serde(skip)]
    pub login_at: Option<String>,
}

impl Progress {
    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::LevelUp {
                character,
                class,
                level,
            } => {
                self.character = Some(character.clone());
                self.class = Some(class.clone());
                self.level = Some(*level);
                self.manual = false;
            }
            Event::ZoneEntered { area } => self.area = Some(area.clone()),
            Event::AreaGenerated { area_level, .. } => self.area_level = Some(*area_level),
            Event::PassiveAllocated { .. }
            | Event::PassiveUnallocated { .. }
            | Event::Death { .. }
            | Event::OtherPlayer { .. }
            | Event::NpcLine { .. }
            | Event::SystemLine { .. } => {}
            Event::CharacterSelect | Event::ClientOpened => {
                *self = Progress {
                    switches: self.switches.saturating_add(1),
                    ..Progress::default()
                };
            }
        }
    }
}

/// Follows `Client.txt` and keeps the current [`Progress`].
#[derive(Debug)]
pub struct LogWatcher {
    tailer: Tailer,
    progress: Progress,
}

impl LogWatcher {
    pub fn new(path: impl Into<PathBuf>, options: TailOptions) -> Self {
        Self {
            tailer: Tailer::new(path, options),
            progress: Progress::default(),
        }
    }

    /// Events in the lines appended since the last poll (on the first poll, in the
    /// backfill), already applied to [`progress`](Self::progress). `Ok(None)` while the
    /// file does not exist.
    pub fn poll(&mut self) -> std::io::Result<Option<Vec<Event>>> {
        let Some(lines) = self.tailer.poll()? else {
            return Ok(None);
        };
        let mut events = Vec::new();
        for line in &lines {
            let Some(event) = parse_line(line) else {
                continue;
            };
            self.progress.apply(&event);
            if matches!(event, Event::CharacterSelect | Event::ClientOpened) {
                let at = crate::parse::time_stamp(line);
                self.progress.login_at = (!at.is_empty()).then_some(at);
            }
            events.push(event);
        }
        Ok(Some(events))
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }
}

/// State of a [`spawn`]ed watcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "message", rename_all = "snake_case")]
pub enum WatchStatus {
    Reading,
    /// The file does not exist (game not installed there, or never started).
    FileMissing,
    /// The file exists but could not be read; the message is the OS error.
    Error(String),
}

/// What a [`spawn`]ed watcher reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub path: PathBuf,
    pub status: WatchStatus,
    pub progress: Progress,
}

/// The longest a watcher waits between two reads of the file (change `character-profiles`:
/// a new line reaches the app in well under a second even when no change notice comes).
pub const FALLBACK_POLL: Duration = Duration::from_millis(200);

/// How a [`spawn`]ed watcher waits for the file to change between reads. The default
/// ([`Sleep`]) just waits; the app plugs in an OS change notice (on Windows, a directory
/// change notification on the log's folder) that returns as soon as the folder changes.
/// Either way each read only reads what was appended since the last one.
pub trait Waiter: Send {
    /// Returns when the file may have changed, or after `max` at the latest.
    fn wait(&mut self, max: Duration);
}

/// Waits the whole `max`: plain polling.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sleep;

impl Waiter for Sleep {
    fn wait(&mut self, max: Duration) {
        thread::sleep(max);
    }
}

/// Stops the watcher thread when dropped (at the latest one poll interval later; it does
/// not wait for the thread).
#[derive(Debug)]
pub struct WatchHandle {
    _stop: Sender<()>,
}

/// Polls `path` every `interval` on a new thread and calls `on_change` with a
/// [`Snapshot`] on the first poll and whenever the status or progress changes. Stops when
/// the returned handle is dropped.
pub fn spawn<F>(
    path: PathBuf,
    options: TailOptions,
    interval: Duration,
    on_change: F,
) -> std::io::Result<WatchHandle>
where
    F: FnMut(Snapshot) + Send + 'static,
{
    spawn_with_events(path, options, interval, on_change, |_, _| {})
}

/// Like [`spawn`], and also calls `on_events` with the events of each poll that had any,
/// in log order, and whether they are the first poll's backfill (history, not live).
/// `on_events` runs before the snapshot of the same poll is reported.
pub fn spawn_with_events<F, G>(
    path: PathBuf,
    options: TailOptions,
    interval: Duration,
    on_change: F,
    on_events: G,
) -> std::io::Result<WatchHandle>
where
    F: FnMut(Snapshot) + Send + 'static,
    G: FnMut(&[Event], bool) + Send + 'static,
{
    spawn_with_waiter(
        path,
        options,
        interval,
        Box::new(Sleep),
        on_change,
        on_events,
    )
}

/// Like [`spawn_with_events`], waiting between reads with `waiter` (at most `interval`).
pub fn spawn_with_waiter<F, G>(
    path: PathBuf,
    options: TailOptions,
    interval: Duration,
    mut waiter: Box<dyn Waiter>,
    mut on_change: F,
    mut on_events: G,
) -> std::io::Result<WatchHandle>
where
    F: FnMut(Snapshot) + Send + 'static,
    G: FnMut(&[Event], bool) + Send + 'static,
{
    let (stop, stopped) = mpsc::channel::<()>();
    thread::Builder::new()
        .name("log_watcher".into())
        .spawn(move || {
            let mut watcher = LogWatcher::new(path.clone(), options);
            let mut last: Option<Snapshot> = None;
            let mut first = true;
            loop {
                let status = match watcher.poll() {
                    Ok(Some(events)) => {
                        if !events.is_empty() {
                            on_events(&events, first);
                        }
                        first = false;
                        WatchStatus::Reading
                    }
                    Ok(None) => WatchStatus::FileMissing,
                    Err(e) => WatchStatus::Error(e.to_string()),
                };
                let snapshot = Snapshot {
                    path: path.clone(),
                    status,
                    progress: watcher.progress().clone(),
                };
                if last.as_ref() != Some(&snapshot) {
                    on_change(snapshot.clone());
                    last = Some(snapshot);
                }
                waiter.wait(interval);
                match stopped.try_recv() {
                    Err(TryRecvError::Empty) => {}
                    // Handle dropped.
                    _ => break,
                }
            }
        })?;
    Ok(WatchHandle { _stop: stop })
}
