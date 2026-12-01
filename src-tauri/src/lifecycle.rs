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
//!
//! The windows also follow the game's minimize (change `overlay-follows-minimize`): when the
//! player minimizes Path of Exile 2, the overlay, the launcher and the mini HUD that were on
//! screen hide, and when the game is restored exactly those come back, without taking the
//! focus. A minimized game still has its window (and its title), so the game watch alone
//! keeps it "running": the minimize is seen by a passive WinEvent hook on the game's process
//! (`EVENT_SYSTEM_MINIMIZESTART`/`MINIMIZEEND`, out of context, no input, the game window
//! never touched) and, as a fallback, by each look of the watch (`IsIconic`). Hotkeys
//! pressed while the game is minimized are ignored. Which windows come back is
//! `domain::lifecycle::MinimizeWatch`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use domain::lifecycle::{Change, GameWatch, Minimize, MinimizeWatch, POLL_INTERVAL, Windows};
use tauri::{AppHandle, Manager, Runtime};

use crate::settings::Settings;
use crate::{OVERLAY, State, hotkeys, overlay};

/// Whether Path of Exile 2 is running, as the watch last saw it. Managed by Tauri.
#[derive(Default)]
pub struct Lifecycle {
    in_game: AtomicBool,
    /// The game window is minimized: no exiled window shows (read from any thread).
    minimized: AtomicBool,
    /// The player closed the overlay while the game was minimized.
    overlay_closed: AtomicBool,
    /// What hid at the minimize. Only taken off the main thread ([`sync_minimized`]): it is
    /// held across window calls, which wait for the main thread.
    watch: Mutex<MinimizeWatch>,
}

/// The game is running (always true before the lifecycle is managed, so nothing is hidden
/// by mistake).
pub fn in_game<R: Runtime, M: Manager<R>>(app: &M) -> bool {
    app.try_state::<Lifecycle>()
        .is_none_or(|l| l.in_game.load(Ordering::SeqCst))
}

/// The game window is minimized (false before the lifecycle is managed).
pub fn game_minimized<R: Runtime, M: Manager<R>>(app: &M) -> bool {
    app.try_state::<Lifecycle>()
        .is_some_and(|l| l.minimized.load(Ordering::SeqCst))
}

/// exiled's windows may be on screen: the game runs and is not minimized. Every window
/// that shows by itself (the mini HUD) checks this; the game watch checks [`in_game`].
pub fn shown<R: Runtime, M: Manager<R>>(app: &M) -> bool {
    in_game(app) && !game_minimized(app)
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
        // A restarted game (another process) gets its own minimize hook.
        #[cfg(windows)]
        if in_game(app) {
            win::rearm_minimize(app);
        }
        // The fallback of the minimize hook: a look at the game window's state.
        sync_minimized(app);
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
    #[cfg(windows)]
    win::hook_minimize(app);
}

