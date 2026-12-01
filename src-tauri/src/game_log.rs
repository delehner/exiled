//! Game log (`Client.txt`) watcher, only while the player has it on in the settings.
//!
//! Policy (CLAUDE.md, `docs/research/policies-and-data-sources.md` section 1): off by
//! default; the settings say what is read. `log_watcher` opens the file read-only with
//! shared access and never locks or writes it; nothing here sends input to the game. The
//! overlay only shows what the log already shows the player (level, zone, area level).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::settings::Settings;

/// Event the overlay listens to; the payload is a [`LogStatus`].
pub const EVENT: &str = "log-status";
const POLL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LogStatus {
    Off,
    /// On, but no path set and no default location has `Client.txt`.
    NotFound,
    /// On; the snapshot says whether the file is being read and what it showed.
    Watching(log_watcher::Snapshot),
}

#[derive(Default)]
pub struct GameLog {
    inner: Mutex<Inner>,
    /// Bumped on each (re)start, so a stopped watcher's last report is ignored.
    generation: AtomicU64,
}

struct Inner {
    handle: Option<log_watcher::WatchHandle>,
    /// What the watcher reported, without the player's hand-set character.
    status: LogStatus,
    manual: Option<Manual>,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            handle: None,
            status: LogStatus::Off,
            manual: None,
        }
    }
}

/// The class and level the player set by hand because the log does not know the character
/// (after a login or the character select screen it never names the one picked). Valid
/// only for the login it was set in (`switches`) and only while the log has no character.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Manual {
    class: Option<String>,
    level: Option<u32>,
    switches: u32,
}

/// `status` with the hand-set character on top when it still applies. The log wins as soon
/// as it names a character (a level-up line), and a new login drops the manual one.
fn with_manual(status: &LogStatus, manual: Option<&Manual>) -> LogStatus {
    let (LogStatus::Watching(snapshot), Some(m)) = (status, manual) else {
        return status.clone();
    };
    let p = &snapshot.progress;
    if p.character.is_some() || p.switches != m.switches {
        return status.clone();
    }
    let mut snapshot = snapshot.clone();
    snapshot.progress.class = m.class.clone().or(snapshot.progress.class);
    snapshot.progress.level = m.level.or(snapshot.progress.level);
    snapshot.progress.manual = true;
    LogStatus::Watching(snapshot)
}

/// Checks what the picker sent: a class or ascendancy as the log writes them (words of
/// letters joined by single spaces) and a level from 1 to 100. Empty class and no level
/// mean "clear".
fn validate_manual(
    class: Option<String>,
    level: Option<u32>,
) -> Result<(Option<String>, Option<u32>), String> {
    let class = class.map(|c| c.trim().to_owned()).filter(|c| !c.is_empty());
    if let Some(c) = &class {
        let words_ok = c
            .split(' ')
            .all(|w| !w.is_empty() && w.chars().all(char::is_alphabetic));
        if !words_ok || c.chars().count() > 40 {
            return Err("invalid class".into());
        }
    }
    if level.is_some_and(|l| !(1..=100).contains(&l)) {
        return Err("invalid level".into());
    }
    Ok((class, level))
}

impl GameLog {
    pub fn status(&self) -> LogStatus {
        let inner = self.lock();
        with_manual(&inner.status, inner.manual.as_ref())
    }

    /// Sets the class and level by hand, for the character the log does not know. Both
    /// `None` clears it. Only while the log is being watched.
    pub fn set_character(
        &self,
        app: &AppHandle,
        class: Option<String>,
        level: Option<u32>,
    ) -> Result<(), String> {
        let (class, level) = validate_manual(class, level)?;
        let mut inner = self.lock();
        let LogStatus::Watching(snapshot) = &inner.status else {
            return Err("the game log is not on".into());
        };
        let switches = snapshot.progress.switches;
        inner.manual = (class.is_some() || level.is_some()).then_some(Manual {
            class,
            level,
            switches,
        });
        let _ = app.emit(EVENT, with_manual(&inner.status, inner.manual.as_ref()));
        Ok(())
    }

