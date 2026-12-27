//! Overlay shell: a hidden, always-on-top panel shown by a global hotkey.
//!
//! Policy (see CLAUDE.md): the price-check hotkey reads the clipboard exactly once per
//! key press. With "Copy the item for me" on (the default) and Path of Exile 2 in front, it
//! first sends the game one Ctrl+C, and nothing else ever ([`capture`], ADR 0007); otherwise
//! the player copies the item with Ctrl+C first. Normal/magic/rare items are priced by the
//! trade API only when the player turned it on in the settings (off by default, ADR 0002).
//! The only other trade call is `search_again`, run by an explicit click on "Search again"
//! with filters the player edited: one search and one fetch per click, through the same
//! rate limiter, and no clipboard read.
//!
//! The hotkeys (price check, show/hide overlay, click-through and the opt-in vendor search)
//! are set in the settings and
//! registered one by one ([`hotkeys`]). The tray icon is the way to reach the overlay
//! without a hotkey and to quit. A hotkey another app already owns does not stop the app:
//! it is logged, shown in the tray and reported to the UI (`get_hotkey_issues`, and the
//! `hotkey-issues` event when the hotkeys change).
//!
//! The game log (`Client.txt`) is read only when the player turned it on in the settings
//! (off by default), read-only, for the level and zone line in the overlay (`game_log`).
//!
//! Crafting telemetry is opt-in and off by default ([`telemetry`], issue #68): it only
//! turns on through the terms screen, reuses the item each price check already parsed,
//! and sends from its own thread.
//!
//! The overlay follows the game ([`lifecycle`]): the app starts with Windows in the tray,
//! and the launcher and the hotkeys only exist while Path of Exile 2 runs.
//!
//! Logs go to `exiled.log` in the app log dir (see [`logging`]); "Open log folder" in the
//! tray opens it.

mod active_guide;
mod agent;
mod build_export;
mod builds;
mod capture;
mod character_prompt;
mod crafting;
mod diagnostics;
mod filter;
mod fs_save;
mod game_icons;
mod game_log;
mod gear;
mod guide;
mod hotkeys;
mod hud;
mod inventory;
mod item_text;
mod league;
mod lifecycle;
mod log_wake;
mod logging;
mod money;
mod overlay;
mod passives;
mod pins;
mod settings;
mod targets;
mod telemetry;
mod updater;
mod upgrades;
mod vendor;
mod vendor_hotkey;
mod wealth;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use serde::Serialize;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::{App, AppHandle, Emitter, Manager, WebviewWindow, Wry};
use tauri_plugin_global_shortcut::ShortcutState;

use hotkeys::HotkeyIssue;
use settings::Settings;

const OVERLAY: &str = "overlay";
/// `NoPrice` reason for normal/magic/rare items while trade pricing is off. The UI keys on
/// this exact string.
const TRADE_DISABLED: &str = "trade_disabled";
/// `SearchError` message when the listings of a search are no longer in memory. The UI
/// keys on this exact string.
const LISTINGS_EXPIRED: &str = "listings_expired";

const TRAY: &str = "exiled";
const MENU_SHOW: &str = "tray:show";
const MENU_GUIDE: &str = "tray:guide";
const MENU_SETTINGS: &str = "tray:settings";
const MENU_CHECK_UPDATES: &str = "tray:check-updates";
const MENU_LOG_FOLDER: &str = "tray:log-folder";
const MENU_QUIT: &str = "tray:quit";

/// What the UI receives for each price check.
#[derive(Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum CheckEvent {
    /// Item copied and parsed. `pricing` = the price lookup started with the press
    /// ("Check price" is automatic); otherwise the item only waits for the player's
    /// choice of what to do with it.
    Parsed {
        item: item_parser::Item,
        pricing: bool,
        /// A remembered item's stored result shown again (a click on its inventory icon,
        /// `inventory::inventory_open`): the view runs none of the press's actions (listings,
        /// Craft), so nothing is searched again. Left out when `false`.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        stored: bool,
        /// A press on an equipment slot: saved in the active character's gear, or not
        /// because none is active (change `gear-equipped-only`). Left out otherwise.
        #[serde(skip_serializing_if = "Option::is_none")]
        gear: Option<gear::GearNote>,
    },
    Priced {
        item: item_parser::Item,
        // Boxed: `Quote` carries the editable filters and dwarfs the other variants
        // (clippy::large_enum_variant). Serialized the same as unboxed.
        quote: Box<pricing::Quote>,
        /// For a unique: poe2scout's price of the name alone, a floor ("preço base do
        /// único"), never the item's price.
        #[serde(skip_serializing_if = "Option::is_none")]
        base_price: Option<Box<pricing::Quote>>,
    },
    /// No price found or lookup failed; `reason` never contains clipboard text. It is
    /// `"trade_disabled"` for normal/magic/rare items while trade pricing is off.
    /// `search` is the trade search that was built for the item (e.g. it found no
    /// listings), so the player can edit it and search again; `None` otherwise.
    NoPrice {
        item: item_parser::Item,
        reason: String,
        /// `reason` as a code for the UI's language; `None` for `trade_disabled` and
        /// "no price data".
        code: Option<pricing::ErrorCode>,
        search: Option<Box<pricing::ItemSearch>>,
        /// As in `Priced`.
        #[serde(skip_serializing_if = "Option::is_none")]
        base_price: Option<Box<pricing::Quote>>,
    },
    NotAnItem,
    /// Item text from a client exiled cannot price (Tencent, mainland China).
    UnsupportedLanguage {
        language: item_parser::ClientLanguage,
    },
    /// Item text in another language whose dictionary could not be loaded (offline, or
    /// a language without a dictionary).
    UnknownLanguage,
}

struct State {
    pricer: pricing::Pricer,
    click_through: AtomicBool,
    settings: RwLock<Settings>,
    settings_file: PathBuf,
    /// Serializes `set_settings` so the file on disk and `settings` never diverge.
    save_lock: tauri::async_runtime::Mutex<()>,
    /// A `search_again` is in flight; a second one is refused instead of queued.
    search_busy: AtomicBool,
    /// Imported PoB build and its price (`builds.rs`).
    builds: builds::Builds,
    /// The character's captured gear and the guided capture (`gear.rs`).
    gear: gear::Gear,
    /// The effect text of the last copied item (`item_parser::effect_lines`), for "what does it
    /// do" on omens and the like; replaced on every press, never logged.
    last_effect: Mutex<Vec<String>>,
    /// The player's local edits of the build: wanted items, gems added by hand (`targets.rs`).
    targets: targets::Targets,
    /// Wealth snapshots for the chart (`wealth.rs`).
    wealth: wealth::Wealth,
    game_log: Arc<game_log::GameLog>,
    /// The passive tree kept up to date from the game log (`passives.rs`).
    passives: passives::Passives,
    /// The last price check, already parsed (never the clipboard text), with its quote once
    /// priced. In memory only: a restart clears it. `None` until the first check, and after
    /// a check that found no item. The single source every feature reads: the links from
    /// the price view ("Compare to my slot", "Craft this", `get_last_check`), the upgrades
    /// (`upgrades.rs`), the Craft view's buy price (`crafting.rs`) and the agent's
    /// `ItemRef::LastChecked` (`agent.rs`).
    last_check: Mutex<Option<LastCheck>>,
    /// What the Vendor section has selected, for the vendor search hotkey (`vendor.rs`).
    vendor_selection: Mutex<vendor::Selection>,
    /// Id of the latest price check, so a quote that arrives late never lands on a newer
    /// item.
    check_seq: AtomicU64,
    /// Craft options for the upgrades' build-wide plan (`upgrades.rs`).
    upgrades: upgrades::Upgrades,
    /// Build guide: steps, tree data, typed level (`guide.rs`).
    guide: guide::Guide,
    /// Craft plans, buy prices and the crafting data (`crafting.rs`).
    crafting: crate::crafting::Crafting,
    /// The assistant's conversation and run state (`agent.rs`).
    agent: agent::Agent,
    /// Opt-in crafting telemetry and local learning (`telemetry.rs`).
    telemetry: telemetry::Telemetry,
    /// The overlay is at a saved or default place; until then the first show places it
    /// (`overlay.rs`).
    overlay_placed: AtomicBool,
    /// Window places waiting to be saved after a move or resize (`overlay.rs`).
    overlay_place: overlay::PendingPlace,
    launcher_place: overlay::PendingPlace,
    /// Dictionaries for item text from other client languages (`item_text.rs`).
    item_text: item_text::ItemText,
    /// The Build view's "Export .build": the game ids and the last folder (`build_export.rs`).
    build_export: build_export::BuildExport,
}

