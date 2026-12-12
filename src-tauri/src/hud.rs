//! The mini HUD (change `mini-hud`): a small second window for quick answers, so a hotkey
//! does not have to open the whole overlay.
//!
//! - The vendor search hotkey (F6) shows its result as a toast here for a couple of
//!   seconds; the overlay stays as it is.
//! - The price-check hotkey (F2, "Select item"), with **F2 opens: mini badge** (the
//!   default) and the overlay hidden, shows a compact pill near the cursor: exiled's eye
//!   (a click opens the item in exiled), the gear arrow (better, about the same or worse
//!   than the slot's item, `upgrades::gear_trend`) and the short price in Exalted or
//!   Divine Orbs (one unit for a stack). The name, the source and a stack's total are in
//!   its tooltip. A click on the pill, or the show/hide hotkey, opens the overlay on the
//!   same item: the overlay already received the press's `check` events while hidden.
//!
//! - The active guide (change `active-guide`, `active_guide.rs`) shows its prompts here: a
//!   one-line pill (two for a map's notes) at the top center of the game, with "see in the
//!   guide" when the prompt has one; it fades on its own and never takes the focus.
//!
//! The window (`hud` in `tauri.conf.json`) is transparent, always on top, not focusable
//! (a click on it never takes the focus from the game) and sized to what it shows: the
//! pill's page reports its drawn size (`hud_fit`) and the window takes exactly that, so
//! nothing invisible blocks a click. A toast lets clicks through, the pill takes them.
//! The pill goes below and to the right of the cursor, or, for a press on the inventory
//! grid, just outside the grid under the pressed cell, so it never covers the item or the
//! cells around it. Nothing here sends input to the game
//! or reads the clipboard: the badge only shows what the press already read and priced
//! (the one Ctrl+C of ADR 0007 is the press's). The price comes from the press's own
//! lookup (`lib.rs`, `spawn_price`), in the league the pricer uses (the **League**
//! setting); the arrow only from memory (the build and the captured gear).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use domain::guide_window::{self as gw, GuideLayout, GuideWindow};
use domain::inventory::{Area, ScreenRect};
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
const TOAST_SIZE: (f64, f64) = (248.0, 40.0);
/// The pill's size until its page reports the drawn one (`hud_fit`); the window lets clicks
/// through until then.
const PILL_START: (f64, f64) = (96.0, 24.0);
/// The sizes `hud_fit` accepts: an eye alone up to a long price at a large text size.
const PILL_MIN: (f64, f64) = (20.0, 16.0);
const PILL_MAX: (f64, f64) = (240.0, 40.0);
/// The guide pill's size until the page reports its drawn one (`hud_guide_fit`); the window
/// stays hidden until then (or [`GUIDE_SHOW_ANYWAY`]), so the player never sees a resize.
const GUIDE_SIZE: (f64, f64) = (440.0, 40.0);
/// The vertical panel's size until the page reports its drawn one.
const PANEL_SIZE: (f64, f64) = (300.0, 240.0);
/// The largest guide pill the page may report (logical pixels): a long line, and the
/// title with every highlight of a busy zone (the vertical panel lists them all).
const GUIDE_MAX: (f64, f64) = (1200.0, gw::MAX_VERTICAL_HEIGHT);
/// The "which character?" question's size until the page reports its drawn one
/// (`hud_pick_fit`), and the largest it may report (change `auto-reconfirm-character`).
const PICK_SIZE: (f64, f64) = (280.0, 220.0);
const PICK_MAX: (f64, f64) = (420.0, 480.0);
/// Where the question's top edge goes, as a share of the game's height (below the zone
/// name banner, like the guide pill).
const PICK_TOP: f64 = 0.2;
/// A pill whose size never arrives is shown at its first size after this long.
const GUIDE_SHOW_ANYWAY: Duration = Duration::from_millis(500);
/// Room added to the measured width, so a subpixel difference never cuts the last letter.
const GUIDE_SLACK: f64 = 6.0;
/// Safety net: at most this many window moves or resizes of the HUD per second; past it
/// they are skipped and a warning is logged (a resize loop would make the game stutter).
const MAX_WINDOW_OPS_PER_SEC: u32 = 20;
/// The same safety net while the player drags the guide window (one move per frame the
/// page sends, at most this many per second).
const MAX_DRAG_OPS_PER_SEC: u32 = 60;

/// How long each view stays.
pub(crate) const TOAST_FOR: Duration = Duration::from_millis(2500);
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
    /// The equipped values hotkey turned the values on, or off.
    ValuesOn,
    ValuesOff,
    /// The zone guide hotkey with the active guide (or the game log) off.
    GuideOff,
    /// The zone guide hotkey where the guide has nothing (a hideout, an unknown area).
    GuideNothing,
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

/// One icon over the inventory panel (`inventory.rs`): a remembered item at a grid cell or
/// an equipment slot, or an equipped slot priced by the Build view's captured gear.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Icon {
    /// The F2 press whose stored result a click opens (`inventory_open`).
    pub id: Option<u64>,
    /// The equipped slot (PoB name) a captured gear price is shown on: a click opens the
    /// Build view.
    pub slot: Option<String>,
    /// The cell or slot, in percent of the window (left, top, width, height).
    pub area: [f64; 4],
    /// The place is an equipment slot.
    pub equipped: bool,
    pub trend: Option<GearTrend>,
    pub price: Option<Amount>,
}

/// Where `place` (physical pixels) is in the window over `window`, in percent.
pub fn percent_of(window: ScreenRect, place: Area) -> [f64; 4] {
    let (w, h) = (
        f64::from(window.width.max(1)),
        f64::from(window.height.max(1)),
    );
    [
        (place.left - f64::from(window.x)) / w * 100.0,
        (place.top - f64::from(window.y)) / h * 100.0,
        place.width / w * 100.0,
        place.height / h * 100.0,
    ]
}

/// The most icons a window reports for hit-testing (`hud_icons_fit`): 60 cells and the
/// equipment slots, with room to spare.
const MAX_ICON_HITS: usize = 128;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum View {
    Item(Badge),
    Toast {
        toast: Toast,
    },
    /// The icons over the inventory panel (the window covers the equipment and the grid;
    /// only the icons take clicks).
    Inventory {
        icons: Vec<Icon>,
        /// A hotkey's word drawn over the icons for a moment (the equipped values hotkey's
        /// "Values: on/off" while the panel is open), so the icons never wait behind a toast.
        notice: Option<Toast>,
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
    /// "Which character?" after a login the first zone did not recognize
    /// (`character_prompt.rs`, change `auto-reconfirm-character`).
    Pick(PickPrompt),
}

/// The in-game "which character?" question: the player's own characters only (saved
/// profiles of the league), never another player's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickPrompt {
    /// The login it asks about (`Progress::switches`): a newer login is a new question.
    pub id: u64,
    /// Most recently played first.
    pub choices: Vec<PickChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickChoice {
    pub name: String,
    pub class: String,
    pub level: Option<u32>,
    /// The login's first zone is this character's last one (the picker's suggestion).
    pub here: bool,
}

/// One prompt of the active guide in the HUD.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GuidePill {
    /// A newer prompt replaces it; `hud_guide_fit` only fits this one.
    pub id: u64,
    pub prompt: guide::active::Prompt,
    /// The pill or the vertical panel (change `guide-window`).
    pub layout: GuideLayout,
    /// The player unlocked it to move it (and to resize the panel).
    pub unlocked: bool,
}

/// What the HUD shows, without the details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    Item,
    Toast,
    Inventory,
    Calibrate,
    Guide,
    Pick,
}

/// The event's payload: the view and the overlay's language (the HUD has no settings of
/// its own).
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    pub view: View,
    pub locale: Option<String>,
}

