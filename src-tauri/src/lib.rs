//! Overlay shell: a hidden, always-on-top panel shown by a global hotkey.
//!
//! Policy (see CLAUDE.md): the price-check hotkey reads the clipboard exactly once per
//! key press, after the player copied the item with Ctrl+C. Nothing here sends input to
//! the game.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const OVERLAY: &str = "overlay";

/// What the UI receives for each price check.
#[derive(Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum CheckEvent {
    /// Item parsed; price lookup started.
    Parsed {
        item: item_parser::Item,
    },
    Priced {
        item: item_parser::Item,
        quote: pricing::Quote,
    },
    /// No price found or lookup failed; `reason` never contains clipboard text.
    NoPrice {
        item: item_parser::Item,
        reason: String,
    },
    NotAnItem,
}

struct State {
    pricer: pricing::Pricer,
    click_through: AtomicBool,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let price_check = Shortcut::new(Some(Modifiers::ALT), Code::KeyD);
    let toggle_click_through = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyT);

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if shortcut == &price_check {
                        on_price_check(app);
                    } else if shortcut == &toggle_click_through {
                        on_toggle_click_through(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let state = Arc::new(State {
                pricer: pricing::Pricer::new(pricing::Config::default()),
                click_through: AtomicBool::new(false),
            });
            app.manage(state.clone());
            tauri::async_runtime::spawn(async move {
                if let Err(e) = state.pricer.warm_up().await {
                    log::warn!("price warm-up failed: {e}");
                }
            });
            app.global_shortcut().register(price_check)?;
            app.global_shortcut().register(toggle_click_through)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![hide_overlay])
        .run(tauri::generate_context!())
        .expect("error while running exiled");
}

#[tauri::command]
fn hide_overlay(window: WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|e| e.to_string())
}

fn on_price_check(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY) else {
        return;
    };

    // Exactly one clipboard read per key press.
    let text = app.clipboard().read_text().unwrap_or_default();
    let item = item_parser::parse(&text);
    drop(text);

    show_near_right_edge(&window);

    let item = match item {
        Ok(item) => item,
        Err(_) => {
            let _ = window.emit("check", CheckEvent::NotAnItem);
            return;
        }
    };

    let _ = window.emit("check", CheckEvent::Parsed { item: item.clone() });

    let state = app.state::<Arc<State>>().inner().clone();
    tauri::async_runtime::spawn(async move {
        let event = match state.pricer.price(&item).await {
            Ok(Some(quote)) => CheckEvent::Priced { item, quote },
            Ok(None) => CheckEvent::NoPrice {
                item,
                reason: "No price data for this item yet".into(),
            },
            Err(e) => {
                log::warn!("price lookup failed: {e}");
                CheckEvent::NoPrice {
                    item,
                    reason: e.to_string(),
                }
            }
        };
        let _ = window.emit("check", event);
    });
}

fn on_toggle_click_through(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY) else {
        return;
    };
    let state = app.state::<Arc<State>>();
    let enabled = !state.click_through.fetch_xor(true, Ordering::SeqCst);
    let _ = window.set_ignore_cursor_events(enabled);
    let _ = window.emit("click-through", enabled);
}

fn show_near_right_edge(window: &WebviewWindow) {
    if let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) {
        let area = monitor.size();
        let origin = monitor.position();
        let x = origin.x + area.width as i32 - size.width as i32 - 24;
        let y = origin.y + (area.height as i32 - size.height as i32) / 3;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    let _ = window.show();
}
