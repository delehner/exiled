//! The opt-in vendor search hotkey: one manual press fills the game's search box (the vendor
//! window's, or the stash's: it is the same Ctrl+F box) with exiled's own vendor search.
//!
//! Policy (CLAUDE.md, ADR 0010): only with the **Vendor search hotkey** setting on and
//! Path of Exile 2 as the foreground window; otherwise a press does nothing. One press
//! saves the clipboard text, writes our search, sends Ctrl+F, Ctrl+A and Ctrl+V once each
//! (`hotkey::press`, the order and the gating are tested there) and puts the old clipboard
//! text back. Never repeated, never on a timer or any other trigger, no click, no cursor
//! movement, no Enter, no other key. The text is exiled's own (the preset and terms chosen
//! in the Vendor section), never read from the game or the screen.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hotkey::press::{self, Io, Outcome};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::{OVERLAY, State, capture, overlay};

/// A press is running; another one meanwhile is dropped, so a press never overlaps or
/// repeats.
static BUSY: AtomicBool = AtomicBool::new(false);

struct BusyGuard;

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// The overlay's toast for a press that did something or had nothing to send.
#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Toast {
    Filled,
    NoBuild,
    Empty,
    Failed,
}

/// The vendor hotkey was pressed (`hotkey::Action::VendorSearch`): runs on its own thread.
pub fn on_press(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || press(&app));
}

fn press(app: &AppHandle) {
    if BUSY.swap(true, Ordering::SeqCst) {
        log::debug!("vendor search pressed while the previous one is running; ignored");
        return;
    }
    let _busy = BusyGuard;
    let state = app.state::<Arc<State>>().inner().clone();
    // Also checked here: the hotkey is only registered while on, but a save may be pending.
    let enabled = state.settings().vendor_hotkey;
    let mut io = GameIo { app };
    let outcome = press::run(&mut io, enabled, || {
        tauri::async_runtime::block_on(crate::vendor::hotkey_text(&state))
    });
    let toast = match outcome {
        Outcome::Ignored => return,
        Outcome::Filled => Toast::Filled,
        Outcome::NoBuild => Toast::NoBuild,
        Outcome::Empty => Toast::Empty,
        Outcome::Failed(e) => {
            log::warn!("vendor search hotkey: {e}");
            Toast::Failed
        }
    };
    if let Some(window) = app.get_webview_window(OVERLAY) {
        // Never takes focus: the game keeps it.
        overlay::show(&window, &state);
        let _ = window.emit("vendor-hotkey", toast);
    }
}

struct GameIo<'a> {
    app: &'a AppHandle,
}

impl Io for GameIo<'_> {
    fn game_focused(&mut self) -> bool {
        capture::game_is_foreground()
    }

    fn read_clipboard(&mut self) -> Option<String> {
        self.app.clipboard().read_text().ok()
    }

    fn write_clipboard(&mut self, text: &str) -> Result<(), String> {
        self.app
            .clipboard()
            .write_text(text.to_owned())
            .map_err(|e| format!("could not write the clipboard: {e}"))
    }

    fn send_chord(&mut self, letter: u8) -> Result<(), String> {
        capture::send_chord(letter).map_err(|e| {
            format!(
                "could not send Ctrl+{} to the game: {e}",
                char::from(letter)
            )
        })
    }

    fn pause(&mut self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}
