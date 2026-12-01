//! The mini HUD (change `mini-hud`): a small second window for quick answers, so a hotkey
//! does not have to open the whole overlay.
//!
//! - The vendor search hotkey (F6) shows its result as a toast here for a couple of
//!   seconds; the overlay stays as it is.
//! - The price-check hotkey (F2, "Select item"), with **F2 opens: mini badge** (the
//!   default) and the overlay hidden, shows a badge near the cursor: the item's name, the
//!   gear arrow (better, about the same or worse than the slot's item,
//!   `upgrades::gear_trend`) and the price in Exalted or Divine Orbs with its source. A
//!   click on the badge, or the show/hide hotkey, opens the overlay on the same item: the
//!   overlay already received the press's `check` events while hidden.
//!
//! - The active guide (change `active-guide`, `active_guide.rs`) shows its prompts here: a
//!   one-line pill (two for a map's notes) at the top center of the game, with "see in the
//!   guide" when the prompt has one; it fades on its own and never takes the focus.
//!
//! The window (`hud` in `tauri.conf.json`) is transparent, always on top, not focusable
//! (a click on it never takes the focus from the game) and sized to what it shows; a
//! toast lets clicks through, the badge takes them. Nothing here sends input to the game
//! or reads the clipboard: the badge only shows what the press already read and priced
//! (the one Ctrl+C of ADR 0007 is the press's). The price comes from the press's own
//! lookup (`lib.rs`, `spawn_price`), in the league the pricer uses (the **League**
//! setting); the arrow only from memory (the build and the captured gear).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use domain::inventory::{COLUMNS, ROWS, ScreenRect};
use domain::{GearTrend, GearVerdict};
use item_parser::{Item, Rarity};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

use crate::overlay::{self, Rect};
use crate::{OVERLAY, State};

/// The HUD window (`tauri.conf.json`).
pub const HUD: &str = "hud";
/// What the HUD shows, for the HUD window and the overlay's live region.
const EVENT: &str = "hud";
/// The HUD is about to hide: the window fades out.
const FADE_EVENT: &str = "hud-fade";

/// Sizes in logical pixels (times the monitor's scale factor).
const BADGE_SIZE: (f64, f64) = (248.0, 56.0);
const TOAST_SIZE: (f64, f64) = (248.0, 40.0);
/// The guide pill's first size (the page then fits the window to it, `hud_guide_fit`).
const GUIDE_SIZE: (f64, f64) = (360.0, 30.0);
const GUIDE_SIZE_TWO_LINES: (f64, f64) = (380.0, 50.0);
/// The guide pill sits this far down the game's client area (a share of its height).
const GUIDE_TOP: f64 = 0.07;
/// Gap between the cursor and the HUD, in logical pixels.
const CURSOR_GAP: f64 = 22.0;

/// How long each view stays.
const TOAST_FOR: Duration = Duration::from_millis(2500);
const BADGE_FOR: Duration = Duration::from_secs(4);
/// A price that takes longer (a trade search behind the rate limiter) stops waiting here.
const LOADING_FOR: Duration = Duration::from_secs(15);
const FADE: Duration = Duration::from_millis(250);

/// A toast of a hotkey press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Toast {
    /// F6 filled the game's search box.
    Filled,
    NoBuild,
    /// No vendor search term is on.
    Empty,
    /// The keys could not be sent (for example a game running as administrator).
    Failed,
    /// Another key press was still running.
    Busy,
    /// The game was not the foreground window (or lost it during the press).
    NotGame,
    /// F2 read no Path of Exile item.
    NotAnItem,
    /// The inventory calibration was saved.
    Calibrated,
    /// A calibration waits for the inventory key.
    OpenInventory,
}

/// An amount in a currency unit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Amount {
    pub amount: f64,
    pub unit: String,
}

/// The badge's price.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BadgePrice {
    /// One unit (one item for gear).
    pub each: Amount,
    /// Items in the copied stack, and their total, for stackables of more than one.
    pub stack: Option<u32>,
    pub total: Option<Amount>,
    /// `pricing::Quote::source`: `trade`, `poe2scout`, `poe.ninja` or `pin`.
    pub source: String,
    pub league: String,
}

/// The badge of one F2 press.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Badge {
    /// The press's check id: a newer press replaces the badge.
    pub id: u64,
    pub name: String,
    pub rarity: Rarity,
    pub verdict: Option<GearVerdict>,
    pub price: Option<BadgePrice>,
    /// The price lookup is still running.
    pub loading: bool,
}