/// Where the pill of the current press goes, kept so the window can be placed again when
/// the page reports the pill's drawn size: at the cursor read at the press, inside the game
/// window on the cursor's monitor (`domain::placement`, change `gear-equipped-only`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Anchor {
    /// Physical pixels: the game's client area on the cursor's monitor, else the monitor.
    bounds: ScreenRect,
    scale: f64,
    /// The cursor at the press, physical pixels.
    cursor: (i32, i32),
}

impl Anchor {
    fn place(&self, size: (u32, u32)) -> (i32, i32) {
        domain::placement::near_cursor(self.cursor, self.bounds, self.scale, size)
    }
}

/// Where the window of a pill goes and how big it is (physical pixels), and whether it
/// takes clicks (only once its drawn size is known).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placed {
    position: (i32, i32),
    size: (u32, u32),
    clickable: bool,
}

/// The current pill's anchor and drawn size. They arrive in either order: the anchor when
/// the press shows the pill, the size when the page reports it (`hud_fit`). Each one
/// places the window with what is known so far, so a size that comes first is kept until
/// the anchor lands (an unread cursor), and the window never stays click-through at the
/// first size.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct PillFit {
    id: u64,
    anchor: Option<Anchor>,
    /// Logical pixels, already within a pill's bounds.
    size: Option<(f64, f64)>,
}

impl PillFit {
    /// The anchor of press `id` is known (`None`: the cursor or monitor could not be read).
    fn anchor(&mut self, id: u64, anchor: Option<Anchor>) -> Option<Placed> {
        if self.id != id {
            *self = Self {
                id,
                ..Self::default()
            };
        }
        self.anchor = anchor;
        self.placed()
    }

    /// The page drew the pill of press `id` at `size` (logical pixels, bounded). Ignored
    /// for another press: the anchor is stored before the page hears of a pill, so a size
    /// of another id is an older press's, and must not drop a newer press's anchor.
    fn size(&mut self, id: u64, size: (f64, f64)) -> Option<Placed> {
        if self.id != id {
            return None;
        }
        self.size = Some(size);
        self.placed()
    }

    fn placed(&self) -> Option<Placed> {
        let anchor = self.anchor?;
        let size = physical(self.size.unwrap_or(PILL_START), anchor.scale);
        Some(Placed {
            position: anchor.place(size),
            size,
            clickable: self.size.is_some(),
        })
    }
}

/// Counts the HUD window's moves and resizes per second (the safety net of
/// [`MAX_WINDOW_OPS_PER_SEC`]).
#[derive(Debug, Default)]
struct OpBudget {
    since: Option<Instant>,
    count: u32,
    warned: bool,
}

impl OpBudget {
    /// Whether one more window operation is allowed at `now`; `Err(count)` the first time a
    /// second goes over the limit (to log once), `Ok(false)` for the rest of that second.
    fn take(&mut self, now: Instant, limit: u32) -> Result<bool, u32> {
        let fresh = self
            .since
            .is_none_or(|s| now.saturating_duration_since(s) >= Duration::from_secs(1));
        if fresh {
            *self = Self {
                since: Some(now),
                count: 0,
                warned: false,
            };
        }
        self.count += 1;
        if self.count <= limit {
            return Ok(true);
        }
        if self.warned {
            Ok(false)
        } else {
            self.warned = true;
            Err(self.count)
        }
    }
}

/// Where the guide window goes: the game's client area (or the monitor), the saved place
/// in it and the layout (change `guide-window`), and the scale. Set when the pill is shown;
/// the pill is fitted (sized to its drawn size) at most once.
#[derive(Debug, Clone, Copy, PartialEq)]
struct GuidePlace {
    id: u64,
    /// Physical pixels.
    area: ScreenRect,
    /// The layout, the place and the panel's height (from `settings.json`).
    window: GuideWindow,
    scale: f64,
    clickable: bool,
    fitted: bool,
    shown: bool,
    /// Where its window was last put (position, size; physical pixels).
    rect: ((i32, i32), (u32, u32)),
    /// The drawn size reported once by the page (logical pixels): width, height with the
    /// short list, height with every highlight. Expanding reuses it (no new measure).
    measured: Option<(f64, f64, f64)>,
    /// The player opened the list (the height the window should have).
    expanded: bool,
}

/// A pill's fit moved the window after a newer pill replaced it (its check passed, then the
/// newer prompt came before the move): the newer pill's window rect, to put back. `None`
/// when the move was still the current pill's, or no pill is shown.
fn stale_move(current: Option<&GuidePlace>, moved_for: u64) -> Option<((i32, i32), (u32, u32))> {
    current.filter(|p| p.id != moved_for).map(|p| p.rect)
}

impl GuidePlace {
    /// The window's position and size for a pill drawn `width` × `height` logical pixels
    /// (the vertical panel: its content's height, or the height the player chose): at the
    /// saved place (`domain::guide_window::place`), inside the area, with a little slack on
    /// the width.
    fn fit(&self, width: f64, height: f64) -> ((i32, i32), (u32, u32)) {
        let (aw, ah) = (
            f64::from(self.area.width.max(1)),
            f64::from(self.area.height.max(1)),
        );
        let height = match self.window.layout {
            GuideLayout::Horizontal => height,
            GuideLayout::Vertical => self.window.panel_height(height),
        };
        let w = ((width + GUIDE_SLACK) * self.scale).ceil().clamp(1.0, aw) as u32;
        let h = (height * self.scale).ceil().clamp(1.0, ah) as u32;
        (gw::place(self.window.anchor(), self.area, (w, h)), (w, h))
    }
}

/// Where the "which character?" question goes: centered in the game's client area, its top
/// at [`PICK_TOP`] of the height. Fitted once to the drawn size, shown once.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PickPlace {
    id: u64,
    /// Physical pixels.
    area: ScreenRect,
    scale: f64,
    fitted: bool,
    shown: bool,
}

impl PickPlace {
    /// The window for a question drawn `width` × `height` logical pixels (bounded).
    fn fit(&self, width: f64, height: f64) -> ((i32, i32), (u32, u32)) {
        let bound = |v: f64, max: f64| {
            if v.is_finite() {
                v.ceil().clamp(1.0, max)
            } else {
                max
            }
        };
        let (w, h) = physical(
            (bound(width, PICK_MAX.0), bound(height, PICK_MAX.1)),
            self.scale,
        );
        let (w, h) = (
            w.min(self.area.width.max(1)),
            h.min(self.area.height.max(1)),
        );
        let x = self.area.x + ((i64::from(self.area.width) - i64::from(w)) / 2) as i32;
        let below = (f64::from(self.area.height) * PICK_TOP).round() as i32;
        let room = self.area.height.saturating_sub(h) as i32;
        let y = self.area.y + below.min(room).max(0);
        ((x, y), (w, h))
    }
}

/// A drag of the guide window that is under way (change `guide-window`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    id: u64,
    resize: bool,
    /// The pointer where it started (logical pixels, the page's `screenX`/`screenY`).
    from: (f64, f64),
    /// The window where it started (physical pixels).
    start: ((i32, i32), (u32, u32)),
}

/// The HUD's state.
#[derive(Default)]
pub struct Hud {
    current: Mutex<Option<View>>,
    /// Where the current pill goes and its drawn size (reset for the other views).
    pill: Mutex<PillFit>,
    /// Bumped by every new hide timer, so only the latest one hides.
    timer: AtomicU64,
    /// The pointer is over the badge: it stays until the pointer leaves.
    held: AtomicBool,
    /// The guide pill's place (reset by any other view).
    guide: Mutex<Option<GuidePlace>>,
    /// The "which character?" question's place (reset by any other view).
    pick: Mutex<Option<PickPlace>>,
    /// Window moves and resizes this second.
    ops: Mutex<OpBudget>,
    /// The same for the player's drag of the guide window.
    drag_ops: Mutex<OpBudget>,
    /// The guide window is unlocked to be moved (change `guide-window`); locked again
    /// when it hides.
    guide_unlocked: AtomicBool,
    /// The drag under way, if any.
    drag: Mutex<Option<Drag>>,
    /// The icons view's window (physical pixels) and the drawn icons in it, for the hit test
    /// that lets only the icons take clicks (`hud_icons_fit`, [`icon_hit`]).
    icons: Mutex<IconHits>,
    /// The window takes clicks now (only tracked for the icons view, to call the window
    /// once per change).
    clickable: AtomicBool,
}

