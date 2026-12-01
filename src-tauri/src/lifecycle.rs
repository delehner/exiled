//! The overlay follows Path of Exile 2 (change `overlay-follows-game`).
//!
//! The app starts with Windows in the background (the "start with Windows" entry passes
//! `--background`; **Start with Windows** setting, on by default) and sits in the tray. A
//! thread looks for the game window every [`POLL_INTERVAL`] (a few window lookups, no game
//! input, no memory read): when the game appears, the launcher shows (when it is on) and
//! the hotkeys are armed, without taking focus from the game; when it is gone, the overlay
//! and the launcher hide and the hotkeys are released, so F2, F3 and the others belong to
//! the other apps again. The tray stays, with Settings and Check for updates, and says the
//! app is waiting for the game. The rules (when the game counts as started or closed, the
//! autostart entry) are in `domain::lifecycle`, tested in CI.
//!
//! Only one exiled runs per Windows session: a second start (the Start menu while the
//! autostarted one runs) exits at once ([`claim_single_instance`]).
//!
//! Outside Windows there is no game to look for: the hotkeys arm and the launcher shows at
//! start, as before.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use domain::lifecycle::{Change, GameWatch, POLL_INTERVAL};
use tauri::{AppHandle, Manager, Runtime};

use crate::settings::Settings;
use crate::{OVERLAY, State, hotkeys, overlay};

/// Whether Path of Exile 2 is running, as the watch last saw it. Managed by Tauri.
#[derive(Default)]
pub struct Lifecycle {
    in_game: AtomicBool,
}

/// The game is running (always true before the lifecycle is managed, so nothing is hidden
/// by mistake).
pub fn in_game<R: Runtime, M: Manager<R>>(app: &M) -> bool {
    app.try_state::<Lifecycle>()
        .is_none_or(|l| l.in_game.load(Ordering::SeqCst))
}

/// Starts watching for the game on its own thread. The first look runs at once, so a
/// start with the game already open arms the hotkeys right away. `background`: started
/// by Windows (`--background`), only for the log.
pub fn start(app: &AppHandle, background: bool) {
    log::info!(
        "started {}; looking for Path of Exile 2",
        if background {
            "with Windows (background)"
        } else {
            "by the player"
        }
    );
    let watcher = app.clone();
    let spawned = std::thread::Builder::new()
        .name("game-watch".into())
        .spawn(move || watch(&watcher));
    if let Err(e) = spawned {
        // Without the watch the overlay still has to work: as if the game were running.
        log::warn!("could not start the game watch, arming the hotkeys now: {e}");
        started(app);
    }
}