/// One remembered inventory cell's icon (`inventory.rs`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IconCell {
    pub column: u32,
    pub row: u32,
    pub trend: Option<GearTrend>,
    pub price: Option<Amount>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum View {
    Item(Badge),
    Toast {
        toast: Toast,
    },
    /// The icons over the inventory grid (the window covers the grid exactly).
    Inventory {
        columns: u32,
        rows: u32,
        cells: Vec<IconCell>,
    },
    /// The calibration targets over the game's client area (the window covers it):
    /// `step` 0 asks for the top-left cell, 1 for the bottom-right one.
    Calibrate {
        step: u8,
        #[serde(skip)]
        client: ScreenRect,
    },
    /// A prompt of the active guide (`active_guide.rs`).
    Guide(GuidePill),
}

/// One prompt of the active guide in the HUD.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GuidePill {
    /// A newer prompt replaces it; `hud_guide_fit` only fits this one.
    pub id: u64,
    pub prompt: guide::active::Prompt,
}

/// What the HUD shows, without the details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    Item,
    Toast,
    Inventory,
    Calibrate,
    Guide,
}

/// The event's payload: the view and the overlay's language (the HUD has no settings of
/// its own).
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    pub view: View,
    pub locale: Option<String>,
}

/// The HUD's state.
#[derive(Default)]
pub struct Hud {
    current: Mutex<Option<View>>,
    /// Bumped by every new hide timer, so only the latest one hides.
    timer: AtomicU64,
    /// The pointer is over the badge: it stays until the pointer leaves.
    held: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the HUD goes for a cursor at (`x`, `y`): below and to the right of it, flipped to
/// the other side near the right or bottom edge, always inside `monitor`.
pub fn near_cursor(x: i32, y: i32, monitor: Rect, scale: f64, size: (u32, u32)) -> (i32, i32) {
    let gap = (CURSOR_GAP * scale).round() as i64;
    let (x, y) = (i64::from(x), i64::from(y));
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let (left, top) = (i64::from(monitor.x), i64::from(monitor.y));
    let right = left + i64::from(monitor.width);
    let bottom = top + i64::from(monitor.height);
    let mut px = x + gap;
    if px + w > right {
        px = x - gap - w;
    }
    let mut py = y + gap;
    if py + h > bottom {
        py = y - gap - h;
    }
    let px = px.min(right - w).max(left);
    let py = py.min(bottom - h).max(top);
    (px as i32, py as i32)
}

/// Registers the HUD's state; the window starts hidden and lets clicks through.
pub fn init(app: &AppHandle) {
    app.manage(Hud::default());
    if let Some(w) = app.get_webview_window(HUD) {
        let _ = w.set_ignore_cursor_events(true);
    }
}

fn hud_state(app: &AppHandle) -> Option<tauri::State<'_, Hud>> {
    app.try_state::<Hud>()
}

fn locale(app: &AppHandle) -> Option<String> {
    app.try_state::<Arc<State>>()
        .and_then(|s| s.settings().ui_language)
}

fn emit(app: &AppHandle, view: &View) {
    let shown = Shown {
        view: view.clone(),
        locale: locale(app),
    };
    // To every window: the HUD draws it, the overlay keeps it in its live region.
    let _ = app.emit(EVENT, shown);
}