impl State {
    fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// A new price check: keeps its item (no quote yet) and returns the check's id for
    /// [`State::set_last_quote`]. `None` (no item found) clears it. Either way the Craft
    /// view's searches for the old item no longer apply.
    fn set_last_check(&self, item: Option<item_parser::Item>) -> u64 {
        self.set_last_check_at(item, domain::inventory::PressPlace::Unknown)
    }

    /// [`State::set_last_check`] with where the press was (`place`): "Use as my current
    /// item" takes only an item pressed on its equipment slot (change `gear-equipped-only`).
    fn set_last_check_at(
        &self,
        item: Option<item_parser::Item>,
        place: domain::inventory::PressPlace,
    ) -> u64 {
        let id = self.check_seq.fetch_add(1, Ordering::SeqCst) + 1;
        *self
            .last_check
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = item.map(|item| LastCheck {
            id,
            item,
            quote: None,
            place,
        });
        self.crafting.on_check();
        id
    }

    /// The quote of check `id`, when that check is still the last one.
    fn set_last_quote(&self, id: u64, quote: pricing::Quote) {
        let mut last = self
            .last_check
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(check) = last.as_mut().filter(|c| c.id == id) {
            check.quote = Some(quote);
        }
    }

    /// The item of the last price check.
    fn last_check(&self) -> Option<item_parser::Item> {
        self.last_checked().map(|c| c.item)
    }

    /// Id of the latest price check (changes with every check, found item or not): a
    /// result computed from an older `LastCheck` is stale when this differs from its id.
    fn check_id(&self) -> u64 {
        self.check_seq.load(Ordering::SeqCst)
    }

    /// The last price check with its quote (when it was priced).
    /// Drops the price of the last check (kept for the agent, upgrades and crafting): it is
    /// of the league that was selected before, and must never be shown for another one.
    fn forget_last_price(&self) {
        if let Some(check) = self
            .last_check
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            check.quote = None;
        }
    }

    /// The last check, without its price when that price is of another league than the one
    /// in use now (Settings changed it, or the auto-detected league moved).
    fn last_checked(&self) -> Option<LastCheck> {
        let mut check = self
            .last_check
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        if let (Some(quote), Some(league)) = (&check.quote, self.pricer.current_league())
            && !quote.league.eq_ignore_ascii_case(&league)
        {
            check.quote = None;
        }
        Some(check)
    }
}

/// The last price check: the parsed item and, once priced, its quote. Converted to a
/// `domain::Price` by each reader with the current rates (`LastCheck::price`).
#[derive(Clone)]
struct LastCheck {
    id: u64,
    item: item_parser::Item,
    quote: Option<pricing::Quote>,
    /// Where the press was: an equipment slot, the bag, elsewhere or unknown.
    place: domain::inventory::PressPlace,
}