/// The icons window's place and its icons' rectangles, in physical pixels.
#[derive(Debug, Default, Clone, PartialEq)]
struct IconHits {
    window: Option<ScreenRect>,
    hits: Vec<Area>,
}

impl IconHits {
    fn hit(&self, x: f64, y: f64) -> bool {
        self.window.is_some() && self.hits.iter().any(|a| a.contains(x, y))
    }
}

/// The page's icon rectangles (CSS pixels from the window's corner, `scale` physical
/// pixels each) on the screen, without what is not finite, empty or outside the window.
fn icon_areas(window: ScreenRect, scale: f64, rects: &[[f64; 4]]) -> Vec<Area> {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    rects
        .iter()
        .take(MAX_ICON_HITS)
        .filter(|r| r.iter().all(|v| v.is_finite()) && r[2] > 0.0 && r[3] > 0.0)
        .map(|[x, y, w, h]| Area {
            left: f64::from(window.x) + x * scale,
            top: f64::from(window.y) + y * scale,
            width: w * scale,
            height: h * scale,
        })
        .filter(|a| {
            let win = Area {
                left: f64::from(window.x),
                top: f64::from(window.y),
                width: f64::from(window.width),
                height: f64::from(window.height),
            };
            win.contains(a.left, a.top)
        })
        .collect()
}

/// Moves and sizes the HUD window, skipping what is already so (a no-op move or resize of a
/// topmost window still makes the compositor redraw over the game) and what goes over the
/// per-second budget. `false` when the budget dropped it (the window is not there).
fn move_window(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    pos: (i32, i32),
    size: (u32, u32),
) -> bool {
    let same_pos = window.outer_position().is_ok_and(|p| (p.x, p.y) == pos);
    let same_size = window
        .inner_size()
        .is_ok_and(|s| (s.width, s.height) == size);
    if same_pos && same_size {
        return true;
    }
    if let Some(hud) = hud_state(app) {
        match lock(&hud.ops).take(Instant::now(), MAX_WINDOW_OPS_PER_SEC) {
            Ok(true) => {}
            Ok(false) => return false,
            Err(count) => {
                log::warn!(
                    "mini HUD: {count} window moves in one second, skipping the rest of it \
                     (limit {MAX_WINDOW_OPS_PER_SEC})"
                );
                return false;
            }
        }
    }
    // Moved first, then sized: a move to a monitor with another scale makes Windows
    // rescale the window (as in `overlay.rs`).
    if !same_pos {
        let _ = window.set_position(PhysicalPosition::new(pos.0, pos.1));
    }
    if !same_size {
        let _ = window.set_size(PhysicalSize::new(size.0, size.1));
    }
    true
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the HUD goes for a cursor at (`x`, `y`) on `monitor` (`domain::placement`).
pub fn near_cursor(x: i32, y: i32, monitor: Rect, scale: f64, size: (u32, u32)) -> (i32, i32) {
    domain::placement::near_cursor((x, y), screen(monitor), scale, size)
}

fn screen(r: Rect) -> ScreenRect {
    ScreenRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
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
/// pointing at it), sized for `logical`, and shows it without taking the focus; clicks go
/// through (toasts).
fn show_at_cursor(app: &AppHandle, logical: (f64, f64)) {
    // Only while Path of Exile 2 runs (`lifecycle`).
    if !crate::lifecycle::shown(app) {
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
        move_window(app, &window, (x, y), (w, h));
    }
    let _ = window.set_ignore_cursor_events(true);
    let _ = window.show();
}

/// Where the pill of a press goes: at `cursor`, the position read at the press (physical
/// pixels; read now when the press had none), inside the game window on its monitor. The
/// cursor is not read again after the copy: the player may have moved it during the wait.
/// `None` when the cursor or its monitor cannot be read.
fn pill_anchor(app: &AppHandle, press: Option<((f64, f64), ScreenRect)>) -> Option<Anchor> {
    let ((x, y), client) = match press {
        Some((c, client)) => (c, Some(client)),
        // The game was not in front at the press (no read then): the cursor now.
        None => {
            let c = app.cursor_position().ok()?;
            ((c.x, c.y), None)
        }
    };
    let monitor = app.monitor_from_point(x, y).ok().flatten()?;
    let monitor_rect = ScreenRect {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width,
        height: monitor.size().height,
    };
    Some(Anchor {
        bounds: domain::placement::bounds(monitor_rect, client),
        scale: monitor.scale_factor(),
        cursor: (x.round() as i32, y.round() as i32),
    })
}

/// Moves and sizes the pill's window (never under a lock: window calls wait for the main
/// thread, which runs the commands).
fn place_pill(app: &AppHandle, placed: Placed) {
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    move_window(app, &window, placed.position, placed.size);
    let _ = window.set_ignore_cursor_events(!placed.clickable);
}

fn physical(logical: (f64, f64), scale: f64) -> (u32, u32) {
    domain::placement::physical(logical, scale)
}

/// The pill's drawn size in logical pixels, kept within the sizes a pill can have.
fn pill_size(width: f64, height: f64) -> (f64, f64) {
    let fit = |v: f64, min: f64, max: f64| {
        if v.is_finite() {
            v.ceil().clamp(min, max)
        } else {
            min
        }
    };
    (
        fit(width, PILL_MIN.0, PILL_MAX.0),
        fit(height, PILL_MIN.1, PILL_MAX.1),
    )
}

/// Places the window over `rect` (physical pixels) and shows it without taking the focus.
fn show_over(app: &AppHandle, rect: ScreenRect, clickable: bool) {
    if !crate::lifecycle::shown(app) {
        return;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    move_window(app, &window, (rect.x, rect.y), (rect.width, rect.height));
    let _ = window.set_ignore_cursor_events(!clickable);
    let _ = window.show();
}

fn set_view(app: &AppHandle, view: View) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    let was_badge = matches!(
        lock(&hud.current).replace(view.clone()),
        Some(View::Item(_))
    );
    // Another view replaces an F2 badge: its result ends, and a bag icon with it.
    if was_badge && !matches!(view, View::Item(_)) {
        crate::inventory::forget_bag(app);
    }
    *lock(&hud.pill) = PillFit::default();
    *lock(&hud.guide) = None;
    *lock(&hud.pick) = None;
    *lock(&hud.icons) = IconHits::default();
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
        View::Pick(_) => Showing::Pick,
    })
}

/// The icons over the inventory panel, the window over `area` (the equipment and the
/// grid). No timer: `inventory.rs` hides them when the panel closes. The window lets clicks
/// through until the page reports where its icons are (`hud_icons_fit`); then only a cursor
/// on an icon makes it take clicks ([`set_icons_clickable`]).
pub fn show_icons(app: &AppHandle, area: ScreenRect, icons: Vec<Icon>, notice: Option<Toast>) {
    if !crate::lifecycle::shown(app) {
        return;
    }
    if !set_view(app, View::Inventory { icons, notice }) {
        return;
    }
    if let Some(hud) = hud_state(app) {
        // No older view's timer hides the icons.
        hud.timer.fetch_add(1, Ordering::SeqCst);
        lock(&hud.icons).window = Some(area);
        hud.clickable.store(false, Ordering::SeqCst);
    }
    show_over(app, area, false);
}

/// Whether the screen point (`x`, `y`, physical pixels) is on one of the icons shown.
pub fn icon_hit(app: &AppHandle, x: f64, y: f64) -> bool {
    hud_state(app).is_some_and(|h| {
        matches!(lock(&h.current).as_ref(), Some(View::Inventory { .. }))
            && lock(&h.icons).hit(x, y)
    })
}

