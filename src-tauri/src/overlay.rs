//! The overlay and launcher windows: place, size, UI scale and saving where the player
//! left them.
//!
//! The overlay window is resizable (minimum size in `tauri.conf.json`). The launcher is a
//! tiny always-on-top button with the app icon (`launcher` window, `src/Launcher.svelte`):
//! a click shows or hides the overlay, exactly like the show/hide hotkey, and it pulses
//! when a price check result arrives. It is our own window: a click on it sends nothing to
//! the game. The player can turn it off in the settings (`launcher_enabled`).
//!
//! Both windows' places are saved in `settings.json` (`window`, `launcher_position`) a
//! moment after the player stops moving or resizing them, and restored at startup when
//! they still fit on a monitor. Without a saved place, the launcher sits at the left edge
//! of the primary monitor, a quarter of the way down (below the game's buff bar), and the
//! overlay opens right next to it, shrunk to fit. The UI scale (`ui_scale_pct`) is the
//! overlay's webview zoom, applied on each page load and on save. Nothing here touches
//! click-through or always-on-top.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow,
    WindowEvent,
};

use crate::settings::{self, Settings, WindowGeometry};
use crate::{OVERLAY, State};

/// The launcher button window (`tauri.conf.json`).
pub const LAUNCHER: &str = "launcher";

/// Gaps of the default places, in logical pixels (times the monitor's scale factor).
const EDGE_GAP: f64 = 16.0;
const LAUNCHER_GAP: f64 = 8.0;
/// The launcher's default height on the monitor, as a share of the height from the top:
/// below the buff and debuff icons at the top left of the game.
const LAUNCHER_TOP_SHARE: f64 = 0.25;
/// The default overlay place never takes more than this share of the monitor.
const MAX_HEIGHT_SHARE: f64 = 0.9;
const MAX_WIDTH_SHARE: f64 = 0.5;
/// Height of the strip at the top of a window that must be on a monitor for a saved place
/// to be used, so it can always be grabbed.
const GRAB_STRIP: i32 = 32;
/// Quiet time after the last move or resize before the place is saved.
const SAVE_DELAY: Duration = Duration::from_millis(600);

/// A rectangle in physical pixels (a monitor, or a window).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn contains(&self, x: i32, y: i32) -> bool {
        let (x, y) = (i64::from(x), i64::from(y));
        let (left, top) = (i64::from(self.x), i64::from(self.y));
        x >= left
            && y >= top
            && x < left + i64::from(self.width)
            && y < top + i64::from(self.height)
    }

    fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }
}

/// Whether a saved place can be used: the middle of its top strip is on one of the
/// monitors (a monitor unplugged or moved since then makes it unusable).
pub fn fits_on(geometry: &WindowGeometry, monitors: &[Rect]) -> bool {
    let strip = GRAB_STRIP.min(i32::try_from(geometry.height).unwrap_or(i32::MAX)) / 2;
    let x = geometry
        .x
        .saturating_add(i32::try_from(geometry.width / 2).unwrap_or(i32::MAX));
    let y = geometry.y.saturating_add(strip);
    monitors.iter().any(|m| m.contains(x, y))
}

fn px(logical: f64, scale: f64) -> i64 {
    (logical * scale).round() as i64
}

fn clamp_into(value: i64, low: i64, high: i64) -> i32 {
    value.min(high).max(low) as i32
}

/// The launcher's default place on `monitor`: at the left edge, a quarter of the way down.
pub fn default_launcher_place(monitor: Rect, scale: f64, size: (u32, u32)) -> Rect {
    Rect {
        x: clamp_into(
            i64::from(monitor.x) + px(EDGE_GAP, scale),
            i64::from(monitor.x),
            monitor.right() - i64::from(size.0),
        ),
        y: clamp_into(
            i64::from(monitor.y) + (f64::from(monitor.height) * LAUNCHER_TOP_SHARE) as i64,
            i64::from(monitor.y),
            monitor.bottom() - i64::from(size.1),
        ),
        width: size.0,
        height: size.1,
    }
}

