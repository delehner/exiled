//! The periodic resource line of `exiled.log` (`sysmon`): every [`EVERY`] while the game
//! runs, what the app and its WebView2 processes hold (handles, threads, memory, GDI and
//! USER objects, its own TCP sockets, the system's free commit, the visible windows) and
//! how long the main thread took to answer a ping. It is local only: counts and sizes, no
//! name or path, nothing sent anywhere and nothing to telemetry.
//!
//! It exists to show, after a freeze of the whole PC, what was growing. The sampler has a
//! thread of its own and never waits for the main thread past [`WAIT`]: a main thread that
//! stopped answering shows as `main=STUCK <seconds>s` in the line, and the line is synced
//! to the disk (`file_log::DURABLE_TARGET`) because the machine may be powered off next.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::AppHandle;

/// Time between two lines.
const EVERY: Duration = Duration::from_secs(10);
/// How long a sample waits for the main thread's answer before writing the line anyway.
const WAIT: Duration = Duration::from_secs(3);
const STEP: Duration = Duration::from_millis(25);

/// Starts the sampler thread. The line is only written while the game runs.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let ping = Arc::new(sysmon::Ping::default());
    let spawned = std::thread::Builder::new()
        .name("diagnostics".into())
        .spawn(move || {
            loop {
                std::thread::sleep(EVERY);
                if crate::lifecycle::in_game(&app) {
                    sample(&app, &ping);
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("could not start the diagnostics sampler: {e}");
    }
}

fn sample(app: &AppHandle, ping: &Arc<sysmon::Ping>) {
    // One open ping at a time: a stuck main thread is asked once, not every 10 s.
    if ping.begin(Instant::now()) {
        let answer = ping.clone();
        // An event loop that is gone leaves the ping open, and the line says so.
        let _ = app.run_on_main_thread(move || answer.finish(Instant::now()));
        let asked = Instant::now();
        while ping.pending(Instant::now()).is_some() && asked.elapsed() < WAIT {
            std::thread::sleep(STEP);
        }
    }
    let main = ping.label(Instant::now());
    log::info!(target: file_log::DURABLE_TARGET, "diag: {}", sysmon::line(&sysmon::collect(), &main));
}