/// The icons window takes clicks (`true`: the cursor is on an icon) or lets them through to
/// the game. The window is not focusable (`WS_EX_NOACTIVATE`): a click on an icon never
/// activates it, the game stays the foreground window.
pub fn set_icons_clickable(app: &AppHandle, clickable: bool) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    if !matches!(lock(&hud.current).as_ref(), Some(View::Inventory { .. })) {
        return;
    }
    if hud.clickable.swap(clickable, Ordering::SeqCst) == clickable {
        return;
    }
    if let Some(w) = app.get_webview_window(HUD) {
        let _ = w.set_ignore_cursor_events(!clickable);
    }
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
        *lock(&hud.pill) = PillFit::default();
        *lock(&hud.guide) = None;
        *lock(&hud.pick) = None;
        *lock(&hud.icons) = IconHits::default();
        hud.clickable.store(false, Ordering::SeqCst);
        // The guide window locks again: it never stays movable once gone.
        hud.guide_unlocked.store(false, Ordering::SeqCst);
        *lock(&hud.drag) = None;
    }
    if let Some(w) = app.get_webview_window(HUD) {
        let _ = w.set_ignore_cursor_events(true);
        let _ = w.hide();
    }
    // A persistent guide prompt the badge or a toast covered comes back.
    crate::active_guide::hud_free(app);
}

/// The game was minimized (`lifecycle`, change `overlay-follows-minimize`): the window
/// hides and the view stays, so the restore brings it back as it was ([`resume`]); the
/// view's own timers keep running. `true` when the HUD was on screen or about to show (a
/// guide pill waiting for its size).
pub fn suspend(app: &AppHandle) -> bool {
    let has_view = hud_state(app).is_some_and(|h| lock(&h.current).is_some());
    let Some(w) = app.get_webview_window(HUD) else {
        return false;
    };
    let visible = w.is_visible().unwrap_or(false);
    if visible {
        let _ = w.hide();
    }
    visible || has_view
}

/// The HUD still has something to show after a minimize: its view did not time out (a
/// badge, the icons) or is a guide pill that was already shown. A toast never comes back
/// (its place, at the cursor of its press, is stale); its timer clears it.
pub fn resumable(app: &AppHandle) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    let current = lock(&hud.current);
    match current.as_ref() {
        None => false,
        Some(View::Guide(_)) => lock(&hud.guide).is_some_and(|p| p.shown),
        Some(View::Pick(_)) => lock(&hud.pick).is_some_and(|p| p.shown),
        // A toast is placed at the cursor of its press: stale after a minimize.
        Some(View::Toast { .. }) => false,
        Some(_) => true,
    }
}

/// The game is back: the window shows again where it was, with its view (the HUD is not
/// focusable, so it never takes the focus). No move or resize: the op budget is untouched.
pub fn resume(app: &AppHandle) {
    if resumable(app)
        && let Some(w) = app.get_webview_window(HUD)
    {
        let _ = w.show();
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
            // The badge fading ends its F2 result: a bag icon goes with it (change
            // `gear-equipped-only`). Before the view is cleared, so the panel poll never
            // draws the old bag icon in between.
            if showing(&app) == Some(Showing::Item) {
                crate::inventory::forget_bag(&app);
            }
            hide(&app);
        }
    });
}

async fn sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// The game's client area (or the cursor's monitor when it is unknown) and its scale.
fn guide_area(app: &AppHandle) -> Option<(i32, i32, u32, u32, f64)> {
    let (x, y, width, height) = crate::inventory::game::client_rect()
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
        })?;
    let scale = app
        .monitor_from_point(f64::from(x), f64::from(y))
        .ok()
        .flatten()
        .map_or(1.0, |m| m.scale_factor());
    Some((x, y, width, height, scale))
}

/// The guide window's settings (layout, place, panel height).
fn guide_window(app: &AppHandle) -> GuideWindow {
    app.try_state::<Arc<State>>()
        .map(|s| s.settings().guide_window)
        .unwrap_or_default()
}

/// Sets the guide's view (without telling the page: the caller places the window first,
/// then [`emit`]s) unless the HUD shows something the player asked for (the F2
/// badge, the inventory icons, the calibration): the check and the change happen under one
/// lock, so a press never loses its badge to a prompt.
fn set_guide_view(app: &AppHandle, view: View, place: GuidePlace) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    {
        let mut current = lock(&hud.current);
        // The "which character?" question too: the guide's marks wait for the answer.
        if matches!(
            current.as_ref(),
            Some(View::Item(_) | View::Inventory { .. } | View::Calibrate { .. } | View::Pick(_))
        ) {
            return false;
        }
        *current = Some(view.clone());
        *lock(&hud.pill) = PillFit::default();
        *lock(&hud.guide) = Some(place);
        hud.held.store(false, Ordering::SeqCst);
        // An older view's hide timer must not hide a prompt that stays.
        hud.timer.fetch_add(1, Ordering::SeqCst);
    }
    true
}

/// Shows an active guide prompt until the player marks it done or dismisses it, or the
/// guide closes it ([`hide_guide`]): no timer. The window is placed at its first size while
/// hidden and shown once the page reports the pill's drawn size (`hud_guide_fit`, once per
/// pill), or after [`GUIDE_SHOW_ANYWAY`]: the player never sees it resize. It takes clicks
/// (✓, ✕, "see in the guide") on the pill only: the window is exactly the pill. `false`
/// (nothing shown) when the HUD is not ready, the game is not running or the HUD shows the
/// F2 badge, the inventory icons or the calibration.
pub fn guide(app: &AppHandle, id: u64, prompt: guide::active::Prompt) -> bool {
    if !crate::lifecycle::shown(app) {
        return false;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return false;
    };
    let Some((x, y, width, height, scale)) = guide_area(app) else {
        return false;
    };
    let area = ScreenRect {
        x,
        y,
        width,
        height,
    };
    let window_settings = guide_window(app);
    let layout = window_settings.layout;
    // The first size of the layout (`GuidePill.svelte`), at the saved place, until the page
    // reports the drawn one.
    let first = match layout {
        GuideLayout::Horizontal => GUIDE_SIZE,
        GuideLayout::Vertical => PANEL_SIZE,
    };
    let size = physical(first, scale);
    let size = (size.0.min(width), size.1.min(height));
    let (px, py) = gw::place(window_settings.anchor(), area, size);
    let place = GuidePlace {
        id,
        area,
        window: window_settings,
        scale,
        clickable: true,
        fitted: false,
        shown: false,
        rect: ((px, py), size),
        measured: None,
        expanded: false,
    };
    let unlocked = hud_state(app).is_some_and(|h| h.guide_unlocked.load(Ordering::SeqCst));
    let view = View::Guide(GuidePill {
        id,
        prompt,
        layout,
        unlocked,
    });
    if !set_guide_view(app, view.clone(), place) {
        return false;
    }
    // A drag of the previous pill ends with it.
    if let Some(h) = hud_state(app) {
        *lock(&h.drag) = None;
    }
    // Hidden, click-through and placed at the first size BEFORE the page hears of the pill:
    // its size report (`hud_guide_fit`) can then only come after, and never be undone here.
    let _ = window.hide();
    let _ = window.set_ignore_cursor_events(true);
    move_window(app, &window, (px, py), size);
    log::debug!("active guide: prompt {id} placed, waiting for its size");
    emit(app, &view);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(GUIDE_SHOW_ANYWAY).await;
        show_guide_window(&app, id);
    });
    true
}

/// The id of the guide pill on screen (`None`: the HUD shows something else or nothing).
pub fn guide_id(app: &AppHandle) -> Option<u64> {
    let hud = hud_state(app)?;
    match lock(&hud.current).as_ref()? {
        View::Guide(g) => Some(g.id),
        _ => None,
    }
}