/// The overlay's default place on `monitor` for a window of `size`, next to `launcher`
/// (its right side, top aligned): shrunk to at most 90% of the monitor's height and half
/// its width, and kept inside the monitor with a margin.
pub fn default_overlay_place(monitor: Rect, scale: f64, size: (u32, u32), launcher: Rect) -> Rect {
    let width = size
        .0
        .min((f64::from(monitor.width) * MAX_WIDTH_SHARE) as u32);
    let height = size
        .1
        .min((f64::from(monitor.height) * MAX_HEIGHT_SHARE) as u32);
    let margin = px(EDGE_GAP, scale);
    let x = launcher.right() + px(LAUNCHER_GAP, scale);
    let y = i64::from(launcher.y);
    Rect {
        x: clamp_into(
            x,
            i64::from(monitor.x),
            monitor.right() - i64::from(width) - margin,
        ),
        y: clamp_into(
            y,
            i64::from(monitor.y),
            monitor.bottom() - i64::from(height) - margin,
        ),
        width,
        height,
    }
}

fn monitor_rect(monitor: &tauri::Monitor) -> Rect {
    let (pos, size) = (monitor.position(), monitor.size());
    Rect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    }
}

fn monitors<R: Runtime>(window: &WebviewWindow<R>) -> Vec<Rect> {
    window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(monitor_rect)
        .collect()
}

fn window_rect<R: Runtime>(window: &WebviewWindow<R>) -> Option<Rect> {
    let (pos, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
    Some(Rect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}

/// The primary monitor (where the game usually runs), else the window's own.
fn main_monitor<R: Runtime>(window: &WebviewWindow<R>) -> Option<tauri::Monitor> {
    window
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten())
}

/// A window that can be moved and resized (the real window, or a fake in tests).
trait Placeable {
    fn move_to(&self, x: i32, y: i32);
    fn resize_to(&self, width: u32, height: u32);
}

impl<R: Runtime> Placeable for WebviewWindow<R> {
    fn move_to(&self, x: i32, y: i32) {
        let _ = self.set_position(PhysicalPosition::new(x, y));
    }

    fn resize_to(&self, width: u32, height: u32) {
        let _ = self.set_size(PhysicalSize::new(width, height));
    }
}

/// Moves first, then sizes: moving onto a monitor with another scale factor makes Windows
/// rescale the window, so a size set before the move would grow (or shrink) with it, and
/// a saved place would drift a little more on every start.
fn place(window: &impl Placeable, rect: Rect) {
    window.move_to(rect.x, rect.y);
    window.resize_to(rect.width, rect.height);
}

/// Puts the overlay at its saved place when it still fits on a monitor. Returns whether
/// it did; otherwise the first [`show`] uses the default place.
pub fn restore<R: Runtime>(window: &WebviewWindow<R>, saved: Option<WindowGeometry>) -> bool {
    let Some(geometry) = saved else {
        return false;
    };
    if !fits_on(&geometry, &monitors(window)) {
        log::info!("saved overlay place is off screen; using the default place");
        return false;
    }
    place(
        window,
        Rect {
            x: geometry.x,
            y: geometry.y,
            width: geometry.width,
            height: geometry.height,
        },
    );
    true
}

/// Where the launcher is (when shown) or would be by default: the overlay's anchor.
fn launcher_anchor(app: &AppHandle, monitor: &tauri::Monitor) -> Rect {
    let launcher = app.get_webview_window(LAUNCHER);
    if let Some(launcher) = &launcher
        && launcher.is_visible().unwrap_or(false)
        && let Some(rect) = window_rect(launcher)
    {
        return rect;
    }
    let size = launcher
        .and_then(|l| l.outer_size().ok())
        .map(|s| (s.width, s.height))
        .unwrap_or((0, 0));
    default_launcher_place(monitor_rect(monitor), monitor.scale_factor(), size)
}

/// Shows the overlay, next to the launcher the first time when no saved place was
/// restored; after that it stays where the player left it. Never takes focus.
pub fn show(window: &WebviewWindow, state: &State) {
    if !state.overlay_placed.swap(true, Ordering::SeqCst) {
        let app = window.app_handle();
        let launcher_monitor = app
            .get_webview_window(LAUNCHER)
            .filter(|l| l.is_visible().unwrap_or(false))
            .and_then(|l| l.current_monitor().ok().flatten());
        let monitor = launcher_monitor.or_else(|| main_monitor(window));
        if let (Some(monitor), Ok(size)) = (monitor, window.outer_size()) {
            let rect = default_overlay_place(
                monitor_rect(&monitor),
                monitor.scale_factor(),
                (size.width, size.height),
                launcher_anchor(app, &monitor),
            );
            place(window, rect);
        }
    }
    if let Err(e) = show_without_focus(window) {
        log::warn!("could not show the overlay: {e}");
    }
    // The badge, the guide window and the question give way to the overlay (they would sit
    // on top of it and take its clicks); the toasts and the inventory icons stay (change
    // `independent-overlay-windows`).
    crate::hud::overlay_opened(window.app_handle());
    let _ = window.emit_to(LAUNCHER, "overlay-visible", true);
}

/// Shows the overlay without activating it, so the game keeps the focus: a plain show of a
/// focusable window activates it, so it is made not focusable (`WS_EX_NOACTIVATE`) for the
/// show and given its previous state back right after: focusable again, unless it was not
/// focusable before (a guided gear capture keeps it so, `gear::set_hud`, and a click on
/// Skip or Back must not take the game's focus, R-POL-007). Only the player's own click
/// inside a focusable overlay then gives it the focus. Used by every show the player did not
/// start by clicking the overlay (a hotkey, a click on the mini HUD or an inventory icon,
/// the game's restore).
pub fn show_without_focus<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
    let focusable = is_focusable(window);
    let _ = window.set_focusable(false);
    let shown = window.show();
    if focusable {
        let _ = window.set_focusable(true);
    }
    shown
}

