//! Inventory icons (change `mini-hud`, part C): the items the player pressed the Select item
//! hotkey on, remembered at their inventory cell, and shown back as the mini HUD's arrow and
//! a short price on those cells when the player opens the inventory.
//!
//! An F2 press on a grid cell remembers the item however the inventory opened (its key,
//! the stash, a vendor); a ground label in that area is a rare bogus cell, replaced by the
//! next press there. The inventory key toggles only whether the icons are visible
//! (`domain::inventory::Panel`): exiled never guesses whether the inventory is open, so a
//! drift lasts at most the icons' 30 s. Each key decision is logged at debug level (the
//! decision only, never the key: ADR 0012), each remembered item and each showing of the
//! icons at info level with a count; `apply` names the configured key (a setting).
//!
//! Policy (CLAUDE.md, ADRs 0007 and 0012):
//! - Nothing is read from the game or the screen. A cell is computed from the cursor
//!   position at the moment of the player's own F2 press, the game window's client area and
//!   the inventory layout (`domain::inventory`); the item is the one that press already
//!   copied (its one Ctrl+C). No hover, no scan, no other clipboard read.
//! - The inventory key (default `I`) is only observed, with a passive low-level keyboard
//!   hook that always passes every key on (`CallNextHookEx`, never a non-zero return): the
//!   game gets it untouched. It is not a registered hotkey (that would take the key from the
//!   game). The hook forwards only that key and Escape, only their first key-down (not the
//!   auto-repeat) and never injected keys; no other key leaves the hook procedure and none
//!   is logged or stored. It runs only while Path of Exile 2 runs and the **Inventory
//!   icons** setting is on, and a forwarded key does something only with the game in front.
//! - Nothing is ever sent to the game.
//!
//! Remembered items live in memory, per league and character (the game log's, when the
//! log is on), and are forgotten when the game closes or on **Clear**.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use domain::GearTrend;
use domain::inventory::{
    self as geo, Calibration, Cell, ICONS_FOR, Panel, Remembered, ScreenRect, Toggle,
};
use item_parser::Item;
use tauri::{AppHandle, Manager};

use crate::hud::{self, Amount};
use crate::{OVERLAY, State, settings};

/// How long a calibration waits for the inventory key and then for the two clicks.
const CALIBRATION_FOR: Duration = Duration::from_secs(90);

/// What is remembered about an item.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The press's check id: its arrow and price arrive later.
    pub id: u64,
    pub trend: Option<GearTrend>,
    pub price: Option<Amount>,
}

type Key = (Option<String>, Option<String>);

#[derive(Default)]
pub struct Inventory {
    entries: Mutex<HashMap<Key, Vec<Remembered<Entry>>>>,
    /// The calibration is waiting for the inventory key (then for the clicks), until then.
    calibrating: Mutex<Option<Instant>>,
    /// The first click of a running calibration, and the client area it was made on.
    first_click: Mutex<Option<(ScreenRect, (i32, i32))>>,
    /// Bumped by each calibration, so an old timeout does not end a new one.
    calibration_id: AtomicU64,
    watching: AtomicBool,
    /// Held while the hook is started or stopped, so the last game start, game end or
    /// settings save always wins (`apply`).
    applying: Mutex<()>,
    /// Whether the icons are visible ([`Panel`]), the one state the inventory key toggles.
    /// A Select item press never touches it.
    panel: Mutex<Panel>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn inventory(app: &AppHandle) -> Option<tauri::State<'_, Inventory>> {
    app.try_state::<Inventory>()
}

/// League (the pricer's) and character (the game log's, when it knows one).
fn key(state: &State) -> Key {
    let character = match state.game_log.status() {
        crate::game_log::LogStatus::Watching(s) => s.progress.character,
        _ => None,
    };
    (state.pricer.current_league(), character)
}