/// Replaces the content of the guide pill `id` on screen (a tick in the Guide tab): same
/// id, so the page keeps its pill and does not measure again; the window is not touched.
pub fn update_guide(app: &AppHandle, id: u64, prompt: guide::active::Prompt) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    let view = {
        let mut current = lock(&hud.current);
        match current.as_mut() {
            Some(View::Guide(g)) if g.id == id => {
                g.prompt = prompt;
                View::Guide(g.clone())
            }
            _ => return,
        }
    };
    emit(app, &view);
}

/// Closes the guide pill `id` with its fade (no-op when the HUD shows something else).
pub fn hide_guide(app: &AppHandle, id: u64) {
    if guide_id(app) == Some(id) {
        hide_after(app, Duration::ZERO);
    }
}

/// Shows the guide pill `id`'s window, once (no-op when it is gone or already shown).
fn show_guide_window(app: &AppHandle, id: u64) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    let clickable = {
        let mut place = lock(&hud.guide);
        match place.as_mut() {
            Some(p) if p.id == id && !p.shown => {
                p.shown = true;
                p.clickable
            }
            _ => return,
        }
    };
    if crate::lifecycle::shown(app)
        && let Some(window) = app.get_webview_window(HUD)
    {
        // Shown by the fallback too: ✓ and ✕ must be reachable (the prompt has no timer).
        let _ = window.set_ignore_cursor_events(!clickable);
        let _ = window.show();
    }
}

/// Shows the "which character?" question (change `auto-reconfirm-character`) until the
/// player answers or dismisses it, or the log proves a character ([`hide_pick`]): no timer.
/// Like the guide pill, it is placed at its first size while hidden and shown once the page
/// reports its drawn size (`hud_pick_fit`) or after [`GUIDE_SHOW_ANYWAY`]; the window is
/// exactly the question and takes its clicks, never the focus (the HUD is not focusable).
/// `false` when the game is not on screen or the HUD shows the F2 badge, the inventory icons
/// or the calibration (they go first; the question comes back when they leave). A guide pill
/// gives way to it.
pub fn pick(app: &AppHandle, prompt: PickPrompt) -> bool {
    if !crate::lifecycle::shown(app) {
        return false;
    }
    let (Some(hud), Some(window)) = (hud_state(app), app.get_webview_window(HUD)) else {
        return false;
    };
    let Some((x, y, width, height, scale)) = guide_area(app) else {
        return false;
    };
    let id = prompt.id;
    let place = PickPlace {
        id,
        area: ScreenRect {
            x,
            y,
            width,
            height,
        },
        scale,
        fitted: false,
        shown: false,
    };
    let view = View::Pick(prompt);
    {
        let mut current = lock(&hud.current);
        // Already asking about this login (two pumps at once): keep it as it is placed.
        if matches!(current.as_ref(), Some(View::Pick(p)) if p.id == id) {
            return true;
        }
        if matches!(
            current.as_ref(),
            Some(View::Item(_) | View::Inventory { .. } | View::Calibrate { .. })
        ) {
            return false;
        }
        *current = Some(view.clone());
        *lock(&hud.pill) = PillFit::default();
        *lock(&hud.guide) = None;
        *lock(&hud.pick) = Some(place);
        hud.held.store(false, Ordering::SeqCst);
        // An older view's hide timer must not hide the question.
        hud.timer.fetch_add(1, Ordering::SeqCst);
        *lock(&hud.drag) = None;
    }
    let (pos, size) = place.fit(PICK_SIZE.0, PICK_SIZE.1);
    let _ = window.hide();
    let _ = window.set_ignore_cursor_events(true);
    move_window(app, &window, pos, size);
    emit(app, &view);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(GUIDE_SHOW_ANYWAY).await;
        show_pick_window(&app, id);
    });
    true
}

/// Closes the "which character?" question at once (no-op when the HUD shows something
/// else).
pub fn hide_pick(app: &AppHandle) {
    if showing(app) == Some(Showing::Pick) {
        hide(app);
    }
}

/// Shows the question `id`'s window, once, taking clicks.
fn show_pick_window(app: &AppHandle, id: u64) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    {
        let mut place = lock(&hud.pick);
        match place.as_mut() {
            Some(p) if p.id == id && !p.shown => p.shown = true,
            _ => return,
        }
    }
    if crate::lifecycle::shown(app)
        && let Some(window) = app.get_webview_window(HUD)
    {
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.show();
    }
}

/// The question's drawn size (logical pixels): the window takes it once and shows.
/// Ignored for another question, one already fitted, or a size that is not usable, so a
/// re-render never starts a resize loop.
#[tauri::command]
pub fn hud_pick_fit(app: AppHandle, id: u64, width: f64, height: f64) {
    let Some(hud) = hud_state(&app) else {
        return;
    };
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return;
    }
    let rect = {
        let mut place = lock(&hud.pick);
        match place.as_mut() {
            Some(p) if p.id == id && !p.fitted => {
                p.fitted = true;
                p.fit(width, height)
            }
            _ => return,
        }
    };
    if let Some(window) = app.get_webview_window(HUD) {
        move_window(&app, &window, rect.0, rect.1);
    }
    show_pick_window(&app, id);
}

/// Shows a toast for a couple of seconds; clicks go through it.
pub fn toast(app: &AppHandle, toast: Toast) {
    if !set_view(app, View::Toast { toast }) {
        return;
    }
    show_at_cursor(app, TOAST_SIZE);
    hide_after(app, TOAST_FOR);
}