/// Places the window near the cursor, on the cursor's monitor (the game's: the player is
/// pointing at it), sized for `logical`, and shows it without taking the focus.
fn show_at_cursor(app: &AppHandle, logical: (f64, f64), clickable: bool) {
    // Only while Path of Exile 2 runs (`lifecycle`).
    if !crate::lifecycle::in_game(app) {
        return;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    let placed = app.cursor_position().ok().and_then(|c| {
        let monitor = app.monitor_from_point(c.x, c.y).ok().flatten()?;
        let scale = monitor.scale_factor();
        let size = (
            (logical.0 * scale).round() as u32,
            (logical.1 * scale).round() as u32,
        );
        let rect = Rect {
            x: monitor.position().x,
            y: monitor.position().y,
            width: monitor.size().width,
            height: monitor.size().height,
        };
        Some((near_cursor(c.x as i32, c.y as i32, rect, scale, size), size))
    });
    if let Some(((x, y), (w, h))) = placed {
        // Moved first, then sized: a move to a monitor with another scale makes Windows
        // rescale the window (as in `overlay.rs`).
        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.set_size(PhysicalSize::new(w, h));
    }
    let _ = window.set_ignore_cursor_events(!clickable);
    let _ = window.show();
}

/// Places the window over `rect` (physical pixels) and shows it without taking the focus.
fn show_over(app: &AppHandle, rect: ScreenRect, clickable: bool) {
    if !crate::lifecycle::in_game(app) {
        return;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
    let _ = window.set_size(PhysicalSize::new(rect.width, rect.height));
    let _ = window.set_ignore_cursor_events(!clickable);
    let _ = window.show();
}

fn set_view(app: &AppHandle, view: View) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    *lock(&hud.current) = Some(view.clone());
    hud.held.store(false, Ordering::SeqCst);
    emit(app, &view);
    true
}

/// What the HUD shows now.
pub fn showing(app: &AppHandle) -> Option<Showing> {
    let hud = hud_state(app)?;
    let current = lock(&hud.current);
    Some(match current.as_ref()? {
        View::Item(_) => Showing::Item,
        View::Toast { .. } => Showing::Toast,
        View::Inventory { .. } => Showing::Inventory,
        View::Calibrate { .. } => Showing::Calibrate,
        View::Guide(_) => Showing::Guide,
    })
}

/// The icons of the remembered cells over the inventory grid `grid`; clicks go through.
pub fn show_icons(app: &AppHandle, grid: ScreenRect, cells: Vec<IconCell>, hide_in: Duration) {
    if !set_view(
        app,
        View::Inventory {
            columns: COLUMNS,
            rows: ROWS,
            cells,
        },
    ) {
        return;
    }
    show_over(app, grid, false);
    hide_after(app, hide_in);
}

/// The calibration view over the game's client area, asking for cell `step`; it takes the
/// clicks (they never reach the game).
pub fn show_calibration(app: &AppHandle, client: ScreenRect, step: u8) {
    if !set_view(app, View::Calibrate { step, client }) {
        return;
    }
    if let Some(hud) = hud_state(app) {
        // Stays until the clicks, the cancel button, Escape or the calibration's timeout.
        hud.timer.fetch_add(1, Ordering::SeqCst);
    }
    show_over(app, client, true);
}

/// The client area of the running calibration view.
pub fn calibration_client(app: &AppHandle) -> Option<ScreenRect> {
    let hud = hud_state(app)?;
    match lock(&hud.current).as_ref()? {
        View::Calibrate { client, .. } => Some(*client),
        _ => None,
    }
}

/// Hides the HUD (a timer ran out, the overlay opened).
pub fn hide(app: &AppHandle) {
    if let Some(hud) = hud_state(app) {
        hud.timer.fetch_add(1, Ordering::SeqCst);
        hud.held.store(false, Ordering::SeqCst);
        *lock(&hud.current) = None;
    }
    if let Some(w) = app.get_webview_window(HUD) {
        let _ = w.set_ignore_cursor_events(true);
        let _ = w.hide();
    }
}

/// Hides the HUD `after` from now, with a short fade, unless something newer was shown,
/// another timer started or the pointer is over the badge.
fn hide_after(app: &AppHandle, after: Duration) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    let id = hud.timer.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(after).await;
        let still = |app: &AppHandle| {
            hud_state(app).is_some_and(|h| {
                h.timer.load(Ordering::SeqCst) == id && !h.held.load(Ordering::SeqCst)
            })
        };
        if !still(&app) {
            return;
        }
        let _ = app.emit_to(HUD, FADE_EVENT, ());
        sleep(FADE).await;
        if still(&app) {
            hide(&app);
        }
    });
}

