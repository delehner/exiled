//! Overlay shell: a hidden, always-on-top panel shown by a global hotkey.
//!
//! Policy (see CLAUDE.md): the price-check hotkey reads the clipboard exactly once per
//! key press, after the player copied the item with Ctrl+C. Nothing here sends input to
//! the game. Normal/magic/rare items are priced by the trade API only when the player
//! turned it on in the settings (off by default, ADR 0002).

mod settings;
mod updater;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use settings::Settings;

const OVERLAY: &str = "overlay";
/// `NoPrice` reason for normal/magic/rare items while trade pricing is off. The UI keys on
/// this exact string.
const TRADE_DISABLED: &str = "trade_disabled";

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
    /// No price found or lookup failed; `reason` never contains clipboard text. It is
    /// `"trade_disabled"` for normal/magic/rare items while trade pricing is off.
    NoPrice {
        item: item_parser::Item,
        reason: String,
    },
    NotAnItem,
}

struct State {
    pricer: pricing::Pricer,
    click_through: AtomicBool,
    settings: RwLock<Settings>,
    settings_file: PathBuf,
    /// Serializes `set_settings` so the file on disk and `settings` never diverge.
    save_lock: tauri::async_runtime::Mutex<()>,
}

impl State {
    fn settings(&self) -> Settings {
        *self.settings.read().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let price_check = Shortcut::new(Some(Modifiers::ALT), Code::KeyD);
    let toggle_click_through = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyT);

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(updater::plugin())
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
            let settings_file = settings::path(&app.path().app_config_dir()?);
            let loaded = settings::load(&settings_file);
            let state = Arc::new(State {
                pricer: pricing::Pricer::new(pricing::Config::default()),
                click_through: AtomicBool::new(false),
                settings: RwLock::new(loaded),
                settings_file,
                save_lock: tauri::async_runtime::Mutex::new(()),
            });
            app.manage(state.clone());
            tauri::async_runtime::spawn(async move {
                if let Err(e) = state.pricer.warm_up().await {
                    log::warn!("price warm-up failed: {e}");
                }
                if state.settings().trade_enabled {
                    warm_up_trade(&state).await;
                }
            });
            app.global_shortcut().register(price_check)?;
            app.global_shortcut().register(toggle_click_through)?;
            updater::init(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            hide_overlay,
            get_settings,
            set_settings,
            updater::check_update,
            updater::pending_update,
            updater::install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running exiled");
}

#[tauri::command]
fn hide_overlay(window: WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: tauri::State<'_, Arc<State>>) -> Settings {
    state.settings()
}

/// Validates (range clamped to 1..=50), saves and applies the settings; returns what was
/// saved.
#[tauri::command]
async fn set_settings(
    state: tauri::State<'_, Arc<State>>,
    settings: Settings,
) -> Result<Settings, String> {
    let state = state.inner().clone();
    let settings = settings.validated();
    // Held across the save and the in-memory update.
    let guard = state.save_lock.lock().await;
    let file = state.settings_file.clone();
    tauri::async_runtime::spawn_blocking(move || settings::save(&file, &settings))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;

    let was_enabled = {
        let mut current = state
            .settings
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let was = current.trade_enabled;
        *current = settings;
        was
    };
    drop(guard);
    if settings.trade_enabled && !was_enabled {
        tauri::async_runtime::spawn(async move { warm_up_trade(&state).await });
    }
    Ok(settings)
}

/// Loads the trade stat list ahead of the first rare check.
async fn warm_up_trade(state: &State) {
    if let Err(e) = state.pricer.warm_up_rare().await {
        log::warn!("trade warm-up failed: {e}");
    }
}

async fn price_event(state: &State, item: item_parser::Item) -> CheckEvent {
    use item_parser::Rarity;

    let result = match item.rarity {
        Rarity::Normal | Rarity::Magic | Rarity::Rare => {
            let settings = state.settings();
            if !settings.trade_enabled {
                return CheckEvent::NoPrice {
                    item,
                    reason: TRADE_DISABLED.into(),
                };
            }
            let options = pricing::RareOptions {
                range_pct: settings.trade_range_pct,
                ..pricing::RareOptions::default()
            };
            state.pricer.price_rare(&item, options).await.map(Some)
        }
        _ => state.pricer.price(&item).await,
    };
    match result {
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
    }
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
        let event = price_event(&state, item).await;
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