/// The badge of press `id` for `item`. `pricing`: the press looks up the price, which
/// arrives later ([`price`]). The arrow is computed from memory right after.
/// `press`: the cursor and the game's client area read at the press (physical pixels), for
/// the pill's place.
pub fn item(
    app: &AppHandle,
    state: &Arc<State>,
    item: &Item,
    id: u64,
    pricing: bool,
    press: Option<((f64, f64), ScreenRect)>,
) {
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
    // The anchor is stored before the page hears of the pill, so its `hud_fit` always finds
    // it; a size that still comes first is kept by `PillFit`.
    let in_game = crate::lifecycle::shown(app);
    let anchor = if in_game {
        pill_anchor(app, press)
    } else {
        None
    };
    *lock(&hud.current) = Some(view.clone());
    *lock(&hud.guide) = None;
    let placed = lock(&hud.pill).anchor(id, anchor);
    hud.held.store(false, Ordering::SeqCst);
    if let Some(placed) = placed {
        place_pill(app, placed);
    }
    emit(app, &view);
    // Only while Path of Exile 2 runs (`lifecycle`).
    if in_game && let Some(window) = app.get_webview_window(HUD) {
        if placed.is_none() {
            let _ = window.set_ignore_cursor_events(true);
        }
        let _ = window.show();
    }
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

/// The pill of press `id` is drawn `width` × `height` logical pixels: the window takes
/// exactly that size, placed again at the pill's anchor (or as soon as the anchor is
/// known), and takes clicks from now on.
/// Ignored for another press or view; the size is kept within a pill's bounds.
#[tauri::command]
pub fn hud_fit(app: AppHandle, id: u64, width: f64, height: f64) {
    let Some(hud) = hud_state(&app) else {
        return;
    };
    if !matches!(lock(&hud.current).as_ref(), Some(View::Item(b)) if b.id == id) {
        return;
    }
    // Without the anchor yet, the size is kept and the anchor places the window with it.
    let placed = lock(&hud.pill).size(id, pill_size(width, height));
    if let Some(placed) = placed {
        place_pill(&app, placed);
    }
}

/// The icons page drew its icons at `rects` (CSS pixels from the window's top-left corner:
/// x, y, width, height): only those take clicks. Bounded and checked: not finite, empty or
/// outside the window is dropped.
#[tauri::command]
pub fn hud_icons_fit(app: AppHandle, rects: Vec<[f64; 4]>) {
    let Some(hud) = hud_state(&app) else {
        return;
    };
    if !matches!(lock(&hud.current).as_ref(), Some(View::Inventory { .. })) {
        return;
    }
    let Some(window) = lock(&hud.icons).window else {
        return;
    };
    let scale = app
        .get_webview_window(HUD)
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    lock(&hud.icons).hits = icon_areas(window, scale, &rects);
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

/// The guide pill's drawn size (logical pixels): the window takes it once, centered on the
/// pill's anchor, and shows. Idempotent: ignored for another pill, for a pill already
/// fitted, and for a size that is not usable, so a re-render can never start a resize loop.
/// A move the per-second budget dropped is tried again a second later.
/// `expanded_height`: the pill's height with every highlight shown (the "+N" list), kept
/// for [`hud_guide_expand`]; the height itself when missing.
#[tauri::command]
pub fn hud_guide_fit(
    app: AppHandle,
    id: u64,
    width: f64,
    height: f64,
    expanded_height: Option<f64>,
) {
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return;
    }
    let expanded = expanded_height
        .filter(|h| h.is_finite() && *h >= height)
        .unwrap_or(height);
    fit_guide(
        &app,
        id,
        width.min(GUIDE_MAX.0),
        height.min(GUIDE_MAX.1),
        expanded.min(GUIDE_MAX.1),
    );
}

/// The player opened (`true`) or closed the pill's full list of highlights: the window
/// takes the height the page measured with the fit (no new measure, so no loop), in one
/// move within the per-second budget. Opening grows the window before the page draws the
/// longer list, and closing shrinks it after the page drew the short one, so nothing is
/// ever cut or flickers. `false` (the page keeps its state) for another pill, a pill not
/// fitted yet, or a move the budget refused.
/// A close the budget refused is tried again every second until the window is back to the
/// short height (the transparent rest of a tall window would take the game's clicks), unless
/// the player opened the list again or another pill came.
#[tauri::command]
pub fn hud_guide_expand(app: AppHandle, id: u64, expanded: bool) -> bool {
    expand_guide(&app, id, expanded)
}

fn expand_guide(app: &AppHandle, id: u64, expanded: bool) -> bool {
    let Some(hud) = hud_state(app) else {
        return false;
    };
    let place = {
        let current = lock(&hud.current);
        if !matches!(current.as_ref(), Some(View::Guide(g)) if g.id == id) {
            return false;
        }
        let mut guide = lock(&hud.guide);
        match guide.as_mut() {
            Some(p) if p.id == id && p.fitted => {
                // Closing is wanted from now on (a retry checks it); opening only once the
                // window grew.
                if !expanded {
                    p.expanded = false;
                }
                *p
            }
            _ => return false,
        }
    };
    let app = app.clone();
    let Some((width, short, long)) = place.measured else {
        return false;
    };
    let Some(window) = app.get_webview_window(HUD) else {
        return false;
    };
    let (pos, size) = place.fit(width, if expanded { long } else { short });
    if (pos, size) == place.rect {
        return true;
    }
    if !move_window(&app, &window, pos, size) {
        if !expanded {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                sleep(Duration::from_secs(1)).await;
                let still = hud_state(&app).is_some_and(
                    |h| matches!(*lock(&h.guide), Some(p) if p.id == id && !p.expanded),
                );
                if still {
                    expand_guide(&app, id, false);
                }
            });
        }
        return false;
    }
    let redo = {
        let mut guide = lock(&hud.guide);
        match guide.as_mut() {
            Some(p) if p.id == id => {
                p.rect = (pos, size);
                p.expanded = expanded;
                None
            }
            other => stale_move(other.as_deref(), id),
        }
    };
    if let Some((pos, size)) = redo {
        move_window(&app, &window, pos, size);
        return false;
    }
    true
}

fn fit_guide(app: &AppHandle, id: u64, width: f64, height: f64, expanded: f64) {
    let Some(hud) = hud_state(app) else {
        return;
    };
    let place = {
        let current = lock(&hud.current);
        if !matches!(current.as_ref(), Some(View::Guide(g)) if g.id == id) {
            return;
        }
        match *lock(&hud.guide) {
            Some(p) if p.id == id && !p.fitted => p,
            _ => return,
        }
    };
    let Some(window) = app.get_webview_window(HUD) else {
        return;
    };
    let (pos, size) = place.fit(width, height);
    if !move_window(app, &window, pos, size) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            sleep(Duration::from_secs(1)).await;
            fit_guide(&app, id, width, height, expanded);
        });
        return;
    }
    // Re-checked after the move (window calls never run under a lock): a newer pill may have
    // replaced this one meanwhile, and its window must not keep this one's size.
    let redo = {
        let mut guide = lock(&hud.guide);
        match guide.as_mut() {
            Some(p) if p.id == id => {
                p.fitted = true;
                p.rect = (pos, size);
                p.measured = Some((width, height, expanded));
                None
            }
            other => stale_move(other.as_deref(), id),
        }
    };
    if let Some((pos, size)) = redo {
        move_window(app, &window, pos, size);
        return;
    }
    if guide_id(app) != Some(id) {
        return;
    }
    log::debug!("active guide: prompt {id} fitted to {}x{}", size.0, size.1);
    let _ = window.set_ignore_cursor_events(!place.clickable);
    show_guide_window(app, id);
}

/// Changes the guide window's settings (`settings.json` `guide_window`) and saves them;
/// `false` when the save failed (nothing changed then).
async fn save_guide_window(app: &AppHandle, change: impl FnOnce(&mut GuideWindow)) -> bool {
    let Some(state) = app.try_state::<Arc<State>>().map(|s| s.inner().clone()) else {
        return false;
    };
    let _guard = state.save_lock.lock().await;
    let mut next = state.settings();
    change(&mut next.guide_window);
    next.guide_window = next.guide_window.sanitized();
    let file = state.settings_file.clone();
    let to_save = next.clone();
    let saved =
        tauri::async_runtime::spawn_blocking(move || crate::settings::save(&file, &to_save))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()));
    if let Err(e) = saved {
        log::warn!("guide window: could not save settings: {e}");
        return false;
    }
    *state
        .settings
        .write()
        .unwrap_or_else(PoisonError::into_inner) = next;
    true
}

/// The "Move" toggle of the guide window (change `guide-window`): unlocked, the page lets
/// the player drag it (and resize the panel's height); locked, it only takes clicks on its
/// buttons. Never focusable either way. The pill on screen redraws with the new state
/// (same id: no new measure, the window is not touched). `false` for another pill.
#[tauri::command]
pub fn hud_guide_unlock(app: AppHandle, id: u64, unlocked: bool) -> bool {
    let Some(hud) = hud_state(&app) else {
        return false;
    };
    let view = {
        let mut current = lock(&hud.current);
        match current.as_mut() {
            Some(View::Guide(g)) if g.id == id => {
                g.unlocked = unlocked;
                View::Guide(g.clone())
            }
            _ => return false,
        }
    };
    hud.guide_unlocked.store(unlocked, Ordering::SeqCst);
    if !unlocked {
        *lock(&hud.drag) = None;
    }
    emit(&app, &view);
    true
}

/// What a drag of the guide window reports (`hud_guide_drag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DragPhase {
    Start,
    Move,
    End,
}