async fn sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// Places the window at the top center of the game's client area (or of the cursor's
/// monitor when the game's area is unknown), sized for `logical`, without the focus.
fn show_top_center(app: &AppHandle, logical: (f64, f64), clickable: bool) {
    if !crate::lifecycle::in_game(app) {
        return;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    let area = crate::inventory::game::client_rect()
        .map(|c| (c.x, c.y, c.width, c.height))
        .or_else(|| {
            let c = app.cursor_position().ok()?;
            let m = app.monitor_from_point(c.x, c.y).ok().flatten()?;
            Some((
                m.position().x,
                m.position().y,
                m.size().width,
                m.size().height,
            ))
        });
    if let Some((x, y, width, height)) = area {
        let scale = app
            .monitor_from_point(f64::from(x), f64::from(y))
            .ok()
            .flatten()
            .map_or(1.0, |m| m.scale_factor());
        let (w, h) = (
            (logical.0 * scale).round() as u32,
            (logical.1 * scale).round() as u32,
        );
        let (px, py) = top_center(x, y, width, height, (w, h));
        let _ = window.set_position(PhysicalPosition::new(px, py));
        let _ = window.set_size(PhysicalSize::new(w, h));
    }
    let _ = window.set_ignore_cursor_events(!clickable);
    let _ = window.show();
}

/// Where a `size` window goes at the top center of an area (physical pixels).
pub fn top_center(x: i32, y: i32, width: u32, height: u32, size: (u32, u32)) -> (i32, i32) {
    let w = i64::from(size.0.min(width));
    let px = i64::from(x) + (i64::from(width) - w) / 2;
    let py = i64::from(y) + (f64::from(height) * GUIDE_TOP).round() as i64;
    (px as i32, py as i32)
}

/// Sets the guide's view unless the HUD shows something the player asked for (the F2
/// badge, the inventory icons, the calibration): the check and the change happen under one
/// lock, so a press never loses its badge to a prompt.
fn set_guide_view(app: &AppHandle, view: View) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    {
        let mut current = lock(&hud.current);
        if matches!(
            current.as_ref(),
            Some(View::Item(_) | View::Inventory { .. } | View::Calibrate { .. })
        ) {
            return false;
        }
        *current = Some(view.clone());
        hud.held.store(false, Ordering::SeqCst);
    }
    emit(app, &view);
    true
}

/// Shows an active guide prompt for `show_for`, then fades it. It takes clicks only when
/// it has "see in the guide". `false` (nothing shown) when the HUD is not ready, the game
/// is not running or the HUD shows the F2 badge, the inventory icons or the calibration.
pub fn guide(app: &AppHandle, id: u64, prompt: guide::active::Prompt, show_for: Duration) -> bool {
    if !crate::lifecycle::in_game(app) {
        return false;
    }
    let clickable = prompt.guide;
    let two_lines = matches!(prompt.body, guide::active::Body::Map { .. });
    if !set_guide_view(app, View::Guide(GuidePill { id, prompt })) {
        return false;
    }
    show_top_center(
        app,
        if two_lines {
            GUIDE_SIZE_TWO_LINES
        } else {
            GUIDE_SIZE
        },
        clickable,
    );
    hide_after(app, show_for);
    true
}

/// Shows a toast for a couple of seconds; clicks go through it.
pub fn toast(app: &AppHandle, toast: Toast) {
    if !set_view(app, View::Toast { toast }) {
        return;
    }
    show_at_cursor(app, TOAST_SIZE, false);
    hide_after(app, TOAST_FOR);
}

/// The badge of press `id` for `item`. `pricing`: the press looks up the price, which
/// arrives later ([`price`]). The arrow is computed from memory right after.
pub fn item(app: &AppHandle, state: &Arc<State>, item: &Item, id: u64, pricing: bool) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    let badge = Badge {
        id,
        name: item.name.clone().unwrap_or_else(|| item.base_type.clone()),
        rarity: item.rarity,
        verdict: None,
        price: None,
        loading: pricing,
    };
    let view = View::Item(badge);
    *lock(&hud.current) = Some(view.clone());
    hud.held.store(false, Ordering::SeqCst);
    emit(app, &view);
    show_at_cursor(app, BADGE_SIZE, true);
    hide_after(app, if pricing { LOADING_FOR } else { BADGE_FOR });

    let (app, state, item) = (app.clone(), state.clone(), item.clone());
    tauri::async_runtime::spawn(async move {
        let Some(verdict) = verdict(&state, &item).await else {
            return;
        };
        update(&app, id, |b| b.verdict = Some(verdict));
    });
}

/// The arrow for `item`: against the captured gear when a build is imported, else against
/// the build's items (which then are the captured gear). Memory only.
pub(crate) async fn verdict(state: &Arc<State>, item: &Item) -> Option<GearVerdict> {
    let (profile, _) = state.builds.profile_and_cost().await.ok().flatten()?;
    let equipped = if state.builds.has_code() {
        state
            .builds
            .gear_items()
            .map(|(items, _)| items)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let item = item.clone();
    tauri::async_runtime::spawn_blocking(move || upgrades::gear_trend(&profile, &equipped, &item))
        .await
        .ok()
        .flatten()
}

/// Changes the badge of press `id` when it is still the one shown, and sends it again.
fn update(app: &AppHandle, id: u64, change: impl FnOnce(&mut Badge)) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    let view = {
        let mut current = lock(&hud.current);
        let Some(View::Item(badge)) = current.as_mut() else {
            return false;
        };
        if badge.id != id {
            return false;
        }
        change(badge);
        View::Item(badge.clone())
    };
    emit(app, &view);
    true
}