impl LastCheck {
    /// The quote as a `domain::Price` in the league's base currency.
    fn price(&self, rates: Option<&dyn domain::Rates>) -> Option<domain::Price> {
        self.quote.as_ref().map(|q| q.to_price(rates))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // One exiled per Windows session: a second start (the Start menu while the one started
    // with Windows runs) leaves at once.
    if !lifecycle::claim_single_instance() {
        return;
    }
    let background = domain::lifecycle::launched_in_background(std::env::args().skip(1));
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(updater::plugin())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let Some(registry) = app.try_state::<hotkeys::Registry>() else {
                        return;
                    };
                    // The game is minimized: its windows stay hidden until it is restored
                    // (change `overlay-follows-minimize`).
                    if lifecycle::game_minimized(app) {
                        log::debug!("hotkey ignored: Path of Exile 2 is minimized");
                        return;
                    }
                    let action = registry.action(shortcut);
                    if action.is_none() {
                        log::debug!("hotkey {shortcut}: no longer bound");
                    }
                    if let Some(action) = action {
                        // One line per press: the log shows which hotkeys reach exiled.
                        log::info!("hotkey {shortcut}: {}", action.label());
                        telemetry::on_hotkey(app, action);
                    }
                    match action {
                        Some(hotkey::Action::PriceCheck) => on_price_check(app),
                        Some(hotkey::Action::ToggleOverlay) => on_toggle_overlay(app),
                        Some(hotkey::Action::ClickThrough) => on_toggle_click_through(app),
                        Some(hotkey::Action::VendorSearch) => vendor_hotkey::on_press(app),
                        Some(hotkey::Action::GearValues) => inventory::on_gear_values_hotkey(app),
                        Some(hotkey::Action::ZoneGuide) => active_guide::on_hotkey(app),
                        Some(hotkey::Action::PickCharacter) => on_pick_character(app),
                        None => {}
                    }
                    // Minimized while the action ran: what it showed hides too.
                    lifecycle::after_hotkey(app);
                })
                .build(),
        )
        .setup(move |app| {
            // First, so every later warning (settings, hotkeys, tray) lands in the file.
            logging::init(app.handle());
            let config_dir = app.path().app_config_dir()?;
            builds::clean_stale_tmp(&config_dir);
            let data_dir = app.path().app_data_dir()?;
            let settings_file = settings::path(&config_dir);
            let loaded = settings::load(&settings_file);
            let builds = builds::Builds::load(&config_dir);
            let state = Arc::new(State {
                pricer: pricing::Pricer::new(pricing::Config {
                    league: loaded.league.clone(),
                    ..pricing::Config::default()
                }),
                click_through: AtomicBool::new(false),
                settings: RwLock::new(loaded),
                settings_file,
                save_lock: tauri::async_runtime::Mutex::new(()),
                search_busy: AtomicBool::new(false),
                builds,
                gear: gear::Gear::load(&config_dir),
                targets: targets::Targets::load(&config_dir),
                wealth: wealth::Wealth::load(&config_dir),
                game_log: Arc::default(),
                passives: passives::Passives::load(&config_dir),
                telemetry: telemetry::Telemetry::load(&data_dir),
                last_check: Mutex::new(None),
                last_effect: Mutex::new(Vec::new()),
                vendor_selection: Mutex::new(vendor::Selection::default()),
                check_seq: AtomicU64::new(0),
                upgrades: upgrades::Upgrades::default(),
                guide: guide::Guide::new(app.path().app_cache_dir()?),
                crafting: crate::crafting::Crafting::default(),
                agent: agent::Agent::default(),
                overlay_placed: AtomicBool::new(false),
                overlay_place: overlay::PendingPlace::default(),
                launcher_place: overlay::PendingPlace::default(),
                item_text: item_text::ItemText::new(&app.path().app_cache_dir()?),
                build_export: build_export::BuildExport::new(&app.path().app_cache_dir()?),
            });
            state.pricer.load_pins(pins::load(&config_dir));
            state.pricer.seed_leagues(league::load_saved(&config_dir));
            state.gear.set_app(app.handle().clone());
            state.gear.push_to_builds(&state);
            state.targets.push_to_builds(&state);
            app.manage(state.clone());
            app.manage(Arc::new(icons::IconCache::new(
                &app.path().app_cache_dir()?,
            )));
            if let Some(window) = app.get_webview_window(OVERLAY) {
                let placed = overlay::restore(&window, state.settings().window);
                state.overlay_placed.store(placed, Ordering::SeqCst);
            }
            // The launcher shows when the game starts (`lifecycle`), not here.
            hud::init(app.handle());
            inventory::init(app.handle());
            active_guide::init(app.handle());
            character_prompt::init(app.handle());
            overlay::track(app.handle());
            guide::follow_log(app.handle());
            telemetry::start(app.handle(), state.clone());
            telemetry::on_start(&state);
            // Looking for the default Client.txt locations touches the disk: off the main
            // thread.
            let log_state = state.clone();
            let log_app = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                log_state.game_log.apply(&log_app, &log_state.settings());
            });
            league::start(app.handle().clone(), state.clone());
            build_export::start(state.clone());
            let warm = state.clone();
            tauri::async_runtime::spawn(async move {
                let state = warm;
                if let Err(e) = state.pricer.warm_up().await {
                    log::warn!("price warm-up failed: {e}");
                }
                if state.settings().trade_enabled {
                    warm_up_trade(&state).await;
                }
                state
                    .item_text
                    .refresh(state.settings().game_language)
                    .await;
            });

            // One by one, so a hotkey owned by another app does not block the others or
            // the app itself; only while the game runs (`lifecycle`).
            app.manage(hotkeys::Registry::default());
            app.manage(TrayText::default());
            app.manage(lifecycle::Lifecycle::default());

            // Without a tray the overlay still works by hotkey; don't abort over it.
            if let Err(e) = build_tray(app, &[]) {
                log::warn!("could not create the tray icon: {e}");
            }

            updater::init(app.handle());
            // Last: arms the hotkeys and shows the launcher when the game runs.
            lifecycle::start(app.handle(), background);
            diagnostics::start(app.handle());
            Ok(())
        })
        // The UI scale is the overlay's webview zoom; set again on each load.
        .on_page_load(|webview, payload| {
            if webview.label() != OVERLAY || payload.event() != PageLoadEvent::Finished {
                return;
            }
            let app = webview.app_handle();
            if let (Some(state), Some(window)) = (
                app.try_state::<Arc<State>>(),
                app.get_webview_window(OVERLAY),
            ) {
                overlay::apply_scale(&window, state.settings().ui_scale_pct);
            }
        })
        .invoke_handler(tauri::generate_handler![
            hide_overlay,
            toggle_overlay,
            hud::get_hud,
            hud::hud_open,
            hud::hud_hold,
            hud::hud_fit,
            hud::hud_open_guide,
            hud::hud_guide_fit,
            hud::hud_pick_fit,
            hud_pick_character,
            character_prompt::hud_pick_other,
            character_prompt::hud_pick_dismiss,
            hud::hud_guide_expand,
            hud::hud_guide_unlock,
            hud::hud_guide_drag,
            hud::hud_guide_layout,
            hud::guide_window_reset,
            active_guide::active_guide_show,
            active_guide::active_guide_done,
            active_guide::active_guide_dismiss,
            active_guide::active_guide_tick,
            active_guide::active_guide_mark_zone,
            active_guide::get_active_guide,
            inventory::inventory_calibrate_start,
            inventory::inventory_calibrate_click,
            inventory::inventory_calibrate_cancel,
            inventory::inventory_calibration_reset,
            inventory::inventory_clear,
            inventory::inventory_count,
            inventory::inventory_open,
            hud::hud_icons_fit,
            get_settings,
            set_settings,
            get_hotkey_issues,
            set_tray_labels,
            get_game_names,
            check_hotkeys,
            pause_hotkeys,
            resume_hotkeys,
            get_log_status,
            set_log_character,
            pick_log_character,
            answer_log_character,
            get_last_check,
            item_slots,
            league::get_leagues,
            search_again,
            check_price,
            get_item_search,
            get_listings,
            more_listings,
            copy_whisper,
            open_trade_page,
            price_guide_gear,
            gear::get_gear,
            pins::get_price_pins,
            pins::set_price_pin,
            targets::classify_item,
            targets::use_as_current,
            targets::set_build_target,
            targets::restore_build_target,
            targets::get_build_edits,
            targets::remove_local_gem,
            targets::gem_in_build,
            targets::add_gem_to_build,
            gear::compare_gear,
            gear::get_current_equipment,
            gear::capture_start,
            gear::capture_skip,
            gear::capture_heartbeat,
            gear::capture_empty,
            gear::gear_restore,
            gear::capture_back,
            gear::capture_redo,
            gear::capture_confirm,
            gear::capture_reject,
            gear::capture_cancel,
            gear::capture_finish,
            gear::set_active_character,
            gear::forget_character,
            builds::get_build,
            passives::get_live_tree,
            builds::import_build,
            builds::clear_build,
            builds::list_builds,
            builds::choose_build,
            builds::get_build_cost,
            builds::get_build_price_state,
            builds::price_build,
            builds::cancel_build_price,
            money::get_currency_rates,
            game_icons::get_icon,
            money::get_unit_prefs,
            money::set_view_unit,
            wealth::get_wealth,
            wealth::add_wealth_snapshot,
            wealth::delete_wealth_snapshot,
            wealth::get_wealth_target,
            wealth::wealth_apply_stack,
            wealth::wealth_undo_stack,
            crafting::craft_listings,
            upgrades::get_upgrade_context,
            upgrades::compare_with_slot,
            upgrades::suggest_upgrades,
            upgrades::get_upgrade_needs,
            vendor::vendor_search,
            vendor::copy_vendor_search,
            vendor::get_build_verdict,
            vendor::set_vendor_selection,
            guide::get_guide,
            guide::set_guide_level,
            guide::get_build_guide_marks,
            guide::set_build_guide_marks,
            guide::save_build_file,
            build_export::copy_build_code,
            build_export::export_build_file,
            build_export::open_build_export_folder,
            filter::filter_folder_status,
            filter::filter_set_folder,
            filter::filter_list,
            filter::filter_neversink_status,
            filter::filter_download_neversink,
            filter::filter_preview,
            filter::filter_save,
            filter::open_filterblade,
            crafting::craft_start,
            crafting::craft_plan,
            crafting::craft_presets,
            crafting::cancel_craft_plan,
            crafting::get_craft_state,
            crafting::craft_currencies,
            crafting::craft_catalog,
            crafting::craft_mod_pool,
            crafting::craft_validate_custom,
            crafting::craft_buy_price,
            crafting::craft_fractured_base_price,
            agent::agent_send,
            agent::agent_cancel,
            agent::agent_reset,
            agent::get_agent_history,
            agent::set_api_key,
            agent::clear_api_key,
            agent::has_api_key,
            agent::open_api_key_page,
            agent::open_support_page,
            updater::check_update,
            updater::pending_update,
            updater::install_update,
            telemetry::get_telemetry,
            telemetry::accept_telemetry_terms,
            telemetry::open_legal_page,
            telemetry::turn_off_telemetry,
            telemetry::request_telemetry_deletion,
            telemetry::get_crafting_weights,
            telemetry::get_telemetry_events,
            telemetry::telemetry_event,
            telemetry::telemetry_view,
            telemetry::telemetry_visible,
            telemetry::telemetry_craft,
            telemetry::copy_telemetry_id
        ])
        .build(tauri::generate_context!())
        .expect("error while building exiled")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                telemetry::on_exit(app);
            }
        });
}