/// Whether the window may take the focus now (no `WS_EX_NOACTIVATE`, which is what
/// `set_focusable(false)` sets); `true` where that cannot be read.
fn is_focusable<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_NOACTIVATE,
        };
        // SAFETY: `hwnd` is this window's handle; a stale one makes the call return 0.
        let style = unsafe { GetWindowLongPtrW(hwnd.0 as _, GWL_EXSTYLE) };
        return (style as u32) & WS_EX_NOACTIVATE == 0;
    }
    #[cfg(not(windows))]
    let _ = window;
    true
}

/// Hides the overlay and tells the launcher.
pub fn hide(window: &WebviewWindow) -> tauri::Result<()> {
    window.hide()?;
    // Closed while the game is minimized: the restore leaves it closed.
    crate::lifecycle::overlay_closed(window.app_handle());
    // A hidden overlay is not a place to walk the gear: the hotkey goes back to the item view.
    crate::gear::cancel(window.app_handle());
    // The guide window and the question waited for the overlay: they come back now.
    crate::active_guide::hud_free(window.app_handle());
    let _ = window.emit_to(LAUNCHER, "overlay-visible", false);
    Ok(())
}

/// Shows the launcher (at its saved place, or the default one) or hides it, per the
/// settings. Never takes focus.
pub fn apply_launcher(app: &AppHandle, settings: &Settings) {
    let Some(launcher) = app.get_webview_window(LAUNCHER) else {
        return;
    };
    if !settings.launcher_enabled {
        let _ = launcher.hide();
        return;
    }
    if launcher.is_visible().unwrap_or(false) {
        return;
    }
    let saved = settings
        .launcher_position
        .filter(|g| fits_on(g, &monitors(&launcher)));
    let place = match (saved, main_monitor(&launcher), launcher.outer_size()) {
        (Some(g), _, _) => Some((g.x, g.y)),
        (None, Some(monitor), Ok(size)) => {
            let rect = default_launcher_place(
                monitor_rect(&monitor),
                monitor.scale_factor(),
                (size.width, size.height),
            );
            Some((rect.x, rect.y))
        }
        _ => None,
    };
    if let Some((x, y)) = place {
        let _ = launcher.set_position(PhysicalPosition::new(x, y));
    }
    let _ = launcher.show();
}