/// The press's price arrived (`None`: no price). Amounts in Exalted Orbs, or Divine Orbs
/// from one divine up, at the pricer's rates; the quote's own unit when they are unknown.
pub fn price(
    app: &AppHandle,
    state: &Arc<State>,
    id: u64,
    quote: Option<pricing::Quote>,
    stack: Option<u32>,
) {
    let (app, state) = (app.clone(), state.clone());
    tauri::async_runtime::spawn(async move {
        let price = match quote {
            Some(q) => {
                let each = in_ex_or_div(&state, q.value, &q.unit).await;
                let stack = stack.filter(|n| *n > 1);
                let total = match stack {
                    Some(n) => Some(in_ex_or_div(&state, q.value * f64::from(n), &q.unit).await),
                    None => None,
                };
                Some(BadgePrice {
                    each,
                    stack,
                    total,
                    source: q.source,
                    league: q.league,
                })
            }
            None => None,
        };
        if let Some(p) = &price {
            crate::inventory::set_price(&app, id, &p.each);
        }
        if update(&app, id, |b| {
            b.price = price;
            b.loading = false;
        }) {
            hide_after(&app, BADGE_FOR);
        }
    });
}

async fn in_ex_or_div(state: &State, value: f64, unit: &str) -> Amount {
    const EX: &str = "Exalted Orb";
    const DIV: &str = "Divine Orb";
    if let Ok(div) = state.pricer.convert(value, unit, DIV).await
        && div >= 1.0
    {
        return Amount {
            amount: div,
            unit: DIV.into(),
        };
    }
    match state.pricer.convert(value, unit, EX).await {
        Ok(ex) => Amount {
            amount: ex,
            unit: EX.into(),
        },
        Err(_) => Amount {
            amount: value,
            unit: unit.into(),
        },
    }
}

/// Whether a press in mini mode looks the price up even with "Check the price" off: only
/// the poe2scout and poe.ninja prices (currency, gems, other stackables), never a trade
/// search (rares, magic, normal and uniques go to trade; they need the setting on).
pub fn prices_without_trade(item: &Item) -> bool {
    !matches!(
        item.rarity,
        Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique
    )
}

/// Whether a press shows the badge instead of the overlay: the setting says so and the
/// overlay is hidden (an open overlay shows the item itself).
pub fn wanted(state: &State, overlay_visible: bool) -> bool {
    state.settings().f2_opens == crate::settings::F2Opens::Mini && !overlay_visible
}

/// What the HUD shows now, for a HUD page that loaded after the event.
#[tauri::command]
pub fn get_hud(app: AppHandle) -> Option<Shown> {
    let view = lock(&hud_state(&app)?.current).clone()?;
    Some(Shown {
        view,
        locale: locale(&app),
    })
}

/// A click on the badge: the overlay opens on the badge's item (it already holds it), never
/// taking the focus from the game; the HUD hides.
#[tauri::command]
pub fn hud_open(app: AppHandle) {
    hide(&app);
    if let (Some(window), Some(state)) = (
        app.get_webview_window(OVERLAY),
        app.try_state::<Arc<State>>(),
    ) {
        overlay::show(&window, &state);
    }
}

/// A click on the guide pill's "see in the guide": the overlay opens on the Guide tab
/// (`open-guide` event), never taking the focus from the game; the HUD hides.
#[tauri::command]
pub fn hud_open_guide(app: AppHandle) {
    hide(&app);
    if let (Some(window), Some(state)) = (
        app.get_webview_window(OVERLAY),
        app.try_state::<Arc<State>>(),
    ) {
        overlay::show(&window, &state);
        let _ = app.emit_to(OVERLAY, "open-guide", ());
    }
}