/// Same value for the same item. Stackables also by cell: two stacks of the same currency
/// are two entries.
fn identity(item: &Item, cell: Cell) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    item.name.hash(&mut h);
    item.base_type.hash(&mut h);
    item.item_level.hash(&mut h);
    for line in item.modifiers.iter().flat_map(|m| m.lines.iter()) {
        line.text.hash(&mut h);
    }
    if item.stack_size.is_some() {
        cell.hash(&mut h);
    }
    h.finish()
}

pub fn init(app: &AppHandle) {
    app.manage(Inventory::default());
}

/// Where an F2 press happened: the game's client area and the cursor, taken the moment
/// the hotkey fires, before the capture and before any exiled window shows. Taken later,
/// the overlay (shown or brought up by the press) or the badge can be in front, so the game
/// is no longer the foreground window and the press would be lost.
#[derive(Debug, Clone, Copy)]
pub struct PressSpot {
    client: ScreenRect,
    cursor: (f64, f64),
}

/// The press's [`PressSpot`], when the icons are on and the game is in front.
pub fn press_spot(app: &AppHandle, state: &State) -> Option<PressSpot> {
    if !state.settings().inventory_icons {
        return None;
    }
    let Some(client) = game::client_rect() else {
        log::info!("inventory: press not remembered: the game is not in front");
        return None;
    };
    let Ok(cursor) = app.cursor_position() else {
        log::info!("inventory: press not remembered: no cursor position");
        return None;
    };
    Some(PressSpot {
        client,
        cursor: (cursor.x, cursor.y),
    })
}

/// The F2 press `id` read `item`: remembers it at the inventory cell under the cursor at
/// the press (`spot`), when it was on the inventory grid. Its arrow is computed from memory
/// right after; its price comes with the press's price lookup ([`set_price`]).
pub fn remember(
    app: &AppHandle,
    state: &Arc<State>,
    spot: Option<PressSpot>,
    item: &Item,
    id: u64,
) {
    let settings = state.settings();
    let (Some(spot), true) = (spot, settings.inventory_icons) else {
        return;
    };
    let Some(inv) = inventory(app) else {
        return;
    };
    let grid = geo::grid(spot.client, &settings.inventory_calibration);
    let Some(cell) = grid.cell_at(spot.cursor.0, spot.cursor.1) else {
        // Where it was, relative to the client area, so a layout or calibration that does
        // not line up shows in the log.
        log::info!(
            "inventory: press not remembered: off the grid ({:.0}, {:.0} in {}x{}, {})",
            spot.cursor.0 - f64::from(spot.client.x),
            spot.cursor.1 - f64::from(spot.client.y),
            spot.client.width,
            spot.client.height,
            if settings
                .inventory_calibration
                .iter()
                .any(|c| (c.client_width, c.client_height)
                    == (spot.client.width, spot.client.height))
            {
                "calibrated"
            } else {
                "default layout"
            }
        );
        return;
    };
    let entry = Remembered {
        cell,
        identity: identity(item, cell),
        data: Entry {
            id,
            trend: None,
            price: None,
        },
    };
    let count = {
        let mut entries = lock(&inv.entries);
        let list = entries.entry(key(state)).or_default();
        geo::remember(list, entry);
        list.len()
    };
    log::info!(
        "inventory: item remembered at cell ({}, {}); {count} remembered",
        cell.column,
        cell.row
    );
    let (app, state, item) = (app.clone(), state.clone(), item.clone());
    tauri::async_runtime::spawn(async move {
        if let Some(v) = hud::verdict(&state, &item).await {
            update(&app, id, |e| e.trend = Some(v.trend));
        }
    });
}

fn update(app: &AppHandle, id: u64, change: impl FnOnce(&mut Entry)) {
    let Some(inv) = inventory(app) else {
        return;
    };
    let mut entries = lock(&inv.entries);
    if let Some(e) = entries
        .values_mut()
        .flatten()
        .find(|e| e.data.id == id)
        .map(|e| &mut e.data)
    {
        change(e);
    }
}

/// The price of press `id` arrived (one unit).
pub fn set_price(app: &AppHandle, id: u64, price: &Amount) {
    update(app, id, |e| e.price = Some(price.clone()));
}