/// Applies the UI scale (percent) as the overlay's webview zoom.
pub fn apply_scale<R: Runtime>(window: &WebviewWindow<R>, pct: u16) {
    if let Err(e) = window.set_zoom(f64::from(pct) / 100.0) {
        log::warn!("could not set the UI scale: {e}");
    }
}

/// A window place waiting to be saved, and the id of the latest move or resize.
#[derive(Default)]
pub struct PendingPlace {
    place: Mutex<Option<WindowGeometry>>,
    seq: AtomicU64,
}

#[derive(Clone, Copy)]
enum Which {
    Overlay,
    Launcher,
}

impl Which {
    fn pending(self, state: &State) -> &PendingPlace {
        match self {
            Which::Overlay => &state.overlay_place,
            Which::Launcher => &state.launcher_place,
        }
    }

    fn slot(self, settings: &mut Settings) -> &mut Option<WindowGeometry> {
        match self {
            Which::Overlay => &mut settings.window,
            Which::Launcher => &mut settings.launcher_position,
        }
    }
}

/// Saves both windows' places a moment after the player stops moving or resizing them.
pub fn track(app: &AppHandle) {
    track_window(app, OVERLAY, Which::Overlay);
    track_window(app, LAUNCHER, Which::Launcher);
}

/// Only while the window is visible and not minimized: placing it before showing is not
/// the player's choice, and a minimized window reports a bogus place.
fn track_window(app: &AppHandle, label: &str, which: Which) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let app = app.clone();
    let events = window.clone();
    events.on_window_event(move |event| {
        if !matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
        ) {
            return;
        }
        if !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
            return;
        }
        let Some(rect) = window_rect(&window) else {
            return;
        };
        if rect.width == 0 || rect.height == 0 {
            return;
        }
        let state = app.state::<Arc<State>>().inner().clone();
        let pending = which.pending(&state);
        *pending.place.lock().unwrap_or_else(PoisonError::into_inner) = Some(WindowGeometry {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        });
        let seq = pending.seq.fetch_add(1, Ordering::SeqCst) + 1;
        tauri::async_runtime::spawn(async move {
            let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(SAVE_DELAY)).await;
            if which.pending(&state).seq.load(Ordering::SeqCst) == seq {
                save_place(&state, which).await;
            }
        });
    });
}

