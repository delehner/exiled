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
use std::time::{Duration, Instant};

use hotkey::press::{self, Io, Outcome, Refused};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::{OVERLAY, State, capture, overlay};

/// The overlay's toast for a press that did something or had nothing to send.
#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Toast {
    Filled,
    NoBuild,
    Empty,
    Failed,
    Busy,
}

/// The vendor hotkey was pressed (`hotkey::Action::VendorSearch`): runs on its own thread.
pub fn on_press(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || press(&app));
}

fn press(app: &AppHandle) {
    let state = app.state::<Arc<State>>().inner().clone();
    // Also checked here: the hotkey is only registered while on, but a save may be pending.
    let enabled = state.settings().vendor_hotkey;
    // Shared with the price check; a repeat of a held key (the cooldown) is dropped silently.
    let _busy = match capture::INPUT.try_acquire(Instant::now(), press::COOLDOWN) {
        Ok(permit) => permit,
        Err(Refused::Cooldown) => return,
        Err(Refused::Running) => {
            log::debug!("vendor search pressed while another key press is running; ignored");
            if enabled && capture::game_is_foreground() {
                show_toast(app, &state, Toast::Busy);
            }
            return;
        }
    };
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
        Outcome::Aborted => {
            log::debug!("vendor search hotkey: the game lost the focus; stopped");
            Toast::Failed
        }
    };
    show_toast(app, &state, toast);
}

fn show_toast(app: &AppHandle, state: &Arc<State>, kind: Toast) {
    if let Some(window) = app.get_webview_window(OVERLAY) {
        // Never takes focus: the game keeps it.
        overlay::show(&window, state);
        let _ = window.emit("vendor-hotkey", kind);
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

    fn clipboard_sequence(&mut self) -> u32 {
        capture::clipboard_sequence()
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