/// Forgets every remembered item (**Clear**, and when the game closes).
pub fn forget_all(app: &AppHandle) {
    if let Some(inv) = inventory(app) {
        lock(&inv.entries).clear();
    }
}

/// Starts or stops observing the inventory key: only while the game runs and the setting
/// is on. Called at the game's start and end and when the settings change.
///
/// Every caller (game start, game end, settings save) goes through here under one lock and
/// reads the settings and the game state inside it, after the caller changed them: two
/// calls racing can no longer leave the hook on with the setting off or the game gone.
pub fn apply(app: &AppHandle) {
    let (Some(state), Some(inv)) = (app.try_state::<Arc<State>>(), inventory(app)) else {
        return;
    };
    let _one_at_a_time = lock(&inv.applying);
    let settings = state.settings();
    let key = hotkey::watch::watched_key(
        settings.inventory_icons,
        crate::lifecycle::in_game(app),
        &settings.inventory_key,
    );
    inv.watching.store(key.is_some(), Ordering::SeqCst);
    match key.and_then(hotkey::watch::key_name) {
        Some(name) => log::info!("inventory icons: watching the inventory key {name}"),
        None => log::info!(
            "inventory icons: not watching ({})",
            if !settings.inventory_icons {
                "icons off"
            } else if !crate::lifecycle::in_game(app) {
                "game not running"
            } else {
                "unusable key"
            }
        ),
    }
    match key {
        Some(vk) => game::watch(app, vk),
        None => game::unwatch(),
    }
}

/// The game is gone (`lifecycle` already set it so): the hook stops through [`apply`] and
/// the session's items are forgotten.
pub fn exited(app: &AppHandle) {
    apply(app);
    forget_all(app);
    if let Some(inv) = inventory(app) {
        *lock(&inv.calibrating) = None;
        *lock(&inv.first_click) = None;
        lock(&inv.panel).hide();
    }
}