/// The player drags the unlocked guide window (`resize`: the panel's bottom edge). `x`,
/// `y`: the pointer on the screen in logical pixels (the page's `screenX`/`screenY`). The
/// window follows within the game's client area (`domain::guide_window::dragged`,
/// `resized`), at most [`MAX_DRAG_OPS_PER_SEC`] moves a second; at the end the place (or
/// the panel's height) is saved relative to the game. Ignored while locked, for another
/// pill, or a resize of the horizontal pill. Reads and sends nothing to the game.
#[tauri::command]
pub async fn hud_guide_drag(
    app: AppHandle,
    id: u64,
    phase: DragPhase,
    resize: bool,
    x: f64,
    y: f64,
) -> bool {
    let Some(hud) = hud_state(&app) else {
        return false;
    };
    if !(x.is_finite() && y.is_finite()) || !hud.guide_unlocked.load(Ordering::SeqCst) {
        return false;
    }
    let place = {
        let current = lock(&hud.current);
        if !matches!(current.as_ref(), Some(View::Guide(g)) if g.id == id) {
            return false;
        }
        match *lock(&hud.guide) {
            Some(p) if p.id == id && p.fitted => p,
            _ => return false,
        }
    };
    if resize && place.window.layout != GuideLayout::Vertical {
        return false;
    }
    let Some(window) = app.get_webview_window(HUD) else {
        return false;
    };
    match phase {
        DragPhase::Start => {
            *lock(&hud.drag) = Some(Drag {
                id,
                resize,
                from: (x, y),
                start: place.rect,
            });
            true
        }
        DragPhase::Move | DragPhase::End => {
            let Some(drag) = *lock(&hud.drag) else {
                return false;
            };
            if drag.id != id || drag.resize != resize {
                return false;
            }
            let ((sx, sy), (sw, sh)) = drag.start;
            let (pos, size) = if resize {
                let start_h = f64::from(sh) / place.scale;
                let h = gw::resized(start_h, y - drag.from.1, sy, place.scale, place.area);
                ((sx, sy), (sw, (h * place.scale).round() as u32))
            } else {
                (
                    gw::dragged(
                        (sx, sy),
                        drag.from,
                        (x, y),
                        place.scale,
                        (sw, sh),
                        place.area,
                    ),
                    (sw, sh),
                )
            };
            let allowed = matches!(
                lock(&hud.drag_ops).take(Instant::now(), MAX_DRAG_OPS_PER_SEC),
                Ok(true)
            );
            if allowed || phase == DragPhase::End {
                if pos != place.rect.0 {
                    let _ = window.set_position(PhysicalPosition::new(pos.0, pos.1));
                }
                if size != place.rect.1 {
                    let _ = window.set_size(PhysicalSize::new(size.0, size.1));
                }
                // A newer pill came between the check and the move: its rect goes back.
                let redo = {
                    let mut guide = lock(&hud.guide);
                    match guide.as_mut() {
                        Some(p) if p.id == id => {
                            p.rect = (pos, size);
                            None
                        }
                        other => stale_move(other.as_deref(), id),
                    }
                };
                if let Some((pos, size)) = redo {
                    move_window(&app, &window, pos, size);
                    *lock(&hud.drag) = None;
                    return false;
                }
            }
            if phase == DragPhase::Move {
                return true;
            }
            *lock(&hud.drag) = None;
            let height = f64::from(size.1) / place.scale;
            let anchor = gw::anchor_of(pos, size, place.area);
            let saved = save_guide_window(&app, |w| {
                if resize {
                    w.vertical_height = Some(height.round());
                } else {
                    w.set_anchor(anchor);
                }
            })
            .await;
            // Kept for this pill even when the file could not be written (no snap back).
            if let Some(p) = lock(&hud.guide).as_mut().filter(|p| p.id == id) {
                if resize {
                    p.window.vertical_height = Some(height.round());
                } else {
                    p.window.set_anchor(anchor);
                }
            }
            log::info!(
                "guide window {} saved",
                if resize { "height" } else { "place" }
            );
            saved
        }
    }
}

/// The layout toggle (the pill's button or Settings): the horizontal pill or the vertical
/// panel, saved; the prompt on screen shows again in the new layout at that layout's place.
#[tauri::command]
pub async fn hud_guide_layout(app: AppHandle, layout: GuideLayout) -> bool {
    let saved = save_guide_window(&app, |w| w.layout = layout).await;
    if saved {
        crate::active_guide::reshow(&app);
    }
    saved
}