#[tauri::command]
fn hide_overlay(window: WebviewWindow) -> Result<(), String> {
    overlay::hide(&window).map_err(|e| e.to_string())?;
    // The item view's result goes away: a bag icon with it (change `gear-equipped-only`).
    inventory::forget_bag(window.app_handle());
    Ok(())
}

/// The launcher button: shows or hides the overlay like the show/hide hotkey (no focus
/// taken, click-through left as it is). Sends nothing to the game.
#[tauri::command]
fn toggle_overlay(app: AppHandle) {
    on_toggle_overlay(&app);
}

/// Hotkeys that could not be registered; empty when all work.
#[tauri::command]
fn get_hotkey_issues(registry: tauri::State<'_, hotkeys::Registry>) -> Vec<HotkeyIssue> {
    registry.issues()
}

/// Tray text in the overlay's language (`hotkeys::TrayLabels`), held for the menu rebuilds.
#[derive(Default)]
struct TrayText(RwLock<hotkeys::TrayLabels>);

fn tray_labels<M: Manager<Wry>>(app: &M) -> hotkeys::TrayLabels {
    app.try_state::<TrayText>()
        .map(|t| t.0.read().unwrap_or_else(PoisonError::into_inner).clone())
        .unwrap_or_default()
}

/// English game name → its name in the overlay's language (`language` is a UI locale
/// code), when that language's item text dictionary is loaded; empty otherwise.
#[tauri::command]
fn get_game_names(
    language: String,
    state: tauri::State<'_, Arc<State>>,
) -> std::collections::BTreeMap<String, String> {
    item_parser::ClientLanguage::from_code(&language)
        .filter(|l| *l != item_parser::ClientLanguage::English)
        .map(|l| state.item_text.localized_names(l))
        .unwrap_or_default()
}

/// The overlay sends the tray text in its language (at start and when the language
/// changes); the menu and tooltip are rebuilt with it.
#[tauri::command]
fn set_tray_labels(
    app: AppHandle,
    labels: hotkeys::TrayLabels,
    text: tauri::State<'_, TrayText>,
    registry: tauri::State<'_, hotkeys::Registry>,
) {
    let labels = labels.sanitized();
    {
        let mut current = text.0.write().unwrap_or_else(PoisonError::into_inner);
        if *current == labels {
            return;
        }
        *current = labels;
    }
    if let Err(e) = refresh_tray(&app, &registry.issues()) {
        log::warn!("could not update the tray menu: {e}");
    }
}

/// Checks hotkeys the player is about to save: canonical form, errors (saving would be
/// refused) and warnings (clashes with Path of Exile 2 defaults or AltGr). `edited` is the
/// hotkey just recorded: it is the one that loses a duplicate.
#[tauri::command]
fn check_hotkeys(hotkeys: hotkey::Hotkeys, edited: Option<hotkey::Action>) -> hotkey::Checked {
    hotkeys.check_edited(edited)
}

/// Unregisters the hotkeys while the settings record a new key combination, so pressing
/// the current one records it instead of running it. `resume_hotkeys` puts them back.
#[tauri::command]
async fn pause_hotkeys(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<hotkeys::Registry>().pause(&app);
    })
    .await
    .map_err(|e| format!("could not pause the hotkeys: {e}"))
}

/// Ends the recording (after `pause_hotkeys`): registers the saved hotkeys again (none
/// while the game is not running); returns the ones that failed.
#[tauri::command]
async fn resume_hotkeys(app: AppHandle) -> Result<Vec<HotkeyIssue>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let issues = app
            .state::<hotkeys::Registry>()
            .resume(&app, || saved_hotkeys(&app));
        report_hotkeys(&app, &issues);
        issues
    })
    .await
    .map_err(|e| format!("could not register the hotkeys: {e}"))
}

/// The hotkeys to register per the saved settings (none before the state is managed).
fn saved_hotkeys(app: &AppHandle) -> hotkey::Hotkeys {
    app.try_state::<Arc<State>>().map_or(
        hotkey::Hotkeys {
            price_check: None,
            toggle_overlay: None,
            click_through: None,
            vendor_search: None,
            gear_values: None,
            zone_guide: None,
            pick_character: None,
        },
        |state| state.settings().registered_hotkeys(),
    )
}

/// Registers the saved hotkeys (read under the registry's lock, so the latest save wins;
/// nothing changes while the settings record a key), then updates the tray and tells the
/// overlay which ones failed. Blocking (waits for the main thread): call it from
/// `spawn_blocking`.
fn apply_hotkeys(app: &AppHandle) -> Vec<HotkeyIssue> {
    let issues = app
        .state::<hotkeys::Registry>()
        .apply(app, || saved_hotkeys(app));
    report_hotkeys(app, &issues);
    issues
}

/// Updates the tray and tells the overlay which hotkeys failed.
fn report_hotkeys(app: &AppHandle, issues: &[HotkeyIssue]) {
    if let Err(e) = refresh_tray(app, issues) {
        log::warn!("could not update the tray menu: {e}");
    }
    if let Some(window) = app.get_webview_window(OVERLAY) {
        let _ = window.emit("hotkey-issues", issues);
    }
}

/// Game log watcher state, for the overlay's level and zone line. Async so it never runs
/// on the main thread while a watcher report holds the `GameLog` lock to emit.
#[tauri::command]
async fn get_log_status(
    state: tauri::State<'_, Arc<State>>,
) -> Result<game_log::LogStatus, String> {
    Ok(state.game_log.status())
}

/// The class and level the player picked in the overlay's log line, for a character the
/// log has not named yet (after a login the log never does until a level-up). Both `None`
/// clears it. Replaced by the log as soon as it knows the character; changes nothing in
/// the game.
#[tauri::command]
async fn set_log_character(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    class: Option<String>,
    level: Option<u32>,
) -> Result<(), String> {
    state.game_log.set_character(&app, class, level)
}

/// The player's character, picked from the profiles or typed as a new one in the overlay's
/// picker (changes `character-from-log` and `character-profiles`): a profile of the league
/// (or a league-less one, adopted), else a new EMPTY profile with `class`. It becomes the
/// active profile, with or without the game log; with the log on, the detection takes it
/// as the current character until the next login. Changes nothing in the game.
#[tauri::command]
async fn pick_log_character(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    name: String,
    class: Option<String>,
    level: Option<u32>,
) -> Result<(), String> {
    if level.is_some_and(|l| !(1..=100).contains(&l)) {
        return Err("invalid level".into());
    }
    pick_character(&app, &state, &name, class.as_deref(), level)
}

/// A pick by name (the overlay's picker, the in-game question): the active profile and the
/// log's detection until the next login, and the guide's marks follow at once (its window
/// comes back after a restart, change `guide-survives-restart`).
fn pick_character(
    app: &tauri::AppHandle,
    state: &Arc<State>,
    name: &str,
    class: Option<&str>,
    level: Option<u32>,
) -> Result<(), String> {
    let id = state.gear.resolve(app, name, class)?;
    let level = level.or_else(|| state.gear.record(&id.name).and_then(|(_, l)| l));
    // The detection first, so a log report in between never undoes the pick.
    state.game_log.picked(app, &id.name, &id.class, level);
    let picked = state.gear.pick(app, &id, level);
    active_guide::on_character_picked(app);
    picked
}

