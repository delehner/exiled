//! Where the main inventory's cells are on the screen (change `mini-hud`, inventory icons):
//! the 12×5 grid of the inventory panel at the right of the game window.
//!
//! Pure geometry, in physical pixels: the game's client area, the cursor, and the grid.
//! Nothing here reads the screen or the game; the cell under the cursor comes from the
//! cursor position the player had when they pressed the Select item hotkey.
//!
//! The panel scales with the game's UI and is anchored to the bottom-right corner of the
//! client area. The UI scales with the client's height, or with its width on screens
//! narrower than 4:3 (so 16:9, 21:9 and 4:3 share one rule). The numbers are the panel's
//! place at 1920×1080, an estimate until confirmed in Path of Exile 2
//! (`docs/launch-day.md`); the game's own UI scale option cannot be read from outside, so
//! a player whose cells do not line up calibrates once ([`Calibration`]).

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Columns and rows of the main inventory.
pub const COLUMNS: u32 = 12;
pub const ROWS: u32 = 5;

/// The reference height the constants below are measured at.
const REFERENCE: f64 = 1080.0;
/// From the client's right edge to the grid's left edge, at the reference height.
const RIGHT_TO_GRID: f64 = 647.0;
/// From the client's bottom edge to the grid's top edge, at the reference height.
const BOTTOM_TO_GRID: f64 = 494.0;
/// One cell's side, at the reference height.
const CELL: f64 = 52.6;

/// A rectangle in physical screen pixels (the game's client area).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The grid on the screen: its top-left corner and one cell's size, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    pub left: f64,
    pub top: f64,
    pub cell_width: f64,
    pub cell_height: f64,
}

/// A cell: column 0..12 from the left, row 0..5 from the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub column: u32,
    pub row: u32,
}

/// The player's calibration for one client size: the centres of the top-left and the
/// bottom-right cells they clicked, in physical pixels relative to the client area's
/// top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calibration {
    pub client_width: u32,
    pub client_height: u32,
    pub first: (i32, i32),
    pub last: (i32, i32),
}

impl Calibration {
    /// A calibration from two clicks, or `None` when the second is not below and to the
    /// right of the first by at least a few pixels per cell (a slip, or the same cell).
    pub fn from_clicks(client: ScreenRect, first: (i32, i32), last: (i32, i32)) -> Option<Self> {
        const MIN: i64 = 4;
        let (w, h) = (i64::from(client.width), i64::from(client.height));
        let ok = i64::from(last.0) - i64::from(first.0) >= MIN * i64::from(COLUMNS - 1)
            && i64::from(last.1) - i64::from(first.1) >= MIN * i64::from(ROWS - 1)
            && [first.0, last.0]
                .iter()
                .all(|x| (0..=w).contains(&i64::from(*x)))
            && [first.1, last.1]
                .iter()
                .all(|y| (0..=h).contains(&i64::from(*y)));
        ok.then_some(Self {
            client_width: client.width,
            client_height: client.height,
            first,
            last,
        })
    }
}

/// The UI's scale unit of a client area: its height, or its width × 3/4 when narrower
/// than 4:3.
fn unit(client: ScreenRect) -> f64 {
    f64::from(client.height).min(f64::from(client.width) * 0.75)
}

/// The grid of `client` by the game's layout.
pub fn default_grid(client: ScreenRect) -> Grid {
    let k = unit(client) / REFERENCE;
    let right = f64::from(client.x) + f64::from(client.width);
    let bottom = f64::from(client.y) + f64::from(client.height);
    Grid {
        left: right - RIGHT_TO_GRID * k,
        top: bottom - BOTTOM_TO_GRID * k,
        cell_width: CELL * k,
        cell_height: CELL * k,
    }
}

/// The grid of `client`: from the calibration of the same client size when there is one,
/// else by the game's layout.
pub fn grid(client: ScreenRect, calibrations: &[Calibration]) -> Grid {
    let Some(c) = calibrations
        .iter()
        .find(|c| c.client_width == client.width && c.client_height == client.height)
    else {
        return default_grid(client);
    };
    let cell_width = f64::from(c.last.0 - c.first.0) / f64::from(COLUMNS - 1);
    let cell_height = f64::from(c.last.1 - c.first.1) / f64::from(ROWS - 1);
    Grid {
        left: f64::from(client.x) + f64::from(c.first.0) - cell_width / 2.0,
        top: f64::from(client.y) + f64::from(c.first.1) - cell_height / 2.0,
        cell_width,
        cell_height,
    }
}

impl Grid {
    /// The cell under the screen point (`x`, `y`), if it is on the grid.
    pub fn cell_at(&self, x: f64, y: f64) -> Option<Cell> {
        let column = ((x - self.left) / self.cell_width).floor();
        let row = ((y - self.top) / self.cell_height).floor();
        let on_grid =
            (0.0..f64::from(COLUMNS)).contains(&column) && (0.0..f64::from(ROWS)).contains(&row);
        on_grid.then_some(Cell {
            column: column as u32,
            row: row as u32,
        })
    }

