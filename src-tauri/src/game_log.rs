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
    status: LogStatus,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            handle: None,
            status: LogStatus::Off,
        }
    }
}

impl GameLog {
    pub fn status(&self) -> LogStatus {
        self.lock().status.clone()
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
        // Dropping the handle stops the old thread.
        inner.handle = None;
        inner.status = match (settings.log_enabled, path) {
            (false, _) => LogStatus::Off,
            (true, None) => LogStatus::NotFound,
            (true, Some(path)) => {
                let weak = Arc::downgrade(self);
                let reporter = app.clone();
                match log_watcher::spawn(
                    path.clone(),
                    log_watcher::TailOptions::default(),
                    POLL,
                    move |snapshot| report(&weak, &reporter, generation, snapshot),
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
    inner.status = LogStatus::Watching(snapshot);
    // Under the lock, so a restart's status is never overtaken by an older report.
    let _ = app.emit(EVENT, inner.status.clone());
}