/// The player picked one of their saved characters on the in-game "which character?"
/// question (change `auto-reconfirm-character`): the same pick as the overlay's picker. Only
/// a character that already has a profile (the question lists only those).
#[tauri::command]
async fn hud_pick_character(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    name: String,
) -> Result<(), String> {
    if state.gear.record(name.trim()).is_none() {
        return Err("that character has no profile".into());
    }
    let picked = pick_character(&app, &state, &name, None, None);
    // After the pick, so the question cannot come back in between.
    hud::hide_pick(&app);
    picked
}

/// The player's answer to the overlay's "Is X you?" about a level-up that may be a party
/// member's (change `character-from-log`).
#[tauri::command]
async fn answer_log_character(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    yes: bool,
) -> Result<(), String> {
    let (status, replay) = state.game_log.answer(&app, yes);
    if let game_log::LogStatus::Watching(s) = &status {
        gear::on_log_progress(&app, &s.progress);
    }
    // The level-ups held while the question waited, now known to be the player's.
    game_log::pass_on(&app, &replay, false);
    Ok(())
}

/// The item of the last price check, or `None` (no check yet, or the last one found no
/// item). Reads memory only: no clipboard read, no request.
#[tauri::command]
fn get_last_check(state: tauri::State<'_, Arc<State>>) -> Option<item_parser::Item> {
    state.last_check()
}

/// Equipment slots an item of this `Item Class:` fits, in canonical order (rings: three,
/// weapons and off-hands: both weapon slots, unknown classes: none). For the price view's
/// "Compare to my slot".
#[tauri::command]
fn item_slots(item_class: String) -> Vec<&'static str> {
    domain::slot::slots_for_item_class(&item_class)
}

#[tauri::command]
fn get_settings(state: tauri::State<'_, Arc<State>>) -> Settings {
    state.settings()
}

/// Validates (range clamped to 1..=50, blank log path or league = auto, hotkeys checked
/// and in canonical form), saves and applies the settings; returns what was saved.
#[tauri::command]
async fn set_settings(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    settings: Settings,
) -> Result<Settings, String> {
    let state = state.inner().clone();
    let mut settings = settings.validated_from_ui()?;
    // Held across the save and the in-memory update.
    let guard = state.save_lock.lock().await;
    // Once dismissed, the copy notice stays dismissed, even if a stale copy of the settings
    // (the open settings panel) is saved later.
    settings.copy_item_notice_seen |= state.settings().copy_item_notice_seen;
    // Telemetry consent only changes through its own commands (terms screen, turn off,
    // deletion), never through a settings save.
    settings.telemetry = state.settings().telemetry;
    // Window places only change when the player moves or resizes a window (`overlay.rs`).
    settings.window = state.settings().window;
    settings.launcher_position = state.settings().launcher_position;
    // Per-view units only change through `set_view_unit`; the default comes from the UI.
    settings.currency_units.views = state.settings().currency_units.views;
    // The loot filter folder is only confirmed through the filter commands.
    settings.loot_filter = state.settings().loot_filter;
    // The inventory calibration only changes through its own commands (`inventory.rs`).
    settings.inventory_calibration = state.settings().inventory_calibration;
    // The equipped values only change with their hotkey (`inventory.rs`).
    settings.show_gear_values = state.settings().show_gear_values;
    // The guide window only changes with its own controls (`hud.rs`, change `guide-window`).
    settings.guide_window = state.settings().guide_window;
    let file = state.settings_file.clone();
    let to_save = settings.clone();
    tauri::async_runtime::spawn_blocking(move || settings::save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;

    let previous = std::mem::replace(
        &mut *state
            .settings
            .write()
            .unwrap_or_else(PoisonError::into_inner),
        settings.clone(),
    );
    // Under the save lock, so two quick saves reach the pricer in order.
    league::apply(&state, settings.league.clone());
    drop(guard);
    if (previous.log_enabled, &previous.log_path) != (settings.log_enabled, &settings.log_path) {
        let app = app.clone();
        let state = state.clone();
        // Looking for the default Client.txt locations touches the disk. Reads the
        // settings when it runs, so the last of two quick saves wins.
        tauri::async_runtime::spawn_blocking(move || {
            state.game_log.apply(&app, &state.settings());
        });
    }
    if previous.ui_scale_pct != settings.ui_scale_pct
        && let Some(window) = app.get_webview_window(OVERLAY)
    {
        overlay::apply_scale(&window, settings.ui_scale_pct);
    }
    if previous.launcher_enabled != settings.launcher_enabled {
        lifecycle::apply_launcher(&app, &settings);
    }
    if previous.start_with_windows != settings.start_with_windows {
        let enabled = settings.start_with_windows;
        // Touches the registry: off the async runtime.
        tauri::async_runtime::spawn_blocking(move || lifecycle::apply_autostart(enabled));
    }
    if previous.game_language != settings.game_language {
        let state = state.clone();
        let language = settings.game_language;
        tauri::async_runtime::spawn(async move { state.item_text.refresh(language).await });
    }
    if (previous.inventory_icons, &previous.inventory_key)
        != (settings.inventory_icons, &settings.inventory_key)
    {
        inventory::apply(&app);
    }
    if previous.hotkeys != settings.hotkeys || previous.vendor_hotkey != settings.vendor_hotkey {
        // Reads the settings under the registry's lock, so the last of two quick saves (or
        // a save racing a game start) wins.
        tauri::async_runtime::spawn_blocking(move || {
            apply_hotkeys(&app);
        });
    }
    if settings.trade_enabled && !previous.trade_enabled {
        tauri::async_runtime::spawn(async move { warm_up_trade(&state).await });
    }
    Ok(settings)
}

/// Why `search_again` failed. `message` never contains clipboard text; it is
/// `"trade_disabled"` while trade pricing is off. `wait_secs` is set when the rate limiter
/// refused the search, so the UI can count down before allowing another click.
#[derive(Serialize)]
struct SearchError {
    message: String,
    /// `message` as a code for the UI's language, when it came from the pricer.
    code: Option<pricing::ErrorCode>,
    wait_secs: Option<u64>,
    /// The search ran and found nothing: the UI says so and keeps the edited filters.
    no_listings: bool,
}

impl SearchError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: None,
            wait_secs: None,
            no_listings: false,
        }
    }
}

impl From<pricing::Error> for SearchError {
    fn from(e: pricing::Error) -> Self {
        let wait_secs = match &e {
            pricing::Error::RateLimited { wait_secs } | pricing::Error::Cooldown { wait_secs } => {
                Some(*wait_secs)
            }
            _ => None,
        };
        Self {
            no_listings: matches!(e, pricing::Error::NoListings),
            code: Some(e.code()),
            message: e.to_string(),
            wait_secs,
        }
    }
}

/// Clears a busy flag (`search_busy`, a build price) when the work ends, also on error.
struct BusyGuard<'a>(&'a AtomicBool);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Searches the trade site again with filters the player edited in the quote view. Only
/// the "Search again" button calls it (never on input): one search and one fetch at most
/// per click, through the same rate limiter and cache as the hotkey. Reads no clipboard
/// and sends nothing to the game.
#[tauri::command]
async fn search_again(
    state: tauri::State<'_, Arc<State>>,
    filters: pricing::TradeFilters,
) -> Result<pricing::Quote, SearchError> {
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    if state.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.search_busy);
    state
        .pricer
        .search_rare(&filters, rare_options(&settings))
        .await
        .map_err(|e| {
            log::warn!("trade search again failed: {e}");
            SearchError::from(e)
        })
}