    /// The whole grid as a screen rectangle (rounded outwards).
    pub fn rect(&self) -> ScreenRect {
        let left = self.left.floor();
        let top = self.top.floor();
        let right = (self.left + self.cell_width * f64::from(COLUMNS)).ceil();
        let bottom = (self.top + self.cell_height * f64::from(ROWS)).ceil();
        ScreenRect {
            x: left as i32,
            y: top as i32,
            width: (right - left).max(0.0) as u32,
            height: (bottom - top).max(0.0) as u32,
        }
    }
}

/// A remembered item at a cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Remembered<T> {
    pub cell: Cell,
    /// Same value for the same item (name, base, item level, mod lines): an item bigger than
    /// one cell is remembered once, at the cell of its last press.
    pub identity: u64,
    pub data: T,
}

/// Remembers `new`: it replaces whatever was at its cell (the same item again, or another
/// item put there since) and the same item at another cell (moved, or pressed on another
/// of its cells).
pub fn remember<T>(entries: &mut Vec<Remembered<T>>, new: Remembered<T>) {
    entries.retain(|e| e.cell != new.cell && e.identity != new.identity);
    entries.push(new);
}

/// How long the icons stay when the inventory key is not pressed again.
pub const ICONS_FOR: Duration = Duration::from_secs(30);

/// Whether the inventory icons are visible: the only state the inventory key toggles.
///
/// exiled cannot know whether the inventory is open (the stash, a vendor or another key
/// open and close it unseen), so it does not try: a press of the inventory key hides the
/// icons when they are visible and shows them otherwise, Escape hides them, and they hide
/// by themselves after [`ICONS_FOR`]. A Select item press never touches this state. When
/// the game's panel and the icons drift apart (icons over a closed inventory, or a press
/// that hides them while it opens the inventory), the wrong state lasts at most
/// [`ICONS_FOR`]: after that the next press shows them again.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Panel {
    /// The icons are visible until then (`None` = hidden).
    visible_until: Option<Instant>,
}

/// What a press of the inventory key does to the icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Show,
    Hide,
}

impl Panel {
    /// The icons are visible at `now`.
    pub fn is_visible(&self, now: Instant) -> bool {
        self.visible_until.is_some_and(|until| now < until)
    }

    /// The inventory key went down at `now`: hides visible icons, else shows them for
    /// [`ICONS_FOR`].
    pub fn key(&mut self, now: Instant) -> Toggle {
        if self.is_visible(now) {
            self.visible_until = None;
            Toggle::Hide
        } else {
            self.visible_until = Some(now + ICONS_FOR);
            Toggle::Show
        }
    }