    /// Stops the current watcher and starts one for `settings` when the log is on. Looks
    /// for the default locations on disk when no path is set, so call it off the async
    /// runtime.
    pub fn apply(self: &Arc<Self>, app: &AppHandle, settings: &Settings) {
        let path = if settings.log_enabled {
            settings
                .log_path
                .as_ref()
                .map(PathBuf::from)
                .or_else(log_watcher::discover)
        } else {
            None
        };

        let mut inner = self.lock();
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        // Dropping the handle stops the old thread. Nobody is known in the new session: the
        // live passive tree starts over from the log, before the new watcher reports.
        inner.handle = None;
        crate::passives::on_log_restart(app);
        crate::active_guide::on_log_restart(app);
        inner.manual = None;
        inner.status = match (settings.log_enabled, path) {
            (false, _) => LogStatus::Off,
            (true, None) => LogStatus::NotFound,
            (true, Some(path)) => {
                let weak = Arc::downgrade(self);
                let reporter = app.clone();
                let (events_log, events_app) = (weak.clone(), app.clone());
                match log_watcher::spawn_with_events(
                    path.clone(),
                    log_watcher::TailOptions::default(),
                    POLL,
                    move |snapshot| report(&weak, &reporter, generation, snapshot),
                    move |events, backfill| {
                        report_events(&events_log, &events_app, generation, events, backfill);
                    },
                ) {
                    Ok(handle) => inner.handle = Some(handle),
                    Err(e) => log::warn!("could not start the game log watcher: {e}"),
                }
                LogStatus::Watching(log_watcher::Snapshot {
                    path,
                    status: log_watcher::WatchStatus::FileMissing,
                    progress: log_watcher::Progress::default(),
                })
            }
        };
        let _ = app.emit(EVENT, inner.status.clone());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Passes the log's events to the live passive tree, unless the watcher was replaced.
fn report_events(
    log: &Weak<GameLog>,
    app: &AppHandle,
    generation: u64,
    events: &[log_watcher::Event],
    backfill: bool,
) {
    let Some(log) = log.upgrade() else {
        return;
    };
    if log.generation.load(Ordering::SeqCst) != generation {
        return;
    }
    drop(log);
    crate::passives::on_events(app, events, backfill);
    crate::telemetry::on_log_events(app, events, backfill);
    crate::active_guide::on_events(app, events, backfill);
}

fn report(log: &Weak<GameLog>, app: &AppHandle, generation: u64, snapshot: log_watcher::Snapshot) {
    let Some(log) = log.upgrade() else {
        return;
    };
    let mut inner = log.lock();
    if log.generation.load(Ordering::SeqCst) != generation {
        return;
    }
    if let log_watcher::WatchStatus::Error(e) = &snapshot.status {
        log::warn!("game log unreadable: {e}");
    }
    let progress = snapshot.progress.clone();
    inner.status = LogStatus::Watching(snapshot);
    // Under the lock, so a restart's status is never overtaken by an older report.
    let _ = app.emit(EVENT, with_manual(&inner.status, inner.manual.as_ref()));
    drop(inner);
    // Not under the lock: it reads the log status itself.
    crate::gear::on_log_progress(app, &progress);
    crate::telemetry::on_log_progress(app, &progress);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watching(character: Option<&str>, switches: u32) -> LogStatus {
        LogStatus::Watching(log_watcher::Snapshot {
            path: PathBuf::from("Client.txt"),
            status: log_watcher::WatchStatus::Reading,
            progress: log_watcher::Progress {
                character: character.map(Into::into),
                class: character.map(|_| "Monk".into()),
                level: character.map(|_| 5),
                switches,
                ..log_watcher::Progress::default()
            },
        })
    }

    fn progress(status: &LogStatus) -> &log_watcher::Progress {
        match status {
            LogStatus::Watching(s) => &s.progress,
            other => panic!("not watching: {other:?}"),
        }
    }

    fn manual(switches: u32) -> Manual {
        Manual {
            class: Some("Witch Hunter".into()),
            level: Some(96),
            switches,
        }
    }

    #[test]
    fn manual_character_fills_in_what_the_log_does_not_know() {
        let merged = with_manual(&watching(None, 2), Some(&manual(2)));
        let p = progress(&merged);
        assert_eq!(p.class.as_deref(), Some("Witch Hunter"));
        assert_eq!(p.level, Some(96));
        assert!(p.manual);
    }

    #[test]
    fn the_log_replaces_the_manual_character_as_soon_as_it_knows() {
        let merged = with_manual(&watching(Some("Test_Char"), 2), Some(&manual(2)));
        let p = progress(&merged);
        assert_eq!(p.class.as_deref(), Some("Monk"));
        assert_eq!(p.level, Some(5));
        assert!(!p.manual);
    }

    #[test]
    fn a_new_login_drops_the_manual_character() {
        let merged = with_manual(&watching(None, 3), Some(&manual(2)));
        let p = progress(&merged);
        assert_eq!((p.class.as_deref(), p.level, p.manual), (None, None, false));
    }

    #[test]
    fn picker_input_is_validated() {
        assert_eq!(
            validate_manual(Some("  Witch Hunter ".into()), Some(96)),
            Ok((Some("Witch Hunter".into()), Some(96)))
        );
        assert_eq!(validate_manual(Some("  ".into()), None), Ok((None, None)));
        for class in ["Witch  Hunter", "Mage2", "Bad\nName", &"x".repeat(41)] {
            assert!(
                validate_manual(Some(class.into()), None).is_err(),
                "{class:?}"
            );
        }
        for level in [0, 101] {
            assert!(validate_manual(None, Some(level)).is_err(), "{level}");
        }
    }
}