/// "Filters" in the item view: the default trade search of the last checked item as
/// editable filters. Builds it from the stat list (downloaded at most once a day); no
/// search, no listing fetch, no clipboard.
#[tauri::command]
async fn get_item_search(
    state: tauri::State<'_, Arc<State>>,
) -> Result<pricing::ItemSearch, SearchError> {
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    let item = state
        .last_check()
        .ok_or_else(|| SearchError::new("no item to search for"))?;
    state
        .pricer
        .item_search(&item, rare_options(&settings))
        .await
        .map_err(SearchError::from)
}

/// "Listings": the listings of the trade search, ten at most, on the player's click (or on
/// the hotkey press when "show listings" is on). `filters` are the ones the player edited;
/// without them, the default search of the last checked item. One search and one fetch at
/// most, none when the same search was just priced, through the rate limiter and cache.
/// Reads no clipboard and sends nothing to the game.
#[tauri::command]
async fn get_listings(
    state: tauri::State<'_, Arc<State>>,
    filters: Option<pricing::TradeFilters>,
) -> Result<pricing::ListingsPage, SearchError> {
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    let last = state.last_check();
    // Edited filters belong to the last checked item: the same rarities as `item_search`.
    if let Some(item) = &last {
        ensure_listable(item)?;
    }
    let item = match filters {
        Some(_) => None,
        None => Some(last.ok_or_else(|| SearchError::new("no item to search for"))?),
    };
    listings_page(&state, item.as_ref(), filters.as_ref()).await
}

/// Listings exist only for what the trade search prices: normal, magic, rare and unique
/// items (as in `Pricer::item_search`).
fn ensure_listable(item: &item_parser::Item) -> Result<(), SearchError> {
    use item_parser::Rarity;
    if matches!(
        item.rarity,
        Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique
    ) {
        Ok(())
    } else {
        Err(SearchError::new(
            "listings are only for normal, magic, rare and unique items",
        ))
    }
}

/// One listings page for an item's default search or for edited filters.
pub(crate) async fn listings_page(
    state: &Arc<State>,
    item: Option<&item_parser::Item>,
    filters: Option<&pricing::TradeFilters>,
) -> Result<pricing::ListingsPage, SearchError> {
    use pricing::RareSearch;

    let search = match (filters, item) {
        (Some(filters), _) => RareSearch::Filters(filters),
        (None, Some(item)) => {
            ensure_listable(item)?;
            RareSearch::Item(item)
        }
        (None, None) => return Err(SearchError::new("no item to search for")),
    };
    if state.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.search_busy);
    state
        .pricer
        .listings(search, rare_options(&state.settings()))
        .await
        .map_err(|e| {
            log::warn!("listings search failed: {e}");
            SearchError::from(e)
        })
}

/// "Load more": the next ten listings of the search the page came from, one fetch through
/// the rate limiter. The search comes from memory, never from the webview's request.
#[tauri::command]
async fn more_listings(
    state: tauri::State<'_, Arc<State>>,
    search_id: String,
) -> Result<pricing::ListingsPage, SearchError> {
    let state = state.inner().clone();
    if state.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.search_busy);
    state
        .pricer
        .more_listings(&search_id)
        .await
        .map_err(|e| {
            log::warn!("more listings failed: {e}");
            SearchError::from(e)
        })?
        .ok_or_else(|| SearchError::new(LISTINGS_EXPIRED))
}

/// "Copy whisper": puts the listing's whisper text, as the trade API gave it, on the
/// clipboard, on the player's click. No clipboard restore (it is the player's deliberate
/// copy), nothing typed or sent to the game: the player pastes it in the game's chat.
#[tauri::command]
fn copy_whisper(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    search_id: String,
    listing_id: String,
) -> Result<(), SearchError> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    let whisper = state
        .pricer
        .whisper(&search_id, &listing_id)
        .ok_or_else(|| SearchError::new(LISTINGS_EXPIRED))?;
    // Never while a price-check press or the vendor press uses the clipboard.
    let Ok(_busy) =
        capture::INPUT.try_acquire(std::time::Instant::now(), std::time::Duration::ZERO)
    else {
        return Err(SearchError::new("The clipboard is in use; try again"));
    };
    app.clipboard()
        .write_text(whisper)
        .map_err(|e| SearchError::new(format!("could not copy the whisper: {e}")))
}

/// "Open on trade site": opens the official trade page of this exact search in the
/// browser, on the player's click. The URL is the one built for the search in memory.
#[tauri::command]
fn open_trade_page(
    state: tauri::State<'_, Arc<State>>,
    search_id: String,
) -> Result<(), SearchError> {
    let url = state
        .pricer
        .trade_page_url(&search_id)
        .ok_or_else(|| SearchError::new(LISTINGS_EXPIRED))?;
    // The URL is built in memory, but the browser is only ever sent to the trade site.
    if !pricing::is_trade_page_url(&url) {
        log::warn!("refused to open a link outside the official trade site");
        return Err(SearchError::new("not a trade page link"));
    }
    agent::open_in_browser(&url).map_err(SearchError::new)
}

/// Prices the build guide's gear progression for one slot at `level`
/// (`Pricer::price_progression`): only the guide's "Price it" button calls it, one search
/// and one fetch at most per click, through the trade rate limiter and cache. Reads no
/// clipboard and sends nothing to the game.
#[tauri::command]
async fn price_guide_gear(
    state: tauri::State<'_, Arc<State>>,
    slot: String,
    level: u32,
) -> Result<pricing::Quote, SearchError> {
    if !(1..=100).contains(&level) {
        return Err(SearchError::new("The level must be between 1 and 100"));
    }
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    let search = guide::progression_item(&state, &slot, level)
        .await
        .map_err(SearchError::new)?;
    if state.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.search_busy);
    state
        .pricer
        .price_progression(
            &slot,
            &search.item,
            level,
            search.fraction,
            &search.wanted,
            rare_options(&settings),
        )
        .await
        .map_err(|e| {
            log::warn!("guide gear search failed: {e}");
            SearchError::from(e)
        })
}

fn rare_options(settings: &Settings) -> pricing::RareOptions {
    pricing::RareOptions {
        range_pct: settings.trade_range_pct,
        ..pricing::RareOptions::default()
    }
}

/// Loads the trade stat list ahead of the first rare check.
async fn warm_up_trade(state: &State) {
    if let Err(e) = state.pricer.warm_up_rare().await {
        log::warn!("trade warm-up failed: {e}");
    }
}

async fn price_event(state: &State, item: item_parser::Item) -> CheckEvent {
    use item_parser::Rarity;

    match item.rarity {
        // A unique is priced by its rolls: the same trade search as a rare (name, base and each
        // rolled line), on the player's click. poe2scout's price of the name is only a floor,
        // shown next to it.
        Rarity::Unique => {
            let floor = state.pricer.price(&item).await.ok().flatten().map(Box::new);
            let mut event = trade_event(state, item).await;
            match &mut event {
                CheckEvent::Priced { base_price, .. } | CheckEvent::NoPrice { base_price, .. } => {
                    *base_price = floor;
                }
                _ => {}
            }
            event
        }
        Rarity::Normal | Rarity::Magic | Rarity::Rare => trade_event(state, item).await,
        _ => match state.pricer.price(&item).await {
            Ok(Some(quote)) => CheckEvent::Priced {
                item,
                quote: Box::new(quote),
                base_price: None,
            },
            Ok(None) => no_price(item, "No price data for this item yet".into(), None, None),
            Err(e) => {
                log::warn!("price lookup failed: {e}");
                no_price(item, e.to_string(), Some(e.code()), None)
            }
        },
    }
}