    /// The icons are not (or no longer) on the screen: Escape, nothing to show, another
    /// view replaced them, the game closed.
    pub fn hide(&mut self) {
        self.visible_until = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(width: u32, height: u32) -> ScreenRect {
        ScreenRect {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn full_hd_reference() {
        let g = default_grid(client(1920, 1080));
        assert!(close(g.left, 1273.0) && close(g.top, 586.0) && close(g.cell_width, 52.6));
        // The centre of the first and the last cell.
        assert_eq!(g.cell_at(1300.0, 612.0), Some(Cell { column: 0, row: 0 }));
        assert_eq!(g.cell_at(1900.0, 845.0), Some(Cell { column: 11, row: 4 }));
        // Left of the grid (the stash, the vendor), below it, and the right edge.
        assert_eq!(g.cell_at(1200.0, 700.0), None);
        assert_eq!(g.cell_at(1300.0, 900.0), None);
        assert_eq!(g.cell_at(1910.0, 700.0), None);
    }

    #[test]
    fn scales_with_height_on_wide_screens() {
        // 1440p: everything × 4/3.
        let g = default_grid(client(2560, 1440));
        assert!(close(g.cell_width, 52.6 * 4.0 / 3.0));
        assert!(close(g.left, 2560.0 - 647.0 * 4.0 / 3.0));
        // 21:9 at 1080 lines: same panel as 1920×1080, moved to the right edge.
        let w = default_grid(client(2560, 1080));
        let f = default_grid(client(1920, 1080));
        assert!(close(w.left - f.left, 640.0) && close(w.top, f.top));
        assert_eq!(
            w.cell_at(1300.0 + 640.0, 612.0),
            Some(Cell { column: 0, row: 0 })
        );
    }

    #[test]
    fn four_by_three_and_narrower() {
        // 4:3 scales by height like the others.
        let g = default_grid(client(1440, 1080));
        assert!(close(g.cell_width, 52.6) && close(g.left, 1440.0 - 647.0));
        // 5:4 is narrower than 4:3: by the width.
        let g = default_grid(client(1280, 1024));
        assert!(close(g.cell_width, 52.6 * 960.0 / 1080.0));
        assert!(g.rect().x >= 0 && g.rect().x + g.rect().width as i32 <= 1280);
    }

    #[test]
    fn window_offset_on_another_monitor() {
        let c = ScreenRect {
            x: -1920,
            y: 100,
            width: 1920,
            height: 1080,
        };
        let g = default_grid(c);
        assert_eq!(
            g.cell_at(-1920.0 + 1300.0, 100.0 + 612.0),
            Some(Cell { column: 0, row: 0 })
        );
    }

    #[test]
    fn calibration_wins_for_its_client_size() {
        let c = client(1920, 1080);
        // The player's cells are 60 px, starting at (1200, 500).
        let cal = Calibration::from_clicks(c, (1230, 530), (1230 + 660, 530 + 240)).unwrap();
        let g = grid(c, &[cal]);
        assert!(close(g.left, 1200.0) && close(g.top, 500.0) && close(g.cell_width, 60.0));
        assert_eq!(g.cell_at(1205.0, 505.0), Some(Cell { column: 0, row: 0 }));
        // Another size uses the layout.
        assert_eq!(
            grid(client(2560, 1440), &[cal]),
            default_grid(client(2560, 1440))
        );
    }

    #[test]
    fn a_1440p_calibration_finds_the_corner_cells() {
        // A real calibration at 2560×1440 (reported case): it agrees with the layout, and a
        // press on the centre of each corner cell lands on it.
        let c = client(2560, 1440);
        let cal = Calibration::from_clicks(c, (1729, 820), (2505, 1102)).unwrap();
        let g = grid(c, &[cal]);
        let d = default_grid(c);
        assert!((g.left - d.left).abs() < 5.0 && (g.cell_width - d.cell_width).abs() < 1.0);
        assert_eq!(g.cell_at(1729.0, 820.0), Some(Cell { column: 0, row: 0 }));
        assert_eq!(g.cell_at(2505.0, 1102.0), Some(Cell { column: 11, row: 4 }));
        assert_eq!(g.cell_at(1600.0, 900.0), None);
    }

    #[test]
    fn slipped_clicks_are_refused() {
        let c = client(1920, 1080);
        assert!(Calibration::from_clicks(c, (1300, 600), (1302, 602)).is_none());
        assert!(Calibration::from_clicks(c, (1900, 850), (1300, 600)).is_none());
        assert!(Calibration::from_clicks(c, (1300, 600), (2500, 850)).is_none());
    }

    #[test]
    fn a_press_replaces_the_cell_and_the_same_item_elsewhere() {
        let at = |column, row, identity, data| Remembered {
            cell: Cell { column, row },
            identity,
            data,
        };
        let mut e = Vec::new();
        remember(&mut e, at(0, 0, 1, "ring"));
        remember(&mut e, at(3, 1, 2, "boots"));
        // Another item now at (0, 0).
        remember(&mut e, at(0, 0, 3, "amulet"));
        assert_eq!(
            e.iter().map(|r| r.data).collect::<Vec<_>>(),
            ["boots", "amulet"]
        );
        // The boots pressed on another of their cells: one entry, the new cell.
        remember(&mut e, at(3, 2, 2, "boots"));
        assert_eq!(e.len(), 2);
        assert!(e.iter().any(|r| r.cell == Cell { column: 3, row: 2 }));
    }

    #[test]
    fn rect_covers_the_grid() {
        let r = default_grid(client(1920, 1080)).rect();
        assert_eq!((r.x, r.y), (1273, 586));
        assert!(r.width >= 631 && r.height >= 263);
    }

    #[test]
    fn the_key_toggles_the_icons() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut p = Panel::default();
        assert!(!p.is_visible(t0));
        assert_eq!(p.key(t0), Toggle::Show);
        assert!(p.is_visible(t0 + s(1)));
        assert_eq!(p.key(t0 + s(2)), Toggle::Hide);
        assert_eq!(p.key(t0 + s(3)), Toggle::Show);
        // Escape.
        p.hide();
        assert_eq!(p.key(t0 + s(4)), Toggle::Show);
    }

    #[test]
    fn icons_hide_by_themselves() {
        let t0 = Instant::now();
        let mut p = Panel::default();
        p.key(t0);
        assert!(!p.is_visible(t0 + ICONS_FOR));
        assert_eq!(p.key(t0 + ICONS_FOR), Toggle::Show);
    }

    #[test]
    fn a_drift_recovers_within_one_cycle() {
        // The player opens the inventory (icons shown), closes it with another key exiled
        // cannot see, then opens it again with the key within 30 s: that press hides the
        // icons (wrong), and the close after it shows them over a closed inventory
        // (wrong). Once those icons time out, the next open shows them again (right).
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut p = Panel::default();
        assert_eq!(p.key(t0), Toggle::Show); // open
        assert_eq!(p.key(t0 + s(10)), Toggle::Hide); // open again, unseen close before
        assert_eq!(p.key(t0 + s(12)), Toggle::Show); // close: icons over nothing
        let later = t0 + s(12) + ICONS_FOR;
        assert!(!p.is_visible(later));
        assert_eq!(p.key(later), Toggle::Show); // open: in step again
        assert_eq!(p.key(later + s(5)), Toggle::Hide); // close
    }
}
