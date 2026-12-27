//! Installs the file logger (`crates/file_log`) at startup and opens the log folder from
//! the tray.
//!
//! The log is `exiled.log` in the app log dir (`%LOCALAPPDATA%\com.delehner.exiled\logs`
//! on Windows), capped at 1 MiB, with one rotated file (`exiled.log.1`). Level `Info` by
//! default; `EXILED_LOG=debug` (or `warn`, `error`, `trace`, `off`) changes it for our
//! crates. Never log clipboard text that is not an item, nor tokens or keys.
//!
//! A crash (panic) leaves one `ERROR panic:` line with the app version, the Windows
//! version, the thread, the source location and the message with quoted text removed.

use std::path::Path;
use std::process::Command;

use tauri::{AppHandle, Manager, Runtime};

const FILE: &str = "exiled.log";
/// Crates whose records follow the configured level; the rest is capped at `Warn`.
const OWN_TARGETS: [&str; 3] = ["exiled_lib", "pricing", "item_parser"];

/// Installs the logger and the panic hook. Without a log dir or file the app still runs;
/// the reason goes to stderr (invisible in release, useful in `tauri dev`).
pub fn init<R: Runtime>(app: &AppHandle<R>) {
    let dir = match app.path().app_log_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("exiled: no app log dir, logging disabled: {e}");
            return;
        }
    };
    let level = file_log::level_from_env(std::env::var(file_log::LEVEL_ENV).ok().as_deref());
    let config = file_log::Config {
        dir,
        file_name: FILE.into(),
        max_bytes: file_log::DEFAULT_MAX_BYTES,
        level,
        own_targets: OWN_TARGETS.iter().map(|t| (*t).to_string()).collect(),
    };
    match file_log::init(config) {
        // The full path holds the Windows user name; never log it.
        Ok(_) => {
            // App and OS version on the crash line itself: the startup line may have
            // rotated out by the time a crash happens.
            let context = format!(
                "exiled {} on {}",
                app.package_info().version,
                file_log::os_description()
            );
            log::info!(
                "{context} started, log level {level}, build {}",
                env!("EXILED_BUILD")
            );
            file_log::install_panic_hook(context);
        }
        Err(e) => eprintln!("exiled: could not start the file logger: {e}"),
    }
}

/// Opens the log folder in the system file manager. Creates it first, so the click works
/// even if nothing was logged yet.
pub fn open_folder<R: Runtime>(app: &AppHandle<R>) {
    let dir = match app.path().app_log_dir() {
        Ok(dir) => dir,
        Err(e) => {
            log::warn!("no app log dir to open: {e}");
            return;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("could not create the log folder: {e}");
        return;
    }
    // Not waited on: explorer.exe returns 1 even when it opened the folder.
    if let Err(e) = file_manager(&dir).spawn() {
        log::warn!("could not open the log folder: {e}");
    }
}

fn file_manager(dir: &Path) -> Command {
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    let mut command = Command::new(program);
    command.arg(dir);
    command
}