fn watch(app: &AppHandle) {
    if let Some(state) = app.try_state::<Arc<State>>() {
        apply_autostart(state.settings().start_with_windows);
    }
    let mut watch = GameWatch::new();
    loop {
        match watch.observe(game_running()) {
            Some(Change::Started) => started(app),
            Some(Change::Exited) => exited(app),
            None => {}
        }
        if !cfg!(windows) {
            // Nothing to look for: armed once, for good.
            return;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// The game appeared: hotkeys armed, launcher shown (no focus taken).
fn started(app: &AppHandle) {
    log::info!("Path of Exile 2 is running: arming the hotkeys and showing the launcher");
    set_in_game(app, true);
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    app.state::<hotkeys::Registry>().set_armed(true);
    // Reads the saved hotkeys under the registry's lock (a save meanwhile is never undone);
    // while the settings record a key, they register when the recording ends.
    crate::apply_hotkeys(app);
    overlay::apply_launcher(app, &state.settings());
    // The league list may have changed while the game was closed.
    crate::league::on_game_start(state.inner().clone());
    crate::inventory::apply(app);
    crate::active_guide::set_in_game(app, true);
}

/// The game is gone: hotkeys released, overlay and launcher hidden; the tray stays.
fn exited(app: &AppHandle) {
    log::info!("Path of Exile 2 closed: releasing the hotkeys and hiding the overlay");
    set_in_game(app, false);
    if app.try_state::<Arc<State>>().is_none() {
        return;
    }
    app.state::<hotkeys::Registry>().set_armed(false);
    // While the settings record a key nothing is registered anyway; the end of the
    // recording registers none, as the game is gone.
    crate::apply_hotkeys(app);
    if let Some(window) = app.get_webview_window(OVERLAY)
        && window.is_visible().unwrap_or(false)
        && let Err(e) = overlay::hide(&window)
    {
        log::warn!("could not hide the overlay: {e}");
    }
    if let Some(launcher) = app.get_webview_window(overlay::LAUNCHER)
        && let Err(e) = launcher.hide()
    {
        log::warn!("could not hide the launcher: {e}");
    }
    crate::hud::hide(app);
    crate::inventory::exited(app);
    crate::active_guide::exited(app);
}

fn set_in_game(app: &AppHandle, value: bool) {
    if let Some(lifecycle) = app.try_state::<Lifecycle>() {
        lifecycle.in_game.store(value, Ordering::SeqCst);
    }
}

/// The launcher setting changed: shown or hidden per the settings, but only while the
/// game runs (outside it the launcher stays hidden).
pub fn apply_launcher(app: &AppHandle, settings: &Settings) {
    if in_game(app) {
        overlay::apply_launcher(app, settings);
    }
}

/// Writes or removes the "start with Windows" entry per the setting. Release builds on
/// Windows only: a development build never starts itself with Windows. Touches the
/// registry: call it off the main thread.
pub fn apply_autostart(enabled: bool) {
    if cfg!(debug_assertions) || !cfg!(windows) {
        log::debug!("start with Windows: only in release builds on Windows");
        return;
    }
    #[cfg(windows)]
    if let Err(e) = autostart::apply(enabled) {
        log::warn!("start with Windows: {e}");
    }
    #[cfg(not(windows))]
    let _ = enabled;
}

/// Path of Exile 2 has a window: one with the game's exact title whose class or
/// executable is the game's (`capture::is_game_window`, the same check as the price
/// check's foreground test). Always true outside Windows.
fn game_running() -> bool {
    #[cfg(windows)]
    {
        win::game_window_exists()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Claims the one exiled of this Windows session. `false`: another one runs, so this one
/// must exit. Waits up to [`HANDOVER_WAIT_MS`] for the other one to close first (the restart
/// after an update). Development builds use their own name, so they run next to the
/// installed app. Always `true` outside Windows.
pub fn claim_single_instance() -> bool {
    #[cfg(windows)]
    {
        win::claim_single_instance()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// How long a second start waits for the running one to close before it gives up.
#[cfg_attr(not(windows), allow(dead_code))]
const HANDOVER_WAIT_MS: u32 = 3000;

#[cfg(windows)]
mod win {
    use std::sync::{Mutex, PoisonError};

    use windows_sys::Win32::Foundation::{
        ERROR_ALREADY_EXISTS, GetLastError, HWND, WAIT_ABANDONED, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsWindow,
    };

    use crate::capture::{self, GAME_TITLE};

    /// At most this many top-level windows titled like the game are checked per look.
    const MAX_CANDIDATES: usize = 32;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// The game window the last look found, with its process id, so the next looks only
    /// check that it is still there (no process query every `POLL_INTERVAL`).
    /// Only the game-watch thread uses it.
    static FOUND: Mutex<Option<(usize, u32)>> = Mutex::new(None);

    pub fn game_window_exists() -> bool {
        let mut found = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((hwnd, pid)) = *found
            && still_the_game(hwnd as HWND, pid)
        {
            return true;
        }
        *found = find_game_window().map(|hwnd| (hwnd as usize, process_id(hwnd)));
        found.is_some()
    }

    /// The window found before is still the game's: it exists, belongs to the same process
    /// (a handle can be reused by another window once the first is destroyed) and still
    /// has the game's title.
    fn still_the_game(hwnd: HWND, pid: u32) -> bool {
        // SAFETY: `IsWindow` accepts any value, a stale handle included.
        if unsafe { IsWindow(hwnd) } == 0 || process_id(hwnd) != pid {
            return false;
        }
        let mut title = [0u16; 64];
        // SAFETY: `title` is valid for `title.len()` UTF-16 units and the call writes at
        // most that many, the terminating NUL included; a stale handle returns 0.
        let len = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
        capture::win::utf16(&title, len) == GAME_TITLE
    }

    /// The process that owns `hwnd`; 0 for a stale handle.
    fn process_id(hwnd: HWND) -> u32 {
        let mut pid = 0u32;
        // SAFETY: `hwnd` is a window handle (a stale one makes the call return 0) and `pid`
        // is a valid out pointer.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        pid
    }

    /// A top-level window with the game's exact title whose class is the game's, or,
    /// when the class is another, whose executable is (only then is the process queried).
    fn find_game_window() -> Option<HWND> {
        let title = wide(GAME_TITLE);
        let mut after = std::ptr::null_mut();
        for _ in 0..MAX_CANDIDATES {
            // SAFETY: top-level windows (null parent), after `after` (null or a handle this
            // loop got; a stale one makes the call return null), with `title` a NUL-ended
            // UTF-16 string that outlives the call; a null class matches any class.
            let hwnd = unsafe {
                FindWindowExW(
                    std::ptr::null_mut(),
                    after,
                    std::ptr::null(),
                    title.as_ptr(),
                )
            };
            if hwnd.is_null() {
                return None;
            }
            let mut class = [0u16; 64];
            // SAFETY: `class` is valid for `class.len()` UTF-16 units and the call writes at
            // most that many, the terminating NUL included.
            let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
            let class = capture::win::utf16(&class, len);
            if capture::is_game_window(GAME_TITLE, &class, "") {
                return Some(hwnd);
            }
            // Another class: only the executable can tell.
            let exe = capture::win::exe_name(hwnd).unwrap_or_default();
            if capture::is_game_window(GAME_TITLE, &class, &exe) {
                return Some(hwnd);
            }
            after = hwnd;
        }
        None
    }

    pub fn claim_single_instance() -> bool {
        let name = if cfg!(debug_assertions) {
            r"Local\exiled-overlay-dev"
        } else {
            r"Local\exiled-overlay"
        };
        let name = wide(name);
        // SAFETY: default security, initially owned by this (the main) thread, with `name`
        // a NUL-ended UTF-16 string that outlives the call. The handle is never closed: the
        // mutex lives as long as the process.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
        if mutex.is_null() {
            // Cannot tell: better two than none.
            return true;
        }
        // SAFETY: no arguments; the error of the `CreateMutexW` call just above.
        if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return true;
        }
        // SAFETY: `mutex` is a valid handle we own; waits at most `HANDOVER_WAIT_MS`.
        let waited = unsafe { WaitForSingleObject(mutex, super::HANDOVER_WAIT_MS) };
        // Abandoned: the other one ended without releasing it, which is fine (it is gone).
        waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED
    }
}

/// The "start with Windows" entry: the `exiled` value of the current user's Run key, with
/// the command line `"<exe>" --background`. Tauri's default NSIS uninstaller removes it:
/// its template (tauri-bundler 2.11.0, shipped with `@tauri-apps/cli` 2.13.0) deletes the
/// HKCU Run value named after `productName` on an uninstall, and keeps it on an update.
/// No installer hook is needed while the value is named after the product.
#[cfg(windows)]
mod autostart {
    use domain::lifecycle::{AutostartPlan, autostart_command, autostart_plan};
    use windows_registry::CURRENT_USER;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// `productName` in `tauri.conf.json`: the name the uninstaller deletes.
    const VALUE: &str = "exiled";

    pub fn apply(enabled: bool) -> Result<(), String> {
        let exe =
            std::env::current_exe().map_err(|e| format!("could not find the executable: {e}"))?;
        let exe = exe
            .to_str()
            .ok_or_else(|| "the executable path is not valid Unicode".to_owned())?;
        let wanted = autostart_command(exe);
        let key = CURRENT_USER
            .create(RUN_KEY)
            .map_err(|e| format!("could not open the Run key: {e}"))?;
        // Missing (or not a string): treated as missing.
        let current = key.get_string(VALUE).ok();
        match autostart_plan(enabled, current.as_deref(), &wanted) {
            AutostartPlan::Keep => Ok(()),
            AutostartPlan::Write => {
                key.set_string(VALUE, &wanted)
                    .map_err(|e| format!("could not write the Run entry: {e}"))?;
                log::info!("start with Windows: on");
                Ok(())
            }
            AutostartPlan::Remove => {
                key.remove_value(VALUE)
                    .map_err(|e| format!("could not remove the Run entry: {e}"))?;
                log::info!("start with Windows: off");
                Ok(())
            }
        }
    }
}