/// A watched key went down (from the hook's thread, never the hook procedure itself).
fn on_key(app: &AppHandle, vk: u16) {
    let Some(inv) = inventory(app) else {
        return;
    };
    if !inv.watching.load(Ordering::SeqCst) || !crate::lifecycle::in_game(app) {
        log::debug!("inventory key event: ignored, not watching");
        return;
    }
    if !crate::capture::game_is_foreground() {
        log::debug!("inventory key event: ignored, the game is not in front");
        return;
    }
    let showing = hud::showing(app);
    if vk == hotkey::watch::VK_ESCAPE {
        // Escape closes the game's panels, the inventory included.
        log::debug!("inventory key event: escape, icons hidden");
        lock(&inv.panel).hide();
        if matches!(
            showing,
            Some(hud::Showing::Inventory | hud::Showing::Calibrate)
        ) {
            hud::hide(app);
            *lock(&inv.calibrating) = None;
            *lock(&inv.first_click) = None;
        }
        return;
    }
    let Some(client) = game::client_rect() else {
        log::debug!("inventory key event: ignored, no game window");
        return;
    };
    let now = Instant::now();
    // The icons are not on the screen (their timer ran out, a badge or a toast replaced
    // them, Clear): the next press shows them.
    if showing != Some(hud::Showing::Inventory) {
        lock(&inv.panel).hide();
    }
    let calibrating = lock(&inv.calibrating).is_some_and(|until| now < until);
    if calibrating {
        log::debug!("inventory key event: calibrating");
        if showing != Some(hud::Showing::Calibrate) {
            *lock(&inv.first_click) = None;
            hud::show_calibration(app, client, 0);
        }
        return;
    }
    // The key toggles the icons.
    let toggle = lock(&inv.panel).key(now);
    log::debug!("inventory key event: icons {toggle:?}");
    if toggle == Toggle::Hide {
        if showing == Some(hud::Showing::Inventory) {
            hud::hide(app);
        }
        return;
    }
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let settings = state.settings();
    let cells: Vec<hud::IconCell> = lock(&inv.entries)
        .get(&key(&state))
        .map(|entries| {
            // Every remembered cell, even one without an arrow or a price yet (no build,
            // the price lookup failed or is off): the HUD marks it, so the player sees it
            // was remembered.
            entries
                .iter()
                .map(|e| hud::IconCell {
                    column: e.cell.column,
                    row: e.cell.row,
                    trend: e.data.trend,
                    price: e.data.price.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    if cells.is_empty() {
        log::debug!("inventory key event: no item remembered, nothing to show");
        lock(&inv.panel).hide();
        return;
    }
    let grid = geo::grid(client, &settings.inventory_calibration);
    log::info!("inventory: icons shown on {} cells", cells.len());
    hud::show_icons(app, grid.rect(), cells, ICONS_FOR);
}

/// **Calibrate** in the settings: the overlay hides and the next inventory key press (the
/// inventory open, the game in front) shows the two click targets over the game.
#[tauri::command]
pub fn inventory_calibrate_start(app: AppHandle) -> Result<(), String> {
    let inv = inventory(&app).ok_or("not ready")?;
    if !inv.watching.load(Ordering::SeqCst) {
        return Err("inventory_icons_off".into());
    }
    let id = inv.calibration_id.fetch_add(1, Ordering::SeqCst) + 1;
    *lock(&inv.calibrating) = Some(Instant::now() + CALIBRATION_FOR);
    *lock(&inv.first_click) = None;
    if let Some(window) = app.get_webview_window(OVERLAY) {
        let _ = crate::overlay::hide(&window);
    }
    hud::toast(&app, hud::Toast::OpenInventory);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(CALIBRATION_FOR)).await;
        // Ends this calibration even when its flag was already cleared (a failed save):
        // the view never stays over the game.
        if let Some(inv) = inventory(&app2)
            && inv.calibration_id.load(Ordering::SeqCst) == id
        {
            *lock(&inv.calibrating) = None;
            *lock(&inv.first_click) = None;
            if hud::showing(&app2) == Some(hud::Showing::Calibrate) {
                hud::hide(&app2);
            }
        }
    });
    Ok(())
}

/// A click on the calibration view, in physical pixels from the client area's top-left
/// corner (the view covers it exactly). The second click saves the calibration of this
/// client size.
#[tauri::command]
pub async fn inventory_calibrate_click(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    x: i32,
    y: i32,
) -> Result<bool, String> {
    let inv = inventory(&app).ok_or("not ready")?;
    let client = hud::calibration_client(&app).ok_or("no calibration running")?;
    let first = lock(&inv.first_click).take();
    let Some((first_client, first)) = first.filter(|(c, _)| *c == client) else {
        *lock(&inv.first_click) = Some((client, (x, y)));
        hud::show_calibration(&app, client, 1);
        return Ok(false);
    };
    let Some(calibration) = Calibration::from_clicks(first_client, first, (x, y)) else {
        // A slip: start over from the first cell.
        hud::show_calibration(&app, client, 0);
        return Ok(false);
    };
    *lock(&inv.calibrating) = None;
    if let Err(e) = save_calibration(state.inner(), Some(calibration), client).await {
        // The view must not stay over the game waiting for clicks that do nothing.
        hud::hide(&app);
        log::warn!("could not save the inventory calibration: {e}");
        return Err(e);
    }
    hud::toast(&app, hud::Toast::Calibrated);
    Ok(true)
}

/// The calibration view's cancel button.
#[tauri::command]
pub fn inventory_calibrate_cancel(app: AppHandle) {
    if let Some(inv) = inventory(&app) {
        *lock(&inv.calibrating) = None;
        *lock(&inv.first_click) = None;
    }
    if hud::showing(&app) == Some(hud::Showing::Calibrate) {
        hud::hide(&app);
    }
}

/// **Use the default layout**: forgets every calibration.
#[tauri::command]
pub async fn inventory_calibration_reset(
    state: tauri::State<'_, Arc<State>>,
) -> Result<(), String> {
    let state = state.inner().clone();
    let _guard = state.save_lock.lock().await;
    let mut next = state.settings();
    next.inventory_calibration.clear();
    write(&state, next).await
}

/// **Clear**: forgets the remembered items.
#[tauri::command]
pub fn inventory_clear(app: AppHandle) {
    forget_all(&app);
    if hud::showing(&app) == Some(hud::Showing::Inventory) {
        hud::hide(&app);
    }
}

/// Number of remembered items of the current league and character, for the settings.
#[tauri::command]
pub fn inventory_count(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> usize {
    inventory(&app).map_or(0, |inv| {
        lock(&inv.entries)
            .get(&key(state.inner()))
            .map_or(0, Vec::len)
    })
}

async fn save_calibration(
    state: &Arc<State>,
    calibration: Option<Calibration>,
    client: ScreenRect,
) -> Result<(), String> {
    let _guard = state.save_lock.lock().await;
    let mut next = state.settings();
    next.inventory_calibration
        .retain(|c| (c.client_width, c.client_height) != (client.width, client.height));
    next.inventory_calibration.extend(calibration);
    write(state, next).await
}

/// Writes `next` to `settings.json` (the caller holds the save lock) and keeps it.
async fn write(state: &Arc<State>, next: settings::Settings) -> Result<(), String> {
    let file = state.settings_file.clone();
    let to_save = next.clone();
    tauri::async_runtime::spawn_blocking(move || settings::save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;
    *state
        .settings
        .write()
        .unwrap_or_else(PoisonError::into_inner) = next;
    Ok(())
}

/// The game window and the passive key hook (Windows only).
pub(crate) mod game {
    use super::*;

    /// The game's client area, when Path of Exile 2 is the foreground window.
    pub fn client_rect() -> Option<ScreenRect> {
        #[cfg(windows)]
        {
            win::client_rect()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn watch(app: &AppHandle, vk: u16) {
        #[cfg(windows)]
        win::watch(app, vk);
        #[cfg(not(windows))]
        let _ = (app, vk);
    }

    pub fn unwatch() {
        #[cfg(windows)]
        win::unwatch();
    }

    #[cfg(windows)]
    mod win {
        use std::sync::OnceLock;
        use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
        use std::sync::mpsc::{SyncSender, sync_channel};

        use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
        use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CallNextHookEx, GetClientRect, GetForegroundWindow, GetMessageW, HC_ACTION,
            KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PostThreadMessageW, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
        };

        use super::super::{AppHandle, ScreenRect, on_key};
        use hotkey::watch::VK_ESCAPE;

        pub fn client_rect() -> Option<ScreenRect> {
            if !crate::capture::game_is_foreground() {
                return None;
            }
            // SAFETY: no arguments; returns a window handle or null.
            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.is_null() {
                return None;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let mut origin = POINT { x: 0, y: 0 };
            // SAFETY: `hwnd` is a window handle (a stale one makes the calls fail) and both
            // out pointers are valid locals.
            let ok = unsafe {
                GetClientRect(hwnd, &mut rect) != 0 && ClientToScreen(hwnd, &mut origin) != 0
            };
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            (ok && width > 0 && height > 0).then_some(ScreenRect {
                x: origin.x,
                y: origin.y,
                width: width as u32,
                height: height as u32,
            })
        }

        /// The inventory key's virtual-key code (0 = none).
        static KEY: AtomicU16 = AtomicU16::new(0);
        static KEY_DOWN: AtomicBool = AtomicBool::new(false);
        static ESC_DOWN: AtomicBool = AtomicBool::new(false);
        /// The hook thread's id while it runs ([`STARTING`] while it starts, 0 = none).
        static THREAD: AtomicU32 = AtomicU32::new(0);
        const STARTING: u32 = u32::MAX;
        /// Keys from the hook to the thread that acts on them.
        static TX: OnceLock<SyncSender<u16>> = OnceLock::new();

        /// The hook procedure: looks at the key and always passes it on. Only the inventory
        /// key and Escape, only their first key-down, never injected keys, leave it, through
        /// a non-blocking send.
        unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            if code == HC_ACTION as i32 && lparam != 0 {
                // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, `lparam` points to a
                // KBDLLHOOKSTRUCT valid for the duration of the call.
                let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
                let vk = kb.vkCode as u16;
                let held = if vk == VK_ESCAPE {
                    Some(&ESC_DOWN)
                } else if vk != 0 && vk == KEY.load(Ordering::Relaxed) {
                    Some(&KEY_DOWN)
                } else {
                    None
                };
                if let Some(held) = held
                    && kb.flags & LLKHF_INJECTED == 0
                {
                    let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                    if !down {
                        held.store(false, Ordering::Relaxed);
                    } else if !held.swap(true, Ordering::Relaxed)
                        && let Some(tx) = TX.get()
                    {
                        let _ = tx.try_send(vk);
                    }
                }
            }
            // SAFETY: passes the event on unchanged, as every hook must; the key is never
            // swallowed.
            unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
        }

        pub fn watch(app: &AppHandle, vk: u16) {
            KEY.store(vk, Ordering::SeqCst);
            // A key-up missed while the hook was off (or the key changed) must not swallow
            // the next press as a repeat.
            KEY_DOWN.store(false, Ordering::SeqCst);
            ESC_DOWN.store(false, Ordering::SeqCst);
            TX.get_or_init(|| {
                let (tx, rx) = sync_channel::<u16>(8);
                let app = app.clone();
                std::thread::Builder::new()
                    .name("inventory-key".into())
                    .spawn(move || {
                        while let Ok(vk) = rx.recv() {
                            on_key(&app, vk);
                        }
                    })
                    .ok();
                tx
            });
            if THREAD
                .compare_exchange(0, STARTING, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }
            let spawned = std::thread::Builder::new()
                .name("inventory-hook".into())
                .spawn(|| {
                    // SAFETY: a low-level keyboard hook for every thread of the desktop, on
                    // this thread's message loop; `hook` lives for the whole program.
                    let handle = unsafe {
                        SetWindowsHookExW(
                            WH_KEYBOARD_LL,
                            Some(hook),
                            GetModuleHandleW(std::ptr::null()),
                            0,
                        )
                    };
                    if handle.is_null() {
                        let _ = THREAD.compare_exchange(
                            STARTING,
                            0,
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        );
                        log::warn!("could not observe the inventory key");
                        return;
                    }
                    // SAFETY: no arguments.
                    let id = unsafe { GetCurrentThreadId() };
                    // Stopped while starting: unhook right away.
                    if THREAD
                        .compare_exchange(STARTING, id, Ordering::SeqCst, Ordering::SeqCst)
                        .is_err()
                    {
                        // SAFETY: the handle this thread installed.
                        unsafe { UnhookWindowsHookEx(handle) };
                        return;
                    }
                    log::info!("observing the inventory key (passive)");
                    // SAFETY: `MSG` is plain data; zeroed is a valid value.
                    let mut msg: MSG = unsafe { std::mem::zeroed() };
                    // SAFETY: `msg` is a valid out pointer; the loop ends on WM_QUIT (0) or
                    // an error (-1).
                    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {}
                    // SAFETY: the handle this thread installed.
                    unsafe { UnhookWindowsHookEx(handle) };
                    log::info!("stopped observing the inventory key");
                });
            if let Err(e) = spawned {
                THREAD.store(0, Ordering::SeqCst);
                log::warn!("could not start the inventory key thread: {e}");
            }
        }

        pub fn unwatch() {
            KEY.store(0, Ordering::SeqCst);
            let thread = THREAD.swap(0, Ordering::SeqCst);
            if thread != 0 && thread != STARTING {
                // SAFETY: posts WM_QUIT to the hook thread's queue; a gone thread fails.
                unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
            }
        }
    }
}