/// The game is gone: hotkeys released, overlay and launcher hidden; the tray stays.
fn exited(app: &AppHandle) {
    log::info!("Path of Exile 2 closed: releasing the hotkeys and hiding the overlay");
    set_in_game(app, false);
    #[cfg(windows)]
    win::unhook_minimize();
    forget_minimize(app);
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

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game is gone: a minimize in progress is forgotten (its windows were hidden by
/// [`exited`] anyway).
fn forget_minimize(app: &AppHandle) {
    if let Some(lifecycle) = app.try_state::<Lifecycle>() {
        lock(&lifecycle.watch).reset();
        lifecycle.minimized.store(false, Ordering::SeqCst);
        lifecycle.overlay_closed.store(false, Ordering::SeqCst);
    }
}

/// Looks whether the game window is minimized now and, on a change, hides what is on
/// screen or brings back what hid. Called by the minimize hook and by every look of the
/// game watch (a repeat does nothing); never on the main thread (it waits for it). A look
/// that does not find the game window (closed from the taskbar while minimized) changes
/// nothing: the windows stay hidden until the game watch calls the game closed.
pub(crate) fn sync_minimized(app: &AppHandle) {
    let Some(lifecycle) = app.try_state::<Lifecycle>() else {
        return;
    };
    let mut watch = lock(&lifecycle.watch);
    let look = if in_game(app) { game_iconic() } else { None };
    if look.is_none_or(|minimized| minimized == watch.minimized()) {
        return;
    }
    if look == Some(true) {
        // First, so nothing shows by itself from now on.
        lifecycle.minimized.store(true, Ordering::SeqCst);
        lifecycle.overlay_closed.store(false, Ordering::SeqCst);
        let showing = on_screen(app);
        if let Some(Minimize::Hide(hide)) = watch.observe(look, showing, Windows::default()) {
            log::info!("Path of Exile 2 minimized: hiding {}", names(hide));
            hide_windows(app, hide);
        }
    } else {
        let wanted = Windows {
            // Closed by the player while the game was minimized (tray, close button).
            overlay: !lifecycle.overlay_closed.swap(false, Ordering::SeqCst),
            launcher: app
                .try_state::<Arc<State>>()
                .is_some_and(|s| s.settings().launcher_enabled),
            hud: crate::hud::resumable(app),
        };
        let restored = watch.observe(look, Windows::default(), wanted);
        lifecycle.minimized.store(false, Ordering::SeqCst);
        if let Some(Minimize::Restore(back)) = restored {
            log::info!("Path of Exile 2 restored: showing {}", names(back));
            restore(app, back);
        }
        // A guide prompt that waited while the game was minimized may show now.
        crate::active_guide::hud_free(app);
    }
}

/// The exiled windows on screen now; the HUD's window is hidden on the way, keeping its
/// view for the restore (`hud::suspend`).
fn on_screen(app: &AppHandle) -> Windows {
    let visible = |label: &str| {
        app.get_webview_window(label)
            .is_some_and(|w| w.is_visible().unwrap_or(false))
    };
    Windows {
        overlay: visible(OVERLAY),
        launcher: visible(overlay::LAUNCHER),
        hud: crate::hud::suspend(app),
    }
}

/// Hides the overlay and the launcher in `hide` (the HUD is hidden by [`on_screen`]). A
/// plain hide: the overlay's state (a gear capture, the view) stays.
fn hide_windows(app: &AppHandle, hide: Windows) {
    for (label, on) in [(OVERLAY, hide.overlay), (overlay::LAUNCHER, hide.launcher)] {
        if on
            && let Some(w) = app.get_webview_window(label)
            && let Err(e) = w.hide()
        {
            log::warn!("could not hide the {label} window: {e}");
        }
    }
}

/// After a hotkey's action (on the main thread): if the game was minimized meanwhile (its
/// check ran just before the minimize), what the action showed hides too, on a thread of
/// its own (the watch's lock is never taken on the main thread).
pub fn after_hotkey(app: &AppHandle) {
    if !game_minimized(app) {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("minimize-late".into())
        .spawn(move || hide_late(&app));
    if let Err(e) = spawned {
        log::warn!("could not hide a window shown while minimizing: {e}");
    }
}

fn hide_late(app: &AppHandle) {
    let Some(lifecycle) = app.try_state::<Lifecycle>() else {
        return;
    };
    let mut watch = lock(&lifecycle.watch);
    if !watch.minimized() {
        return;
    }
    let hide = watch.also_hide(on_screen(app));
    if hide.any() {
        log::info!("Path of Exile 2 minimized: also hiding {}", names(hide));
        hide_windows(app, hide);
    }
}

/// The overlay was closed (`overlay::hide`): while the game is minimized, the restore
/// leaves it closed.
pub fn overlay_closed<R: Runtime, M: Manager<R>>(app: &M) {
    if let Some(lifecycle) = app.try_state::<Lifecycle>()
        && lifecycle.minimized.load(Ordering::SeqCst)
    {
        lifecycle.overlay_closed.store(true, Ordering::SeqCst);
    }
}

/// The windows in a log line.
fn names(windows: Windows) -> String {
    if !windows.any() {
        return "nothing".into();
    }
    [
        (windows.overlay, "overlay"),
        (windows.launcher, "launcher"),
        (windows.hud, "mini HUD"),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .map(|(_, name)| *name)
    .collect::<Vec<_>>()
    .join(", ")
}

/// Shows `back` again where it was, never taking the focus from the game: the launcher and
/// the HUD are not focusable; the overlay is made not focusable for its show (a plain show
/// of a focusable window activates it) and focusable again right after.
fn restore(app: &AppHandle, back: Windows) {
    if back.launcher
        && let Some(state) = app.try_state::<Arc<State>>()
    {
        overlay::apply_launcher(app, &state.settings());
    }
    if back.overlay
        && let Some(w) = app.get_webview_window(OVERLAY)
    {
        let _ = w.set_focusable(false);
        if let Err(e) = w.show() {
            log::warn!("could not show the overlay again: {e}");
        }
        let _ = w.set_focusable(true);
    }
    if back.hud {
        crate::hud::resume(app);
    }
}

/// The launcher setting changed: shown or hidden per the settings, but only while the
/// game runs (outside it the launcher stays hidden).
pub fn apply_launcher(app: &AppHandle, settings: &Settings) {
    // While the game is minimized the restore shows it per the setting.
    if shown(app) {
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

/// Whether the game window the watch found is minimized; `None` when it is gone. Never
/// minimized outside Windows.
fn game_iconic() -> Option<bool> {
    #[cfg(windows)]
    {
        win::game_window_minimized()
    }
    #[cfg(not(windows))]
    {
        Some(false)
    }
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

    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};
    use windows_sys::Win32::Foundation::{
        ERROR_ALREADY_EXISTS, GetLastError, HWND, WAIT_ABANDONED, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

    use tauri::AppHandle;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CHILDID_SELF, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, FindWindowExW,
        GetClassNameW, GetMessageW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
        MSG, OBJID_WINDOW, PostThreadMessageW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
        WM_QUIT,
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

    /// The game window found by the last look, if any.
    fn found() -> Option<(usize, u32)> {
        *FOUND.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the game window the watch found is minimized; `None` when there is none or
    /// it is gone (destroyed since the last look). Reads its state only (`IsIconic`).
    pub fn game_window_minimized() -> Option<bool> {
        let (hwnd, _) = found()?;
        let hwnd = hwnd as HWND;
        // SAFETY: `IsWindow` and `IsIconic` accept any value, a stale handle included.
        if unsafe { IsWindow(hwnd) } == 0 {
            return None;
        }
        // SAFETY: as above.
        Some(unsafe { IsIconic(hwnd) } != 0)
    }

    /// The process the minimize hook watches (0 = none), so a new game process (a restart
    /// between two looks) gets a new hook.
    static HOOK_PID: AtomicU32 = AtomicU32::new(0);

    /// The hook watches the game process the last look found; a restarted game (another
    /// process) gets a new one. One try per process: a refused hook is not retried, the
    /// poll covers it.
    pub fn rearm_minimize(app: &AppHandle) {
        let Some((_, pid)) = found() else {
            return;
        };
        if HOOK_PID.load(Ordering::SeqCst) != pid {
            unhook_minimize();
            hook_minimize(app);
        }
    }

    /// The minimize hook thread's id while it runs ([`STARTING`] while it starts, 0 = none).
    static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
    const STARTING: u32 = u32::MAX;
    /// The app, for the hook procedure (set by the first hook).
    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// The minimize hook: only the game window's own minimize start and end (the hook is
    /// already limited to the game's process). It only looks; the state is read again by
    /// `sync_minimized`, so an event out of order or a missed one changes nothing.
    unsafe extern "system" fn on_minimize(
        _hook: HWINEVENTHOOK,
        _event: u32,
        hwnd: HWND,
        object: i32,
        child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if object != OBJID_WINDOW || child != CHILDID_SELF as i32 {
            return;
        }
        if found().is_none_or(|(game, _)| game != hwnd as usize) {
            return;
        }
        if let Some(app) = APP.get() {
            super::sync_minimized(app);
        }
    }

    /// Starts the passive minimize hook on the game's process, on a thread of its own with
    /// a message loop (out-of-context WinEvents arrive there). Nothing is injected into the
    /// game and nothing is sent to it. A failure leaves the watch's poll as the fallback.
    pub fn hook_minimize(app: &AppHandle) {
        let Some((_, pid)) = found() else {
            return;
        };
        APP.get_or_init(|| app.clone());
        HOOK_PID.store(pid, Ordering::SeqCst);
        if HOOK_THREAD
            .compare_exchange(0, STARTING, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("game-minimize".into())
            .spawn(move || {
                // SAFETY: an out-of-context WinEvent hook (no DLL, null module) for the
                // game's process only, delivered to this thread's message loop;
                // `on_minimize` lives for the whole program.
                let hook = unsafe {
                    SetWinEventHook(
                        EVENT_SYSTEM_MINIMIZESTART,
                        EVENT_SYSTEM_MINIMIZEEND,
                        std::ptr::null_mut(),
                        Some(on_minimize),
                        pid,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    )
                };
                if hook.is_null() {
                    let _ = HOOK_THREAD.compare_exchange(
                        STARTING,
                        0,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    );
                    log::warn!("could not watch the game's minimize; the poll still does");
                    return;
                }
                // SAFETY: no arguments.
                let id = unsafe { GetCurrentThreadId() };
                if HOOK_THREAD
                    .compare_exchange(STARTING, id, Ordering::SeqCst, Ordering::SeqCst)
                    .is_err()
                {
                    // Stopped while starting.
                    // SAFETY: the hook this thread installed.
                    unsafe { UnhookWinEvent(hook) };
                    return;
                }
                log::info!("watching the game's minimize (passive)");
                // SAFETY: `MSG` is plain data; zeroed is a valid value.
                let mut msg: MSG = unsafe { std::mem::zeroed() };
                // SAFETY: `msg` is a valid out pointer; the loop ends on WM_QUIT (0) or an
                // error (-1).
                while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {}
                // SAFETY: the hook this thread installed.
                unsafe { UnhookWinEvent(hook) };
                log::info!("stopped watching the game's minimize");
            });
        if let Err(e) = spawned {
            HOOK_THREAD.store(0, Ordering::SeqCst);
            log::warn!("could not start the minimize hook thread: {e}");
        }
    }

    /// Stops the minimize hook (the game closed).
    pub fn unhook_minimize() {
        HOOK_PID.store(0, Ordering::SeqCst);
        let thread = HOOK_THREAD.swap(0, Ordering::SeqCst);
        if thread != 0 && thread != STARTING {
            // SAFETY: posts WM_QUIT to the hook thread's queue; a gone thread fails.
            unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
        }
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