/// The guide pill's drawn size (logical pixels): the window takes it, keeping its top
/// center, so no empty part of it covers the game. Only for the pill `id` still shown.
#[tauri::command]
pub fn hud_guide_fit(app: AppHandle, id: u64, width: f64, height: f64) {
    let Some(hud) = hud_state(&app) else {
        return;
    };
    if !matches!(lock(&hud.current).as_ref(), Some(View::Guide(g)) if g.id == id) {
        return;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let (w, h) = (
        (width.min(900.0) * scale).ceil() as u32,
        (height.min(200.0) * scale).ceil() as u32,
    );
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    let x = pos.x + (i64::from(size.width) - i64::from(w)) as i32 / 2;
    let _ = window.set_size(PhysicalSize::new(w, h));
    let _ = window.set_position(PhysicalPosition::new(x, pos.y));
}

/// The pointer entered (`true`) or left the badge: the badge stays while the pointer is on
/// it, and hides a few seconds after it leaves.
#[tauri::command]
pub fn hud_hold(app: AppHandle, hold: bool) {
    let Some(hud) = hud_state(&app) else {
        return;
    };
    if lock(&hud.current).is_none() {
        return;
    }
    hud.held.store(hold, Ordering::SeqCst);
    if hold {
        hud.timer.fetch_add(1, Ordering::SeqCst);
    } else {
        hide_after(&app, BADGE_FOR);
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

    #[test]
    fn below_right_of_the_cursor() {
        assert_eq!(near_cursor(800, 400, FHD, 1.0, (248, 56)), (822, 422));
        // 150%: the gap scales too.
        assert_eq!(near_cursor(800, 400, FHD, 1.5, (372, 84)), (833, 433));
    }

    #[test]
    fn flips_at_the_right_and_bottom_edges() {
        assert_eq!(
            near_cursor(1900, 1070, FHD, 1.0, (248, 56)),
            (1900 - 22 - 248, 1070 - 22 - 56)
        );
    }

    #[test]
    fn stays_on_the_cursor_monitor() {
        let left = Rect {
            x: -2560,
            y: 0,
            width: 2560,
            height: 1440,
        };
        let (x, y) = near_cursor(-10, 5, left, 1.0, (248, 56));
        assert!(x >= -2560 && x + 248 <= 0, "{x}");
        assert_eq!(y, 27);
        // Tiny monitor: clamped inside.
        let tiny = Rect {
            x: 0,
            y: 0,
            width: 200,
            height: 50,
        };
        assert_eq!(near_cursor(100, 25, tiny, 1.0, (248, 56)), (0, 0));
    }

    #[test]
    fn guide_pill_at_the_top_center_of_the_game() {
        assert_eq!(top_center(0, 0, 1920, 1080, (360, 30)), (780, 76));
        // A window on a second monitor to the left, and a pill wider than the area.
        assert_eq!(top_center(-2560, 0, 2560, 1440, (400, 30)), (-1480, 101));
        assert_eq!(top_center(10, 10, 200, 100, (360, 30)), (10, 17));
    }

    #[test]
    fn guide_pill_json_shape() {
        let view = View::Guide(GuidePill {
            id: 4,
            prompt: guide::active::Prompt {
                key: "zone:clearfell".into(),
                category: guide::active::Category::Zone,
                guide: true,
                body: guide::active::Body::Town {
                    area: "Clearfell Encampment".into(),
                    next: Some("Clearfell".into()),
                },
            },
        });
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["kind"], "guide");
        assert_eq!(json["prompt"]["body"]["kind"], "town");
        assert_eq!(json["prompt"]["category"], "zone");
    }

    #[test]
    fn only_trade_rarities_wait_for_the_setting() {
        let text = "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 3/20\n";
        let orb = item_parser::parse(text).unwrap();
        assert!(prices_without_trade(&orb));
        let ring =
            "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81\n";
        assert!(!prices_without_trade(&item_parser::parse(ring).unwrap()));
    }

    #[test]
    fn badge_json_shape() {
        let view = View::Item(Badge {
            id: 3,
            name: "Exalted Orb".into(),
            rarity: Rarity::Currency,
            verdict: None,
            price: Some(BadgePrice {
                each: Amount {
                    amount: 1.0,
                    unit: "Exalted Orb".into(),
                },
                stack: Some(3),
                total: Some(Amount {
                    amount: 3.0,
                    unit: "Exalted Orb".into(),
                }),
                source: "poe.ninja".into(),
                league: "Standard".into(),
            }),
            loading: false,
        });
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["kind"], "item");
        assert_eq!(json["price"]["total"]["amount"], 3.0);
        assert_eq!(
            serde_json::to_value(View::Toast {
                toast: Toast::NotGame
            })
            .unwrap(),
            serde_json::json!({"kind": "toast", "toast": "not_game"})
        );
    }
}