/// **Reset position** (Settings): the default places and the panel's own height again.
#[tauri::command]
pub async fn guide_window_reset(app: AppHandle) -> bool {
    let saved = save_guide_window(&app, GuideWindow::reset).await;
    if saved {
        crate::active_guide::reshow(&app);
    }
    saved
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
    // The guide's prompt and the question stay until the player acts: no timer.
    if matches!(
        lock(&hud.current).as_ref(),
        Some(View::Guide(_) | View::Pick(_))
    ) {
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
    use domain::guide_window::GuideAnchor;

    #[test]
    fn the_character_question_is_centered_below_the_zone_name_and_bounded() {
        let place = PickPlace {
            id: 1,
            area: ScreenRect {
                x: 100,
                y: 50,
                width: 1920,
                height: 1080,
            },
            scale: 1.5,
            fitted: false,
            shown: false,
        };
        let ((x, y), (w, h)) = place.fit(260.0, 200.0);
        assert_eq!((w, h), (390, 300));
        assert_eq!(x, 100 + (1920 - 390) / 2);
        assert_eq!(y, 50 + 216);
        // A size the page can't have stays within the largest question and the game.
        let (_, (w, h)) = place.fit(f64::NAN, 1e9);
        assert_eq!((w, h), physical(PICK_MAX, 1.5));
        let tiny = PickPlace {
            area: ScreenRect {
                x: 0,
                y: 0,
                width: 300,
                height: 200,
            },
            scale: 1.0,
            ..place
        };
        let ((_, y), (_, h)) = tiny.fit(260.0, 400.0);
        assert_eq!(h, 200);
        assert_eq!(y, 0);
    }

    const FHD: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    #[test]
    fn only_the_drawn_icons_take_clicks() {
        // The icons window at (1000, 100), 600×700 physical pixels, at 150%.
        let window = ScreenRect {
            x: 1000,
            y: 100,
            width: 600,
            height: 700,
        };
        let areas = icon_areas(
            window,
            1.5,
            &[
                [10.0, 20.0, 40.0, 12.0],
                // Not finite, empty and outside the window: dropped.
                [f64::NAN, 0.0, 10.0, 10.0],
                [5.0, 5.0, 0.0, 10.0],
                [900.0, 5.0, 10.0, 10.0],
            ],
        );
        assert_eq!(areas.len(), 1);
        let hits = IconHits {
            window: Some(window),
            hits: areas,
        };
        // CSS (10, 20) → physical (1015, 130); 60×18 px.
        assert!(hits.hit(1015.0, 130.0) && hits.hit(1074.0, 147.0));
        assert!(!hits.hit(1076.0, 130.0) && !hits.hit(1014.0, 130.0));
        // Anywhere else in the window lets the click through to the game.
        assert!(!hits.hit(1300.0, 500.0));
        // No window (hidden): nothing is hit.
        assert!(
            !IconHits {
                window: None,
                ..hits.clone()
            }
            .hit(1015.0, 130.0)
        );
        // At most MAX_ICON_HITS rectangles.
        let many = vec![[1.0, 1.0, 5.0, 5.0]; 500];
        assert_eq!(icon_areas(window, 1.0, &many).len(), MAX_ICON_HITS);
    }

    #[test]
    fn icon_areas_in_percent_of_the_window() {
        let window = ScreenRect {
            x: 100,
            y: 50,
            width: 400,
            height: 200,
        };
        let a = percent_of(
            window,
            Area {
                left: 200.0,
                top: 150.0,
                width: 40.0,
                height: 20.0,
            },
        );
        assert_eq!(a, [25.0, 50.0, 10.0, 10.0]);
    }

    #[test]
    fn inventory_view_json_shape() {
        let view = View::Inventory {
            icons: vec![Icon {
                id: Some(7),
                slot: None,
                area: [1.0, 2.0, 3.0, 4.0],
                equipped: true,
                trend: Some(GearTrend::Upgrade),
                price: None,
            }],
            notice: Some(Toast::ValuesOn),
        };
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["kind"], "inventory");
        assert_eq!(json["notice"], "values_on");
        assert_eq!(json["icons"][0]["id"], 7);
        assert_eq!(json["icons"][0]["slot"], serde_json::Value::Null);
        assert_eq!(json["icons"][0]["area"][3], 4.0);
        assert_eq!(json["icons"][0]["equipped"], true);
        assert_eq!(json["icons"][0]["trend"], "upgrade");
    }

    #[test]
    fn pill_size_is_bounded() {
        assert_eq!(pill_size(87.3, 23.6), (88.0, 24.0));
        assert_eq!(pill_size(5000.0, 900.0), PILL_MAX);
        assert_eq!(pill_size(f64::NAN, -3.0), PILL_MIN);
    }

    const AT: Anchor = Anchor {
        bounds: ScreenRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        scale: 1.0,
        cursor: (800, 400),
    };

    #[test]
    fn the_pill_sits_at_the_press_cursor_without_covering_it() {
        // Just below and to the right of the cursor read at the press.
        let (x, y) = AT.place((90, 24));
        assert!(x > 800 && y > 400);
        assert_eq!((x, y), (816, 416));
        assert_eq!(near_cursor(800, 400, FHD, 1.0, (90, 24)), (816, 416));
    }

    #[test]
    fn the_anchor_first_then_the_size() {
        let mut fit = PillFit::default();
        let first = fit.anchor(7, Some(AT)).unwrap();
        assert_eq!(first.size, (96, 24));
        assert!(
            !first.clickable,
            "click-through until the drawn size is known"
        );
        let fitted = fit.size(7, (79.0, 24.0)).unwrap();
        assert_eq!(fitted.size, (79, 24));
        assert_eq!(fitted.position, (816, 416));
        assert!(fitted.clickable);
    }

    #[test]
    fn the_size_is_kept_until_the_anchor_lands() {
        // The cursor could not be read: no anchor yet, the size waits for it.
        let mut fit = PillFit::default();
        fit.anchor(7, None);
        assert_eq!(fit.size(7, (79.0, 24.0)), None);
        let placed = fit.anchor(7, Some(AT)).unwrap();
        assert_eq!(placed.size, (79, 24));
        assert!(placed.clickable);
    }

    #[test]
    fn an_older_press_size_keeps_the_newer_anchor() {
        // Press 8 lands between press 7's check and its size.
        let mut fit = PillFit::default();
        fit.anchor(7, Some(AT));
        fit.anchor(8, Some(AT));
        assert_eq!(fit.size(7, (79.0, 24.0)), None);
        assert_eq!(fit.anchor, Some(AT));
        assert_eq!(fit.size, None);
        assert!(fit.size(8, (60.0, 24.0)).unwrap().clickable);
    }

    #[test]
    fn a_new_press_starts_over() {
        let mut fit = PillFit::default();
        fit.anchor(7, Some(AT));
        fit.size(7, (79.0, 24.0));
        let next = fit.anchor(8, Some(AT)).unwrap();
        assert_eq!(next.size, (96, 24));
        assert!(!next.clickable, "the old press's size is not reused");
    }

    fn place_at(window: GuideWindow, id: u64, rect: ((i32, i32), (u32, u32))) -> GuidePlace {
        GuidePlace {
            id,
            area: ScreenRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            window,
            scale: 1.5,
            clickable: true,
            fitted: false,
            shown: false,
            rect,
            measured: None,
            expanded: false,
        }
    }

    #[test]
    fn the_guide_pill_fits_its_full_width_centered_once() {
        let place = place_at(GuideWindow::default(), 1, ((780, 216), (660, 60)));
        // 500 logical + slack at 150%: centered at the default place, 20% down the game.
        let ((x, y), (w, h)) = place.fit(500.0, 27.0);
        assert_eq!((w, h), (759, 41));
        assert_eq!(y, 216);
        assert_eq!(x, (960.0 - 759.0 / 2.0_f64).round() as i32);
        // Wider than the game: kept inside it.
        let ((x, _), (w, _)) = place.fit(5000.0, 27.0);
        assert_eq!((x, w), (0, 1920));
        // The same size gives the same place (a second fit would be a no-op anyway).
        assert_eq!(place.fit(500.0, 27.0), place.fit(500.0, 27.0));
        // Opening the list keeps the width and the top, only the height grows.
        let ((x2, y2), (w2, h2)) = place.fit(500.0, 120.0);
        let ((x1, y1), (w1, _)) = place.fit(500.0, 27.0);
        assert_eq!((x2, y2, w2), (x1, y1, w1));
        assert_eq!(h2, 180);
    }

    #[test]
    fn the_guide_window_goes_where_the_player_left_it() {
        // Moved to the right edge, near the top: the pill is pinned inside the game.
        let mut moved = GuideWindow::default();
        moved.set_anchor(GuideAnchor { x: 1.0, y: 0.05 });
        let ((x, y), (w, _)) = place_at(moved, 1, ((0, 0), (1, 1))).fit(500.0, 27.0);
        assert_eq!(x + w as i32, 1920);
        assert_eq!(y, 54);
        // The vertical panel: its own place, and the height the player chose (not the
        // content's), never past the bottom of the game.
        let panel = GuideWindow {
            layout: GuideLayout::Vertical,
            vertical_height: Some(400.0),
            ..moved
        };
        let ((_, _), (_, h)) = place_at(panel, 1, ((0, 0), (1, 1))).fit(280.0, 900.0);
        assert_eq!(h, 600);
        let tall = GuideWindow {
            vertical_height: Some(2000.0),
            ..panel
        };
        let ((_, y), (_, h)) = place_at(tall, 1, ((0, 0), (1, 1))).fit(280.0, 100.0);
        assert_eq!(h, 1080);
        assert_eq!(y, 0);
        // Without a chosen height: as tall as its content.
        let natural = GuideWindow {
            vertical_height: None,
            ..panel
        };
        let (_, (_, h)) = place_at(natural, 1, ((0, 0), (1, 1))).fit(280.0, 300.0);
        assert_eq!(h, 450);
    }

    #[test]
    fn a_fit_that_lost_the_race_puts_the_newer_pill_back() {
        let mut newer = place_at(GuideWindow::default(), 2, ((740, 216), (440, 40)));
        newer.scale = 1.0;
        // Pill 1's move landed after pill 2 was placed: pill 2's rect goes back.
        assert_eq!(stale_move(Some(&newer), 1), Some(((740, 216), (440, 40))));
        // The current pill's own move, or nothing shown: nothing to redo.
        assert_eq!(stale_move(Some(&newer), 2), None);
        assert_eq!(stale_move(None, 1), None);
    }

    #[test]
    fn window_operations_are_capped_per_second_with_one_warning() {
        let mut b = OpBudget::default();
        let t0 = Instant::now();
        for _ in 0..MAX_WINDOW_OPS_PER_SEC {
            assert_eq!(b.take(t0, MAX_WINDOW_OPS_PER_SEC), Ok(true));
        }
        let take = |b: &mut OpBudget, t| b.take(t, MAX_WINDOW_OPS_PER_SEC);
        assert_eq!(
            take(&mut b, t0),
            Err(MAX_WINDOW_OPS_PER_SEC + 1),
            "warns once"
        );
        assert_eq!(take(&mut b, t0 + Duration::from_millis(500)), Ok(false));
        assert_eq!(take(&mut b, t0 + Duration::from_millis(999)), Ok(false));
        // A new second starts over.
        assert_eq!(take(&mut b, t0 + Duration::from_secs(1)), Ok(true));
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
                highlights: vec![guide::active::HighlightView {
                    id: "clearfell-encampment:exit".into(),
                    kind: guide::active::HighlightKind::Exit,
                    priority: 3,
                    text: [("en".to_string(), "Next: Clearfell".to_string())].into(),
                    done: false,
                }],
            },
            layout: GuideLayout::Vertical,
            unlocked: false,
        });
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["kind"], "guide");
        assert_eq!(json["layout"], "vertical");
        assert_eq!(json["unlocked"], false);
        assert_eq!(json["prompt"]["highlights"][0]["kind"], "exit");
        assert_eq!(
            json["prompt"]["highlights"][0]["text"]["en"],
            "Next: Clearfell"
        );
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