/// The trade search of a rare or a unique, as a check event.
async fn trade_event(state: &State, mut item: item_parser::Item) -> CheckEvent {
    let settings = state.settings();
    if !settings.trade_enabled {
        return no_price(item, TRADE_DISABLED.into(), None, None);
    }
    let options = rare_options(&settings);
    let result = state.pricer.price_rare(&item, options).await;
    // A league set in Settings that ended went back to automatic: settings.json follows.
    league::save_ended(state).await;
    // The search may have loaded the trade base list: the view shows the item's base.
    state.pricer.resolve_base(&mut item);
    match result {
        Ok(quote) => CheckEvent::Priced {
            item,
            quote: Box::new(quote),
            base_price: None,
        },
        Err(e) => {
            log::warn!("price lookup failed: {e}");
            // The search was built (or could be) but gave no price: offer it for editing.
            // Built from data in memory, no request.
            let search = search_was_built(&e)
                .then(|| state.pricer.editable_search(&item, options))
                .flatten()
                .map(Box::new);
            no_price(item, e.to_string(), Some(e.code()), search)
        }
    }
}

fn no_price(
    item: item_parser::Item,
    reason: String,
    code: Option<pricing::ErrorCode>,
    search: Option<Box<pricing::ItemSearch>>,
) -> CheckEvent {
    CheckEvent::NoPrice {
        item,
        reason,
        code,
        search,
        base_price: None,
    }
}

/// Whether a failed rare check got as far as building a trade search worth editing
/// (no listings, rate limit, a rejected or failed request, or no mod matching a trade stat:
/// the search can always be edited, R-F2-005). Not when the item can't be searched at all,
/// or the trade API can't be used.
fn search_was_built(e: &pricing::Error) -> bool {
    !matches!(
        e,
        pricing::Error::NotTradeable
            | pricing::Error::NoLeague
            | pricing::Error::LoginRequired
            // A wrong or missing league: editing the filters can't fix it; the league
            // setting can.
            | pricing::Error::TradeUnknownLeague(_)
            | pricing::Error::LeagueNotFound(_)
            | pricing::Error::ScoutUnavailable(_)
    )
}

/// Price-check hotkey. The capture (one Ctrl+C to the game when allowed, a short wait for
/// the clipboard, one read) runs off the main thread.
fn on_price_check(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || price_check(&app));
}

fn price_check(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY) else {
        return;
    };
    let state = app.state::<Arc<State>>().inner().clone();
    // The inventory cell's inputs, now: once the overlay or the badge shows, the game may
    // no longer be in front.
    let spot = inventory::press_spot(app);
    // A new press: the bag's earlier icons go (change `gear-equipped-only`).
    inventory::forget_bag(app);
    // Whether the item is equipped, from the same cursor read (change `gear-equipped-only`):
    // only a press on an equipment slot of a calibrated panel saves gear.
    let place = inventory::press_place(spot, &state.settings().inventory_calibration);

    // The one Ctrl+C and clipboard read of the press, whatever the press feeds: the item
    // view, or the slot a guided gear capture is waiting for (`gear.rs`).
    let effect = std::cell::RefCell::new(Vec::new());
    let copied = std::cell::Cell::new(false);
    let routed = state.gear.route(app, place, || {
        let copy_item = state.settings().copy_item;
        let (text, fresh) = capture::item_text(app, copy_item).ok_or(gear::PressError::NoText)?;
        copied.set(fresh);
        // Only this press's own copy says what is under the cursor: text left over from an
        // earlier copy is never priced, saved as gear nor drawn (R-INV-001).
        if let Err(cause) =
            domain::capture::press_text(copy_item, fresh, capture::game_is_foreground())
        {
            drop(text);
            return Err(match cause {
                domain::capture::EmptyCause::GameNotInFront => gear::PressError::GameNotInFront,
                domain::capture::EmptyCause::NoItem => {
                    gear::PressError::Parse(item_parser::ParseError::Empty)
                }
            });
        }
        let preferred = state.settings().game_language;
        let mut item = state.item_text.parse(&text, preferred);
        // Another language without its dictionary yet: download it (our site only) and read
        // the same text again; no new key press or clipboard read.
        if item == Err(item_parser::ParseError::UnknownLanguage)
            && tauri::async_runtime::block_on(state.item_text.fetch_for(&text, preferred))
        {
            item = state.item_text.parse(&text, preferred);
        }
        if item.is_ok() {
            *effect.borrow_mut() = item_parser::effect_lines(&text);
        }
        drop(text);
        item.map_err(gear::PressError::Parse)
    });

    // The item view's answers go to the mini HUD instead of the overlay when the player
    // chose it (the default) and the overlay is hidden. A guided gear capture keeps the
    // overlay.
    let mini = hud::wanted(&state, window.is_visible().unwrap_or(false));
    let item = match routed {
        domain::capture::Routed::Capture(domain::capture::Offer::Ignored) => return,
        domain::capture::Routed::Capture(_) => {
            overlay::show(&window, &state);
            return;
        }
        domain::capture::Routed::Hub(Err(gear::PressError::NoText)) => return,
        domain::capture::Routed::Hub(Err(gear::PressError::GameNotInFront)) => {
            // Nothing was copied because the game was not in front (another window had the
            // focus, so no Ctrl+C was sent): a toast, and the last item stays.
            if mini {
                hud::toast(app, hud::Toast::NotGame);
            } else {
                overlay::show(&window, &state);
                let _ = window.emit("f2-notice", "not_game");
            }
            return;
        }
        domain::capture::Routed::Hub(Err(gear::PressError::Parse(e))) => {
            if mini {
                hud::toast(app, hud::Toast::NotAnItem);
            } else {
                overlay::show(&window, &state);
            }
            state.set_last_check(None);
            let event = match e {
                item_parser::ParseError::UnsupportedLanguage(language) => {
                    CheckEvent::UnsupportedLanguage { language }
                }
                item_parser::ParseError::UnknownLanguage => CheckEvent::UnknownLanguage,
                _ => CheckEvent::NotAnItem,
            };
            let _ = window.emit("check", event);
            return;
        }
        domain::capture::Routed::Hub(Ok(mut item)) => {
            // A magic item from simple text: its base from the trade base list when it is
            // in memory (no request).
            state.pricer.resolve_base(&mut item);
            if !mini {
                overlay::show(&window, &state);
            }
            // Only an item that goes to the item view replaces the last effect text.
            *state
                .last_effect
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = effect.take();
            item
        }
    };

    // A press in a gap between equipment slots goes to the slot next to it that the item
    // fits (the default layout is an estimate).
    let place = match place {
        domain::inventory::PressPlace::Equipped { .. }
        | domain::inventory::PressPlace::Elsewhere => {
            inventory::press_place_for(spot, &state.settings().inventory_calibration, &item)
        }
        other => other,
    };
    // Saved as gear only with the panel believed open, or proven open by this press's own
    // copy from a cell or a slot itself (R-INV-012).
    let place = inventory::gear_place(
        app,
        spot,
        &state.settings().inventory_calibration,
        place,
        copied.get(),
    );
    // Before the `check` event, so a view opened from it already reads this item.
    let check_id = state.set_last_check_at(Some(item.clone()), place);
    let settings = state.settings();
    // An item pressed on an equipment slot goes into the active character's gear, no click.
    let gear = state.gear.save_pressed(app, &state, place, &item, check_id);
    // The badge shows a price: in mini mode the press also looks up the poe2scout and
    // poe.ninja prices; a trade search still needs "Check the price" on.
    let pricing = settings.hotkey_check_price || (mini && hud::prices_without_trade(&item));
    if mini {
        hud::item(
            app,
            &state,
            &item,
            check_id,
            pricing,
            spot.map(|s| (s.cursor(), s.client())),
        );
    }
    // Its inventory cell, when the cursor is on the inventory grid (icons on, from memory).
    inventory::remember(app, &state, spot, &item, check_id, copied.get());
    let _ = window.emit(
        "check",
        CheckEvent::Parsed {
            item: item.clone(),
            pricing,
            stored: false,
            gear,
        },
    );

    // By default the press ends here: the item is selected and the item view offers what
    // to do with it. Each action runs on the press only when the player turned it on.
    if pricing {
        spawn_price(&state, &window, item.clone(), check_id);
    }
    if settings.hotkey_update_wealth {
        let state = state.clone();
        let window = window.clone();
        let item = item.clone();
        tauri::async_runtime::spawn(async move {
            if let Ok(applied) =
                wealth::apply_stack(&state, &item, settings.wealth_add_stacks, check_id).await
            {
                // Not for an older check: the view shows the latest item.
                if state.check_id() == check_id {
                    let _ = window.emit("wealth-updated", applied);
                }
            }
        });
    }

    // Same parsed item, no new read: local learning, and records only with telemetry on.
    // This runs on the hotkey's blocking thread, off the async runtime.
    state.telemetry.on_check(
        &item,
        state.pricer.current_league().as_deref(),
        &settings.telemetry,
    );
}