/// Writes the last seen place to `settings.json`, under the same lock as `set_settings`.
async fn save_place(state: &Arc<State>, which: Which) {
    let Some(geometry) = *which
        .pending(state)
        .place
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
    else {
        return;
    };
    let _guard = state.save_lock.lock().await;
    let mut next = state.settings();
    if *which.slot(&mut next) == Some(geometry) {
        return;
    }
    *which.slot(&mut next) = Some(geometry);
    let file = state.settings_file.clone();
    let to_save = next.clone();
    match tauri::async_runtime::spawn_blocking(move || settings::save(&file, &to_save)).await {
        Ok(Ok(())) => {
            *state
                .settings
                .write()
                .unwrap_or_else(PoisonError::into_inner) = next;
        }
        Ok(Err(e)) => log::warn!("could not save a window place: {e}"),
        Err(e) => log::warn!("could not save a window place: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    const LEFT_4K: Rect = Rect {
        x: -3840,
        y: 0,
        width: 3840,
        height: 2160,
    };

    fn geometry(x: i32, y: i32) -> WindowGeometry {
        WindowGeometry {
            x,
            y,
            width: 480,
            height: 720,
        }
    }

    /// A window on two monitors with Windows' behaviour on a move across them: the size is
    /// scaled by the ratio of the scale factors (left of x = 0 is 150%, the rest 100%).
    struct FakeWindow {
        pos: std::cell::Cell<(i32, i32)>,
        size: std::cell::Cell<(u32, u32)>,
    }

    fn scale_at(x: i32) -> f64 {
        if x < 0 { 1.5 } else { 1.0 }
    }

    impl Placeable for FakeWindow {
        fn move_to(&self, x: i32, y: i32) {
            let ratio = scale_at(x) / scale_at(self.pos.get().0);
            let (w, h) = self.size.get();
            self.size.set((
                (f64::from(w) * ratio).round() as u32,
                (f64::from(h) * ratio).round() as u32,
            ));
            self.pos.set((x, y));
        }

        fn resize_to(&self, width: u32, height: u32) {
            self.size.set((width, height));
        }
    }

    #[test]
    fn a_place_on_another_monitor_keeps_its_size() {
        let window = FakeWindow {
            pos: std::cell::Cell::new((100, 100)),
            size: std::cell::Cell::new((480, 720)),
        };
        let saved = Rect {
            x: -1200,
            y: 80,
            width: 720,
            height: 1080,
        };
        // Placed three times, like three restarts: the size never grows.
        for _ in 0..3 {
            place(&window, saved);
            assert_eq!(window.pos.get(), (-1200, 80));
            assert_eq!(window.size.get(), (720, 1080));
            window.move_to(100, 100);
        }
    }

    #[test]
    fn saved_place_must_have_its_top_on_a_monitor() {
        assert!(fits_on(&geometry(1416, 120), &[FHD]));
        assert!(fits_on(&geometry(-1000, 300), &[LEFT_4K, FHD]));
        // That monitor is gone.
        assert!(!fits_on(&geometry(-1000, 300), &[FHD]));
        // Top above the screen: can't be grabbed.
        assert!(!fits_on(&geometry(100, -40), &[FHD]));
        // Partly off to the right, but the middle of the top is still on screen.
        assert!(fits_on(&geometry(1500, 100), &[FHD]));
        // More than half off: the middle of the top is not.
        assert!(!fits_on(&geometry(1700, 100), &[FHD]));
        assert!(!fits_on(&geometry(1500, 100), &[]));
    }

    #[test]
    fn launcher_sits_at_the_left_a_quarter_down() {
        let l = default_launcher_place(FHD, 1.0, (44, 44));
        assert_eq!((l.x, l.y), (16, 270));
        let l = default_launcher_place(LEFT_4K, 1.5, (66, 66));
        assert_eq!((l.x, l.y), (-3840 + 24, 540));
    }

    #[test]
    fn overlay_opens_next_to_the_launcher_and_fits() {
        let launcher = default_launcher_place(FHD, 1.0, (44, 44));
        let o = default_overlay_place(FHD, 1.0, (480, 720), launcher);
        assert_eq!(
            o,
            Rect {
                x: 16 + 44 + 8,
                y: 270,
                width: 480,
                height: 720
            }
        );
        // A small screen: shrunk to 90% of its height and half its width, kept inside.
        let small = Rect {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let launcher = default_launcher_place(small, 1.0, (44, 44));
        let o = default_overlay_place(small, 1.0, (480, 720), launcher);
        assert_eq!((o.width, o.height), (400, 540));
        assert_eq!((o.x, o.y), (68, 600 - 540 - 16));
        // Launcher moved to the right edge: the overlay stays on the monitor.
        let launcher = Rect {
            x: 1870,
            y: 100,
            width: 44,
            height: 44,
        };
        let o = default_overlay_place(FHD, 1.0, (480, 720), launcher);
        assert_eq!((o.x, o.y), (1920 - 480 - 16, 100));
    }
}