/// Looks up the price of check `check_id` in the background and sends it as a `check`
/// event, unless a newer check replaced the item meanwhile.
fn spawn_price(state: &Arc<State>, window: &WebviewWindow, item: item_parser::Item, check_id: u64) {
    let state = state.clone();
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        let stack = item.stack_size.as_ref().map(|s| s.current);
        let priced = item.clone();
        let event = price_event(&state, item).await;
        let quote = match &event {
            CheckEvent::Priced { quote, .. } => Some((**quote).clone()),
            _ => None,
        };
        if let Some(quote) = &quote {
            state.set_last_quote(check_id, quote.clone());
            // The item this press saved as gear takes its price.
            state
                .gear
                .price_pressed(check_id, &priced, quote.to_price(None));
        }
        // The result stays with the item this press saved as gear (R-INV-013).
        if let Some(saved) = gear::saved_result(&event) {
            state.gear.result_pressed(check_id, &priced, saved);
        }
        // The mini HUD's badge of this press, if it shows one.
        hud::price(window.app_handle(), &state, check_id, quote, stack);
        // Kept with the press's inventory icon, for a click on it.
        inventory::set_result(window.app_handle(), check_id, &event);
        if state.check_id() == check_id {
            let _ = window.emit("check", event);
        }
    });
}

/// "Check price" in the item view: the lookup the hotkey runs when it is automatic, on the
/// player's click. One search and one fetch at most for a rare (through the rate limiter
/// and cache), the poe2scout lookup otherwise; the answer comes as a `check` event. Reads
/// no clipboard and sends nothing to the game.
#[tauri::command]
fn check_price(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), SearchError> {
    let state = state.inner().clone();
    let window = app
        .get_webview_window(OVERLAY)
        .ok_or_else(|| SearchError::new("the overlay window is missing"))?;
    let checked = state
        .last_checked()
        .ok_or_else(|| SearchError::new("no item to price"))?;
    spawn_price(&state, &window, checked.item, checked.id);
    Ok(())
}

/// Show/hide hotkey: shows the overlay without taking focus from the game, or hides it.
fn on_toggle_overlay(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = overlay::hide(&window);
        // The item view's result goes away: a bag icon with it (change `gear-equipped-only`).
        inventory::forget_bag(app);
    } else {
        overlay::show(&window, &app.state::<Arc<State>>());
    }
}

/// The character picker hotkey (change `character-profiles`): shows the overlay with the
/// picker open. Nothing is sent to the game.
fn on_pick_character(app: &AppHandle) {
    open_character_picker(app);
}

/// Shows the overlay (without taking the focus from the game) with the character picker open.
pub(crate) fn open_character_picker(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY) else {
        return;
    };
    if !window.is_visible().unwrap_or(false) {
        overlay::show(&window, &app.state::<Arc<State>>());
    }
    let _ = window.emit("open-character-picker", ());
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

/// Tray icon with the [`tray_menu`]. Left click shows the overlay; right click opens the
/// menu.
fn build_tray(app: &App, issues: &[HotkeyIssue]) -> tauri::Result<()> {
    let menu = tray_menu(app, issues)?;

    let mut tray = TrayIconBuilder::with_id(TRAY)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(hotkeys::tooltip(
            issues,
            &tray_labels(app),
            lifecycle::in_game(app),
        ))
        .on_menu_event(on_tray_menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_from_tray(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    // The tray keeps itself alive in the app's resource table.
    tray.build(app)?;
    Ok(())
}

/// "Waiting for Path of Exile 2" (disabled, only while the game is not running), Show
/// overlay, Zone guide, Settings, Check for updates, Open log folder, the unavailable hotkeys
/// (disabled) and Quit.
fn tray_menu<M: Manager<Wry>>(app: &M, issues: &[HotkeyIssue]) -> tauri::Result<Menu<Wry>> {
    let labels = tray_labels(app);
    let menu = Menu::new(app)?;
    if !lifecycle::in_game(app) {
        menu.append(&MenuItem::new(app, &labels.waiting, false, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        MENU_SHOW,
        &labels.show,
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_GUIDE,
        &labels.guide,
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_SETTINGS,
        &labels.settings,
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_CHECK_UPDATES,
        &labels.check_updates,
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_LOG_FOLDER,
        &labels.log_folder,
        true,
        None::<&str>,
    )?)?;
    if !issues.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        for issue in issues {
            menu.append(&MenuItem::new(
                app,
                issue.menu_label(&labels),
                false,
                None::<&str>,
            )?)?;
        }
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_QUIT,
        &labels.quit,
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

/// Rebuilds the tray menu and tooltip after the hotkeys changed (and when the game starts
/// or closes, which re-applies the hotkeys).
fn refresh_tray(app: &AppHandle, issues: &[HotkeyIssue]) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY) else {
        return Ok(());
    };
    tray.set_menu(Some(tray_menu(app, issues)?))?;
    tray.set_tooltip(Some(hotkeys::tooltip(
        issues,
        &tray_labels(app),
        lifecycle::in_game(app),
    )))
}

fn on_tray_menu(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_SHOW => {
            show_from_tray(app);
        }
        // The zone guide of the place the player is in (change `guide-window`), in the mini
        // HUD; the overlay stays as it is.
        MENU_GUIDE => active_guide::reopen(app),
        MENU_SETTINGS => {
            if let Some(window) = show_from_tray(app) {
                let _ = window.emit("open-settings", ());
            }
        }
        MENU_CHECK_UPDATES => {
            // Show the overlay so the banner can report the result, whatever it is.
            show_from_tray(app);
            updater::check_in_background(app, true);
        }
        MENU_LOG_FOLDER => logging::open_folder(app),
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

/// Shows and focuses the overlay with click-through off, so the panel is clickable. Only
/// from the tray: the player is outside the game then, so taking focus is fine (the
/// hotkey path never takes it).
fn show_from_tray(app: &AppHandle) -> Option<WebviewWindow> {
    let window = app.get_webview_window(OVERLAY)?;
    let state = app.state::<Arc<State>>();
    if state.click_through.swap(false, Ordering::SeqCst) {
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.emit("click-through", false);
    }
    overlay::show(&window, &state);
    let _ = window.set_focus();
    Some(window)
}
