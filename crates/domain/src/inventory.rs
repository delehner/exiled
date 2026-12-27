//! Where the main inventory's cells and equipment slots are on the screen (changes `mini-hud`
//! and `inventory-icons-follow-panel`), and whether the panel is believed open ([`Panel`]):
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

/// A rectangle in physical screen pixels with fractional edges (a cell, a slot, the panel).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    /// Whether the point (`x`, `y`) is inside (left and top edges included).
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.left && x < self.left + self.width && y >= self.top && y < self.top + self.height
    }

    /// The smallest area holding both.
    pub fn union(&self, other: &Area) -> Area {
        let left = self.left.min(other.left);
        let top = self.top.min(other.top);
        let right = (self.left + self.width).max(other.left + other.width);
        let bottom = (self.top + self.height).max(other.top + other.height);
        Area {
            left,
            top,
            width: right - left,
            height: bottom - top,
        }
    }

    /// Rounded outwards to whole pixels.
    pub fn rect(&self) -> ScreenRect {
        let left = self.left.floor();
        let top = self.top.floor();
        let right = (self.left + self.width).ceil();
        let bottom = (self.top + self.height).ceil();
        ScreenRect {
            x: left as i32,
            y: top as i32,
            width: (right - left).max(0.0) as u32,
            height: (bottom - top).max(0.0) as u32,
        }
    }
}

/// An equipment slot of the inventory panel (change `inventory-icons-follow-panel`), above
/// the grid: the weapons of the shown set (I or II: exiled cannot see which), helmet, body
/// armour, amulet, rings, gloves, belt, boots, the two flasks and the three charms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipSlot {
    Weapon1,
    Weapon2,
    Helmet,
    BodyArmour,
    Amulet,
    Ring1,
    Ring2,
    Gloves,
    Belt,
    Boots,
    Flask1,
    Flask2,
    Charm1,
    Charm2,
    Charm3,
}

/// Each slot's rectangle in grid cells, from the grid's top-left corner (negative rows are
/// above the grid): left, top, width, height. Measured on a 2560×1440 capture of the
/// panel (test20, 47.png), with the panel's bottom edge 0.3 cell above the grid; an
/// estimate like the grid's own layout until confirmed in game (`docs/launch-day.md`). A
/// calibration moves and scales them with the grid.
const SLOTS: [(EquipSlot, [f64; 4]); 15] = [
    (EquipSlot::Weapon1, [0.88, -9.11, 2.14, 4.13]),
    (EquipSlot::Helmet, [4.81, -9.34, 2.14, 2.10]),
    (EquipSlot::Weapon2, [8.73, -9.11, 2.14, 4.13]),
    (EquipSlot::BodyArmour, [4.81, -7.12, 2.14, 3.13]),
    (EquipSlot::Amulet, [7.27, -7.34, 1.11, 1.11]),
    (EquipSlot::Ring1, [3.32, -6.12, 1.11, 1.11]),
    (EquipSlot::Ring2, [7.27, -6.12, 1.11, 1.11]),
    (EquipSlot::Gloves, [2.32, -4.86, 2.14, 2.14]),
    (EquipSlot::Belt, [4.81, -3.86, 2.14, 1.11]),
    (EquipSlot::Boots, [7.27, -4.86, 2.14, 2.14]),
    (EquipSlot::Flask1, [2.85, -2.64, 1.08, 2.08]),
    (EquipSlot::Flask2, [7.80, -2.64, 1.08, 2.08]),
    (EquipSlot::Charm1, [4.35, -2.11, 1.00, 1.04]),
    (EquipSlot::Charm2, [5.38, -2.11, 1.00, 1.04]),
    (EquipSlot::Charm3, [6.40, -2.11, 1.00, 1.04]),
];

/// How far (in cells) a press in a gap between equipment slots may be from the slot it is
/// taken for ([`Grid::place_for`]): the widest gap a real press fell in at 2560x1440 was
/// 0.29 cell. Only slots the pressed item's class fits are candidates, so a press is never
/// taken for a slot of another kind.
pub const SNAP: f64 = 0.35;

/// The equipment panel's top edge, in cells above the grid.
const EQUIPMENT_TOP: f64 = -9.65;
/// The panel's header (its title and close button) above the equipment, up to the client
/// area's top edge at the reference layout (586 px / 52.6 px per cell at 1920×1080), in cells
/// above the grid (change `inventory-close-x`).
const HEADER_TOP: f64 = -11.15;
/// The panel around the equipment and the grid, in cells: what counts as "the cursor is on
/// the inventory" for [`Panel`] (the frame, the header, the gold row under the grid).
const PANEL_MARGIN: f64 = 0.5;
const PANEL_BELOW: f64 = 1.0;
/// The panel's close button (the X at the right end of its header), in cells from the
/// grid's top-left corner: left, top, width, height. Generous on purpose (the whole right end
/// of the header, nothing else lives there): an estimate like the rest of the layout until
/// confirmed in game (`docs/launch-day.md`); a calibration moves and scales it with the grid.
const CLOSE_BUTTON: [f64; 4] = [10.9, HEADER_TOP, 1.6, EQUIPMENT_TOP - HEADER_TOP];

impl EquipSlot {
    pub const ALL: [EquipSlot; 15] = [
        EquipSlot::Weapon1,
        EquipSlot::Weapon2,
        EquipSlot::Helmet,
        EquipSlot::BodyArmour,
        EquipSlot::Amulet,
        EquipSlot::Ring1,
        EquipSlot::Ring2,
        EquipSlot::Gloves,
        EquipSlot::Belt,
        EquipSlot::Boots,
        EquipSlot::Flask1,
        EquipSlot::Flask2,
        EquipSlot::Charm1,
        EquipSlot::Charm2,
        EquipSlot::Charm3,
    ];

    /// The slot's Path of Building name (`crate::slot::SLOT_ORDER`): the left ring is
    /// "Ring 1", the life flask "Flask 1".
    pub fn pob_name(self) -> &'static str {
        match self {
            EquipSlot::Weapon1 => "Weapon 1",
            EquipSlot::Weapon2 => "Weapon 2",
            EquipSlot::Helmet => "Helmet",
            EquipSlot::BodyArmour => "Body Armour",
            EquipSlot::Amulet => "Amulet",
            EquipSlot::Ring1 => "Ring 1",
            EquipSlot::Ring2 => "Ring 2",
            EquipSlot::Gloves => "Gloves",
            EquipSlot::Belt => "Belt",
            EquipSlot::Boots => "Boots",
            EquipSlot::Flask1 => "Flask 1",
            EquipSlot::Flask2 => "Flask 2",
            EquipSlot::Charm1 => "Charm 1",
            EquipSlot::Charm2 => "Charm 2",
            EquipSlot::Charm3 => "Charm 3",
        }
    }

    /// The slot of a Path of Building slot name.
    pub fn from_pob_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.pob_name() == name)
    }

    fn cells(self) -> [f64; 4] {
        SLOTS
            .iter()
            .find(|(s, _)| *s == self)
            .map(|(_, r)| *r)
            .unwrap_or_default()
    }
}

/// Where an item is: a cell of the grid or an equipment slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Place {
    Cell(Cell),
    Slot { slot: EquipSlot },
}

impl Grid {
    fn area_in_cells(&self, [x, y, w, h]: [f64; 4]) -> Area {
        Area {
            left: self.left + x * self.cell_width,
            top: self.top + y * self.cell_height,
            width: w * self.cell_width,
            height: h * self.cell_height,
        }
    }

    /// One cell on the screen.
    pub fn cell_area(&self, cell: Cell) -> Area {
        self.area_in_cells([f64::from(cell.column), f64::from(cell.row), 1.0, 1.0])
    }

    /// One equipment slot on the screen, from the grid (so from the calibration too).
    pub fn slot_area(&self, slot: EquipSlot) -> Area {
        self.area_in_cells(slot.cells())
    }

    /// The equipment slot under the screen point (`x`, `y`).
    pub fn slot_at(&self, x: f64, y: f64) -> Option<EquipSlot> {
        EquipSlot::ALL
            .into_iter()
            .find(|s| self.slot_area(*s).contains(x, y))
    }

    /// Whether a press at the screen point (`x`, `y`) that copied an item proves the panel
    /// open ([`Signal::PressOnPanel`]): only on a grid cell or an equipment slot itself,
    /// never in a gap the press was snapped across ([`Grid::place_for`]) nor anywhere else
    /// in the panel's area (QA S1: with the panel closed, something copyable in the game
    /// world where the panel would be must not open it).
    pub fn proves_open(&self, x: f64, y: f64) -> bool {
        self.cell_at(x, y).is_some() || self.slot_at(x, y).is_some()
    }

    /// The cell or the equipment slot under the screen point (`x`, `y`): see
    /// [`Grid::place_for`], with any slot.
    pub fn place_at(&self, x: f64, y: f64) -> Option<Place> {
        self.place_for(x, y, |_| true)
    }

    /// The cell or the equipment slot under the screen point (`x`, `y`). A point in the
    /// equipment area but in a gap between slots (the layout is an estimate: real presses
    /// on the belt, a ring or the gloves landed a few pixels outside) goes to the nearest
    /// slot within [`SNAP`] of a cell that `fits` (the pressed item's class, when known), so
    /// an F2 on an equipped item is never "off the grid" for a gap.
    pub fn place_for(&self, x: f64, y: f64, fits: impl Fn(EquipSlot) -> bool) -> Option<Place> {
        if let Some(cell) = self.cell_at(x, y) {
            return Some(Place::Cell(cell));
        }
        if let Some(slot) = self.slot_at(x, y) {
            return Some(Place::Slot { slot });
        }
        if !self.icons_area().contains(x, y) {
            return None;
        }
        let gap = |slot: EquipSlot| {
            let a = self.slot_area(slot);
            let dx = (a.left - x).max(x - (a.left + a.width)).max(0.0) / self.cell_width;
            let dy = (a.top - y).max(y - (a.top + a.height)).max(0.0) / self.cell_height;
            dx.hypot(dy)
        };
        EquipSlot::ALL
            .into_iter()
            .filter(|s| fits(*s))
            .map(|s| (gap(s), s))
            .filter(|(d, _)| *d <= SNAP)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, slot)| Place::Slot { slot })
    }

    /// Where a place is on the screen.
    pub fn place_area(&self, place: Place) -> Area {
        match place {
            Place::Cell(cell) => self.cell_area(cell),
            Place::Slot { slot } => self.slot_area(slot),
        }
    }

    /// The equipment and the grid together: the area the icons window covers.
    pub fn icons_area(&self) -> Area {
        self.area_in_cells([
            0.0,
            EQUIPMENT_TOP,
            f64::from(COLUMNS),
            f64::from(ROWS) - EQUIPMENT_TOP,
        ])
    }

    /// The whole inventory panel with its frame and header: "the cursor is on the
    /// inventory".
    pub fn panel_area(&self) -> Area {
        self.area_in_cells([
            -PANEL_MARGIN,
            HEADER_TOP,
            f64::from(COLUMNS) + 2.0 * PANEL_MARGIN,
            f64::from(ROWS) - HEADER_TOP + PANEL_BELOW,
        ])
    }

    /// The panel's close button (the X in its header).
    pub fn close_button_area(&self) -> Area {
        self.area_in_cells(CLOSE_BUTTON)
    }

    /// Where a left click at the screen point (`x`, `y`) landed, for [`Signal::Click`]:
    /// the close button, elsewhere on the panel (an item, a slot, the frame), or outside it
    /// (the game world, another panel). `None` off the game's client area `client`.
    pub fn click_at(&self, client: ScreenRect, x: f64, y: f64) -> Option<ClickSpot> {
        let on_client = Area {
            left: f64::from(client.x),
            top: f64::from(client.y),
            width: f64::from(client.width),
            height: f64::from(client.height),
        }
        .contains(x, y);
        if !on_client {
            return None;
        }
        Some(if self.close_button_area().contains(x, y) {
            ClickSpot::CloseButton
        } else if self.panel_area().contains(x, y) {
            ClickSpot::Panel
        } else {
            ClickSpot::Outside
        })
    }
}

/// Where a left click landed (change `inventory-close-x`), from [`Grid::click_at`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickSpot {
    /// The X of the panel's header: the game closes the panel.
    CloseButton,
    /// Anywhere else on the panel (an item, a slot, the frame): the panel stays.
    Panel,
    /// Off the panel (the game world, the stash, another panel): the player moved on.
    Outside,
}

/// Where the cursor was at a price-check press, for saving gear (change
/// `gear-equipped-only`): only an item pressed on an equipment slot is equipped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PressPlace {
    /// On this equipment slot (the player's calibration of this client size, else the
    /// default layout): the item is equipped there.
    Equipped { slot: EquipSlot },
    /// On a cell of the bag grid: priced, never saved as gear.
    Bag,
    /// Off the inventory (the stash, a vendor, the ground, another window's area).
    Elsewhere,
    /// Not known: the game was not in front or no cursor. Nothing is saved.
    #[default]
    Unknown,
}

impl PressPlace {
    /// The equipment slot of an equipped press.
    pub fn equipped(self) -> Option<EquipSlot> {
        match self {
            PressPlace::Equipped { slot } => Some(slot),
            _ => None,
        }
    }
}

/// Where a press at `cursor` was, in the game's client area `client` (both `None` when not
/// known: the game not in front): the same geometry the inventory icons are drawn with, the
/// player's calibration of this exact client size, else the default layout (change
/// `f2-equipped-always-saves`: an F2 on an equipped item always saves it; a calibration only
/// refines where the slots are).
pub fn press_place(
    client: Option<ScreenRect>,
    cursor: Option<(f64, f64)>,
    calibrations: &[Calibration],
) -> PressPlace {
    press_place_for(client, cursor, calibrations, |_| true)
}

/// [`press_place`] for an item that `fits` some slots only (its class): a press in a gap
/// goes to the nearest slot it fits ([`Grid::place_for`]).
pub fn press_place_for(
    client: Option<ScreenRect>,
    cursor: Option<(f64, f64)>,
    calibrations: &[Calibration],
    fits: impl Fn(EquipSlot) -> bool,
) -> PressPlace {
    let (Some(client), Some((x, y))) = (client, cursor) else {
        return PressPlace::Unknown;
    };
    let grid = grid(client, calibrations);
    match grid.place_for(x, y, fits) {
        Some(Place::Slot { slot }) => PressPlace::Equipped { slot },
        Some(Place::Cell(_)) => PressPlace::Bag,
        None => PressPlace::Elsewhere,
    }
}

/// Whether an equipped press may be saved as gear (coordinator decision for 1.0.2, R-INV-012):
/// only while the panel is believed open (`panel_open`, [`Panel::is_open`]), or when this
/// press itself proves it open: its own Ctrl+C changed the clipboard (`copied`) and the
/// cursor (`x`, `y`) is on a cell or a slot itself ([`Grid::proves_open`]). With the panel
/// closed, something copyable in the game world where the panel would be (a gap the press
/// was snapped across, the frame) is never saved as gear.
pub fn saves_gear(panel_open: bool, copied: bool, grid: &Grid, x: f64, y: f64) -> bool {
    panel_open || (copied && grid.proves_open(x, y))
}

/// [`press_place_for`] gated by [`saves_gear`]: an equipped place that may not be saved is
/// [`PressPlace::Elsewhere`] (priced, never saved); every other place is unchanged.
pub fn gear_place(
    place: PressPlace,
    client: Option<ScreenRect>,
    cursor: Option<(f64, f64)>,
    calibrations: &[Calibration],
    panel_open: bool,
    copied: bool,
) -> PressPlace {
    match (place, client, cursor) {
        (PressPlace::Equipped { .. }, Some(client), Some((x, y)))
            if !saves_gear(panel_open, copied, &grid(client, calibrations), x, y) =>
        {
            PressPlace::Elsewhere
        }
        (PressPlace::Equipped { .. }, None, _) | (PressPlace::Equipped { .. }, _, None) => {
            PressPlace::Unknown
        }
        _ => place,
    }
}

/// Whether an icon at `place` shows, with the equipped values on or off (the equipped
/// values hotkey, change `gear-equipped-only`): the bag's icons always show; the equipment
/// slots' only while the values are on.
pub fn icon_shows(place: Place, gear_values: bool) -> bool {
    gear_values || matches!(place, Place::Cell(_))
}

/// The remembered items drawn as icons, with the equipped values `gear_values` and the
/// press `badge` whose F2 badge is on the screen (`press`: an entry's press id), and every
/// equipment slot a press remembered (the captured gear's price never covers one).
///
/// One pill per item: the badge is drawn at the cursor, over the item it priced, so that
/// item's own icon waits for the badge to go (a click, its timer, the next press) instead
/// of showing a second pill with the same price on it. Its slot still counts as pressed:
/// the captured gear's price for that slot does not stand in for it either. Every other
/// icon stays (change `independent-overlay-windows`).
pub fn drawn<T>(
    entries: &[Remembered<T>],
    gear_values: bool,
    badge: Option<u64>,
    press: impl Fn(&T) -> u64,
) -> (Vec<&Remembered<T>>, Vec<EquipSlot>) {
    let icons = entries
        .iter()
        .filter(|e| icon_shows(e.place, gear_values) && badge != Some(press(&e.data)))
        .collect();
    let pressed = entries
        .iter()
        .filter_map(|e| match e.place {
            Place::Slot { slot } => Some(slot),
            Place::Cell(_) => None,
        })
        .collect();
    (icons, pressed)
}

/// A remembered item at a place (a cell or an equipment slot).
#[derive(Debug, Clone, PartialEq)]
pub struct Remembered<T> {
    pub place: Place,
    /// Same value for the same item (name, base, item level, mod lines): an item bigger than
    /// one cell is remembered once, at the place of its last press.
    pub identity: u64,
    pub data: T,
}

/// Remembers `new`: it replaces whatever was at its place (the same item again, or another
/// item put there since) and the same item at another place (moved, equipped, or pressed on
/// another of its cells).
pub fn remember<T>(entries: &mut Vec<Remembered<T>>, new: Remembered<T>) {
    entries.retain(|e| e.place != new.place && e.identity != new.identity);
    entries.push(new);
}

/// The character became known (the log's proof or the player's answer to "Which
/// character?"): the items remembered while it was not (`unsure`) are that character's, so
/// they join its list, newer than what it had at the same place or of the same item.
pub fn adopt<T>(unsure: Vec<Remembered<T>>, into: &mut Vec<Remembered<T>>) {
    for entry in unsure {
        remember(into, entry);
    }
}

/// A new login: the lists of a character nobody knew (`(league, None)`) belong to the login
/// before, so the character proven in the new one never adopts them ([`adopt`]). `true` when
/// one was dropped.
pub fn drop_unknown<L, C, V>(lists: &mut std::collections::HashMap<(L, Option<C>), V>) -> bool
where
    L: Eq + std::hash::Hash,
    C: Eq + std::hash::Hash,
{
    let before = lists.len();
    lists.retain(|(_, character), _| character.is_some());
    lists.len() != before
}

/// Forgets the bag's items (change `gear-equipped-only`): a bag icon lives only for its own
/// F2 result, so the next press, the result going away or the panel closing drop it. The
/// equipment slots' entries stay. `true` when one was dropped.
pub fn forget_bag<T>(entries: &mut Vec<Remembered<T>>) -> bool {
    let before = entries.len();
    entries.retain(|e| !matches!(e.place, Place::Cell(_)));
    entries.len() != before
}

/// Puts back the equipped items a character saved (`profiles.json`) when the remembered
/// items start empty (a new run of exiled or of the game, R-INV-013): each `saved` entry on
/// an equipment slot that has none, and whose item is not already remembered elsewhere. A
/// press of this run always wins: it is never replaced. The bag is never restored (its
/// icons live only for their own F2 result). Returns how many were put back.
pub fn restore_equipped<T>(entries: &mut Vec<Remembered<T>>, saved: Vec<Remembered<T>>) -> usize {
    let mut put = 0;
    for entry in saved {
        let free = matches!(entry.place, Place::Slot { .. })
            && !entries
                .iter()
                .any(|e| e.place == entry.place || e.identity == entry.identity);
        if free {
            entries.push(entry);
            put += 1;
        }
    }
    put
}

/// Remembers the item of a new F2 press: the bag's earlier items go first ([`forget_bag`]),
/// then [`remember`].
pub fn remember_press<T>(entries: &mut Vec<Remembered<T>>, new: Remembered<T>) {
    forget_bag(entries);
    remember(entries, new);
}

/// The cursor has been away from the inventory panel this long: the icons hide until it
/// comes back (the panel itself may still be open).
pub const AWAY_FOR: Duration = Duration::from_secs(4);

/// A chat line being typed is believed to end after this long without Enter or Escape
/// (a chat closed in a way exiled cannot observe, such as a click on the game world).
pub const CHAT_FOR: Duration = Duration::from_secs(20);

/// What the inventory panel is believed to be (change `inventory-icons-follow-panel`).
///
/// exiled cannot see the game's panel: it follows what the player does, observed
/// passively, and any sign of a close wins.
///
/// - The inventory key, pressed alone with the game in front, opens a closed panel and
///   closes an open one, except while a chat line is being typed.
/// - Enter opens the chat, and Enter or Escape closes it (Alt+Enter is the game's
///   fullscreen toggle, not the chat) (Escape then closes only the
///   chat); while the chat is open, the inventory key types a letter and changes nothing.
///   A chat left open is believed closed after [`CHAT_FOR`].
/// - Escape or Space (the game's "close all panels"), outside the chat, always close the
///   panel; Space typed in a chat line is a letter.
/// - A left click on the panel's close button (X) closes it, observed by a passive mouse
///   hook only while the panel is believed open (change `inventory-close-x`). A left click
///   off the panel (the game world, the stash, another panel: the player moved on) hides
///   the icons, but the game keeps its inventory open on such a click (walking with it
///   open, a stash, a vendor): the panel is then dismissed, not closed, so the next
///   inventory key is read as the close it is in the game and never shows the icons over
///   a closed panel (test37: B after a click on the world drew the icons over the game).
///   A click elsewhere on the panel (an item, a slot) keeps it.
/// - A zone change (the game log) closes it.
/// - The game leaving the foreground (alt-tab, a click on another window, minimize) hides
///   the icons at once; the panel stays open in the game, so they come back when the game
///   is in front again.
/// - The cursor away from the panel for [`AWAY_FOR`] hides the icons; they come back when
///   it returns to the panel. This bounds an icon left over a panel closed in a way exiled
///   cannot observe (another panel's key): it shows only while the cursor is over where the
///   panel was, until the next click or close key.
/// - After the inventory key changed, the panel is unknown ([`Panel::forget`]): its presses
///   alone decide nothing (they would toggle against a state that came from the old key),
///   until a Select item press on the panel proves it open, or a close sign proves it closed.
/// - A Select item press that copied an item from the panel's equipment or grid proves the
///   panel is open (the item was under the cursor there): it opens a panel believed closed
///   (a key exiled missed, a zone line that came after the open) and brings the icons back
///   (change `independent-overlay-windows`). It never closes it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Panel {
    state: PanelState,
    /// The chat was opened then (Enter), and has not been closed since.
    chat: Option<Instant>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum PanelState {
    #[default]
    Closed,
    /// Open; `near` = the last time the cursor was on the panel (or the open), `hidden` =
    /// the icons are hidden because the cursor stayed away.
    Open { near: Instant, hidden: bool },
    /// Open in the game, but the game is not the foreground window.
    Background,
    /// A click off the panel hid the icons (R-INV-004), and the game, which keeps its
    /// inventory open on such a click, most likely still shows it: no icon, the next
    /// inventory key is its close (never an open, which would draw the icons over the closed
    /// panel), its X still closes it, and a press on it proves it open again.
    Dismissed,
    /// Not known (the inventory key just changed): no icon until a sign proves it open (a
    /// Select item press on the panel) or closed (Escape, Space, a zone change); the key's
    /// presses alone never decide, so open and closed are never inverted.
    Unknown,
}

/// What the player or the game did, as exiled observes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The inventory key went down alone (no Ctrl, Alt, Shift or Windows key) with the game
    /// in front.
    InventoryKey,
    /// Escape went down with the game in front.
    Escape,
    /// Space went down with the game in front (the game's "close all panels"; a letter in a
    /// chat line).
    Space,
    /// A left click with the game in front, and where it landed on the panel.
    Click(ClickSpot),
    /// The game log saw the player enter a zone (or go back to the character selection).
    ZoneChange,
    /// Enter went down with the game in front (opens or sends the chat line); `alt`: Alt was
    /// held (Alt+Enter toggles fullscreen and changes nothing).
    Enter { alt: bool },
    /// The game window became (`true`) or stopped being (`false`) the foreground window; a
    /// minimized game is not.
    Foreground(bool),
    /// Where the cursor is: on the inventory panel (`true`) or not.
    Cursor(bool),
    /// A Select item press copied an item from the panel's equipment or grid, with the game
    /// in front: the panel is open.
    PressOnPanel,
}

/// What the icons do after a [`Signal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Show,
    Hide,
    /// Nothing changes on the screen.
    Keep,
}

impl Panel {
    /// The panel is believed open (the icons may still be hidden by the cursor rule).
    pub fn is_open(&self) -> bool {
        matches!(self.state, PanelState::Open { .. } | PanelState::Background)
    }

    /// The left clicks matter (the panel is open with the game in front): the mouse hook
    /// runs only then.
    pub fn watches_clicks(&self) -> bool {
        matches!(self.state, PanelState::Open { .. } | PanelState::Dismissed)
    }

    /// The icons should be on the screen.
    pub fn shows(&self) -> bool {
        matches!(self.state, PanelState::Open { hidden: false, .. })
    }

    /// A chat line is believed to be typed at `now`.
    pub fn in_chat(&self, now: Instant) -> bool {
        self.chat
            .is_some_and(|since| now.saturating_duration_since(since) < CHAT_FOR)
    }

    /// Applies `signal` at `now`.
    pub fn signal(&mut self, signal: Signal, now: Instant) -> Change {
        let was = self.shows();
        let chat = self.in_chat(now);
        if !chat {
            self.chat = None;
        }
        self.state = match (self.state, signal) {
            // The chat: Enter opens or sends it, Escape closes it; the keys typed in it
            // are letters, not the inventory key.
            (state, Signal::Enter { alt: true }) => state,
            (state, Signal::Enter { alt: false }) => {
                self.chat = if chat { None } else { Some(now) };
                state
            }
            (state, Signal::Escape) if chat => {
                self.chat = None;
                state
            }
            (state, Signal::InventoryKey | Signal::Space) if chat => state,
            // The item under the cursor was on the panel: it is open, whatever exiled believed.
            (_, Signal::PressOnPanel) => PanelState::Open {
                near: now,
                hidden: false,
            },
            // Unknown: the key toggles a panel whose state nobody knows; only a proof decides.
            (PanelState::Unknown, Signal::InventoryKey) => PanelState::Unknown,
            (PanelState::Closed, Signal::InventoryKey) => PanelState::Open {
                near: now,
                hidden: false,
            },
            // Open, hidden, in the background or dismissed by a click off it: the key closes
            // it, as the game does.
            (_, Signal::InventoryKey | Signal::Escape | Signal::Space | Signal::ZoneChange) => {
                PanelState::Closed
            }
            (
                PanelState::Open { .. } | PanelState::Dismissed,
                Signal::Click(ClickSpot::CloseButton),
            ) => PanelState::Closed,
            // The game keeps its inventory open on a click off it: dismissed, not closed,
            // so the next key is read as its close (never shows the icons over the world).
            (PanelState::Open { .. }, Signal::Click(ClickSpot::Outside)) => PanelState::Dismissed,
            (PanelState::Open { .. }, Signal::Click(ClickSpot::Panel)) => PanelState::Open {
                near: now,
                hidden: false,
            },
            (PanelState::Open { .. }, Signal::Foreground(false)) => PanelState::Background,
            (PanelState::Background, Signal::Foreground(true)) => PanelState::Open {
                near: now,
                hidden: false,
            },
            (PanelState::Open { .. }, Signal::Cursor(true)) => PanelState::Open {
                near: now,
                hidden: false,
            },
            (PanelState::Open { near, hidden }, Signal::Cursor(false)) => PanelState::Open {
                near,
                hidden: hidden || now.saturating_duration_since(near) >= AWAY_FOR,
            },
            (state, _) => state,
        };
        match (was, self.shows()) {
            (false, true) => Change::Show,
            (true, false) => Change::Hide,
            _ => Change::Keep,
        }
    }

    /// The game closed, or the icons were turned off: closed, no chat.
    pub fn reset(&mut self) {
        self.state = PanelState::Closed;
        self.chat = None;
    }

    /// The inventory key changed: what was believed came from the old key, so the panel is
    /// unknown until a Select item press on it proves it open or Escape, Space or a zone change
    /// prove it closed (no icon meanwhile).
    pub fn forget(&mut self) {
        self.state = PanelState::Unknown;
        self.chat = None;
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
        let at = press_at;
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
        assert!(
            e.iter()
                .any(|r| r.place == Place::Cell(Cell { column: 3, row: 2 }))
        );
    }

    #[test]
    fn rect_covers_the_grid() {
        let r = default_grid(client(1920, 1080)).rect();
        assert_eq!((r.x, r.y), (1273, 586));
        assert!(r.width >= 631 && r.height >= 263);
    }

    fn press_at<T>(column: u32, row: u32, identity: u64, data: T) -> Remembered<T> {
        Remembered {
            place: Place::Cell(Cell { column, row }),
            identity,
            data,
        }
    }

    // --- Equipment slots (47.png: 2560×1440, cells of 70.13 px) ---

    #[test]
    fn equipment_slots_sit_above_the_grid() {
        let g = default_grid(client(2560, 1440));
        let cell = g.cell_width;
        // The helmet: above the grid, centred over its 12 columns.
        let helmet = g.slot_area(EquipSlot::Helmet);
        assert!(helmet.top < g.top && helmet.top + helmet.height < g.top);
        let centre_x = helmet.left + helmet.width / 2.0;
        assert!((centre_x - (g.left + 6.0 * cell)).abs() < 0.2 * cell);
        // Every slot is above the grid, inside its width and the icons area.
        let icons = g.icons_area();
        for slot in EquipSlot::ALL {
            let a = g.slot_area(slot);
            assert!(a.top + a.height <= g.top, "{slot:?}");
            assert!(
                a.left >= g.left && a.left + a.width <= g.left + 12.0 * cell,
                "{slot:?}"
            );
            assert!(icons.contains(a.left, a.top), "{slot:?}");
        }
        // The panel holds the icons area.
        let panel = g.panel_area();
        assert!(panel.contains(icons.left, icons.top));
        assert!(panel.contains(g.left + 11.9 * cell, g.top + 4.9 * cell));
    }

    #[test]
    fn a_press_on_an_equipped_item_finds_its_slot() {
        let g = default_grid(client(2560, 1440));
        // Points in 47.png (its bottom edge 0.3 cell above the grid, left edge on the grid's).
        let at = |x: f64, y: f64| {
            let cell = g.cell_width;
            (g.left + x, g.top - 0.3 * cell - (654.0 - y))
        };
        let slot = |x, y| {
            let (x, y) = at(x, y);
            g.place_at(x, y)
        };
        let s = |slot| Some(Place::Slot { slot });
        assert_eq!(slot(137.0, 180.0), s(EquipSlot::Weapon1));
        assert_eq!(slot(412.0, 90.0), s(EquipSlot::Helmet));
        assert_eq!(slot(687.0, 180.0), s(EquipSlot::Weapon2));
        assert_eq!(slot(412.0, 286.0), s(EquipSlot::BodyArmour));
        assert_eq!(slot(549.0, 199.0), s(EquipSlot::Amulet));
        assert_eq!(slot(272.0, 285.0), s(EquipSlot::Ring1));
        assert_eq!(slot(549.0, 285.0), s(EquipSlot::Ring2));
        assert_eq!(slot(238.0, 409.0), s(EquipSlot::Gloves));
        assert_eq!(slot(412.0, 443.0), s(EquipSlot::Belt));
        assert_eq!(slot(585.0, 409.0), s(EquipSlot::Boots));
        assert_eq!(slot(238.0, 563.0), s(EquipSlot::Flask1));
        assert_eq!(slot(585.0, 563.0), s(EquipSlot::Flask2));
        assert_eq!(slot(340.0, 563.0), s(EquipSlot::Charm1));
        // The art between the slots is no slot.
        assert_eq!(slot(20.0, 400.0), None);
        assert_eq!(slot(290.0, 120.0), None);
        // The grid still wins below.
        assert_eq!(
            g.place_at(g.left + 1.0, g.top + 1.0),
            Some(Place::Cell(Cell { column: 0, row: 0 }))
        );
    }

    #[test]
    fn a_calibration_moves_the_slots_with_the_grid() {
        let c = client(1920, 1080);
        let cal = Calibration::from_clicks(c, (1230, 530), (1230 + 660, 530 + 240)).unwrap();
        let g = grid(c, &[cal]);
        let d = default_grid(c);
        let ratio = g.cell_width / d.cell_width;
        let a = g.slot_area(EquipSlot::Boots);
        let b = d.slot_area(EquipSlot::Boots);
        assert!((a.width - b.width * ratio).abs() < 0.01);
        assert!((a.top - (g.top - (d.top - b.top) * ratio)).abs() < 0.01);
    }

    #[test]
    fn slot_names_round_trip() {
        for slot in EquipSlot::ALL {
            assert_eq!(EquipSlot::from_pob_name(slot.pob_name()), Some(slot));
            assert!(crate::slot::SLOT_ORDER.contains(&slot.pob_name()));
        }
        assert_eq!(EquipSlot::from_pob_name("Weapon 1 Swap"), None);
    }

    #[test]
    fn an_equipped_item_leaves_its_old_cell() {
        let mut e = Vec::new();
        remember(&mut e, press_at(0, 0, 7, "ring"));
        remember(
            &mut e,
            Remembered {
                place: Place::Slot {
                    slot: EquipSlot::Ring1,
                },
                identity: 7,
                data: "ring",
            },
        );
        assert_eq!(e.len(), 1);
        assert!(matches!(e[0].place, Place::Slot { .. }));
    }

    // --- The panel (every sequence of the test20 report) ---

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// A key change while the game's inventory is open (#6): the new key's first press closes
    /// it in the game; it must never be read as an open (inverted icons).
    #[test]
    fn after_a_key_change_the_key_alone_never_inverts_the_panel() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        p.forget();
        assert!(!p.shows() && !p.is_open() && !p.watches_clicks());
        // The game's panel was open: this press closed it. Nothing shows.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(1)), Change::Keep);
        assert!(!p.shows());
        // And the next one (an open in the game) does not guess either.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(2)), Change::Keep);
        // An F2 that copied an item from the panel proves it open.
        assert_eq!(p.signal(Signal::PressOnPanel, t + secs(3)), Change::Show);
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(4)), Change::Hide);
    }

    #[test]
    fn after_a_key_change_a_close_sign_makes_the_key_work_again() {
        let t = Instant::now();
        for close in [Signal::Escape, Signal::Space, Signal::ZoneChange] {
            let mut p = Panel::default();
            p.forget();
            assert_eq!(p.signal(close, t), Change::Keep);
            assert_eq!(
                p.signal(Signal::InventoryKey, t + secs(1)),
                Change::Show,
                "{close:?}"
            );
        }
    }

    #[test]
    fn key_then_key_opens_and_closes() {
        let t = Instant::now();
        let mut p = Panel::default();
        assert_eq!(p.signal(Signal::InventoryKey, t), Change::Show);
        assert!(p.shows() && p.is_open());
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(2)), Change::Hide);
        assert!(!p.shows() && !p.is_open());
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(3)), Change::Show);
    }

    #[test]
    fn key_then_escape_closes_and_the_next_key_opens() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(p.signal(Signal::Escape, t + secs(1)), Change::Hide);
        // Closed for sure: the next press is an open.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(2)), Change::Show);
    }

    #[test]
    fn escape_while_closed_changes_nothing() {
        let t = Instant::now();
        let mut p = Panel::default();
        assert_eq!(p.signal(Signal::Escape, t), Change::Keep);
        assert!(!p.is_open());
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(1)), Change::Show);
    }

    #[test]
    fn letters_typed_in_the_chat_are_not_the_key() {
        // B, Enter, "b b" typed in the chat, Enter, B: the panel opened by the first B is
        // closed by the last one, whatever was typed.
        let t = Instant::now();
        let mut p = Panel::default();
        assert_eq!(p.signal(Signal::InventoryKey, t), Change::Show);
        assert_eq!(
            p.signal(Signal::Enter { alt: false }, t + secs(1)),
            Change::Keep
        );
        assert!(p.in_chat(t + secs(1)));
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(2)), Change::Keep);
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(3)), Change::Keep);
        assert!(p.shows());
        assert_eq!(
            p.signal(Signal::Enter { alt: false }, t + secs(4)),
            Change::Keep
        );
        assert!(!p.in_chat(t + secs(4)));
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(5)), Change::Hide);
        // Closed: a chat line with b in it does not open it either.
        p.signal(Signal::Enter { alt: false }, t + secs(6));
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(7)), Change::Keep);
        p.signal(Signal::Enter { alt: false }, t + secs(8));
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(9)), Change::Show);
    }

    #[test]
    fn escape_in_the_chat_closes_only_the_chat() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        p.signal(Signal::Enter { alt: false }, t + secs(1));
        assert_eq!(p.signal(Signal::Escape, t + secs(2)), Change::Keep);
        assert!(p.shows() && !p.in_chat(t + secs(2)));
        // Out of the chat, the key closes the panel and Escape would too.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(3)), Change::Hide);
        p.signal(Signal::InventoryKey, t + secs(4));
        assert_eq!(p.signal(Signal::Escape, t + secs(5)), Change::Hide);
    }

    #[test]
    fn alt_enter_is_fullscreen_not_the_chat() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(
            p.signal(Signal::Enter { alt: true }, t + secs(1)),
            Change::Keep
        );
        assert!(!p.in_chat(t + secs(1)));
        // The key still closes the panel.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(2)), Change::Hide);
        // Alt+Enter in a chat line does not send it either.
        p.signal(Signal::Enter { alt: false }, t + secs(3));
        p.signal(Signal::Enter { alt: true }, t + secs(4));
        assert!(p.in_chat(t + secs(4)));
    }

    #[test]
    fn a_chat_is_forgotten_after_about_twenty_seconds() {
        assert_eq!(CHAT_FOR, Duration::from_secs(20));
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::Enter { alt: false }, t);
        assert!(p.in_chat(t + CHAT_FOR - secs(1)));
        assert!(!p.in_chat(t + CHAT_FOR));
    }

    #[test]
    fn a_chat_left_open_ends_by_itself() {
        // The chat closed unseen (a click on the game world): after CHAT_FOR the key counts
        // again.
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::Enter { alt: false }, t);
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(5)), Change::Keep);
        assert_eq!(p.signal(Signal::InventoryKey, t + CHAT_FOR), Change::Show);
        // That stale chat is gone: the next Enter opens a new one.
        p.signal(Signal::Enter { alt: false }, t + CHAT_FOR + secs(1));
        assert!(p.in_chat(t + CHAT_FOR + secs(2)));
    }

    #[test]
    fn alt_tab_hides_and_the_return_brings_them_back() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(
            p.signal(Signal::Foreground(false), t + secs(1)),
            Change::Hide
        );
        assert!(!p.shows() && p.is_open());
        // Nothing reaches the game meanwhile; the panel stays open in it.
        assert_eq!(p.signal(Signal::Cursor(true), t + secs(2)), Change::Keep);
        assert_eq!(
            p.signal(Signal::Foreground(true), t + secs(30)),
            Change::Show
        );
        // The panel is still open: the key closes it.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(31)), Change::Hide);
    }

    #[test]
    fn alt_tab_while_closed_shows_nothing() {
        let t = Instant::now();
        let mut p = Panel::default();
        assert_eq!(p.signal(Signal::Foreground(false), t), Change::Keep);
        assert_eq!(
            p.signal(Signal::Foreground(true), t + secs(5)),
            Change::Keep
        );
        assert!(!p.is_open());
    }

    #[test]
    fn minimize_and_restore() {
        // A minimized game is not the foreground window: same as alt-tab.
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(
            p.signal(Signal::Foreground(false), t + secs(1)),
            Change::Hide
        );
        // Escape in the restored game closes it.
        assert_eq!(
            p.signal(Signal::Foreground(true), t + secs(60)),
            Change::Show
        );
        assert_eq!(p.signal(Signal::Escape, t + secs(61)), Change::Hide);
        // Minimized while closed, restored: still closed.
        p.signal(Signal::Foreground(false), t + secs(62));
        assert_eq!(
            p.signal(Signal::Foreground(true), t + secs(63)),
            Change::Keep
        );
        assert!(!p.is_open());
    }

    #[test]
    fn the_cursor_away_hides_them_until_it_returns() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(p.signal(Signal::Cursor(false), t + secs(1)), Change::Keep);
        assert_eq!(p.signal(Signal::Cursor(false), t + AWAY_FOR), Change::Hide);
        assert!(p.is_open() && !p.shows());
        assert_eq!(p.signal(Signal::Cursor(false), t + secs(20)), Change::Keep);
        assert_eq!(p.signal(Signal::Cursor(true), t + secs(21)), Change::Show);
        // On the panel, the time away starts over.
        assert_eq!(p.signal(Signal::Cursor(false), t + secs(22)), Change::Keep);
        // Still open: the key closes it, and the next one opens it (in step).
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(23)), Change::Hide);
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(24)), Change::Show);
    }

    #[test]
    fn hidden_by_the_cursor_the_key_still_closes() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        p.signal(Signal::Cursor(false), t + AWAY_FOR + secs(1));
        assert!(!p.shows());
        // Closing an open panel whose icons are already hidden: nothing to hide, and the
        // next press opens.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(10)), Change::Keep);
        assert!(!p.is_open());
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(11)), Change::Show);
    }

    #[test]
    fn an_unseen_close_shows_only_over_the_panel_and_escape_resyncs() {
        // The player closes the inventory with a mouse click exiled cannot see: the icons
        // stay only while the cursor is on where the panel was, and hide once it leaves.
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        p.signal(Signal::Cursor(false), t + secs(1));
        assert_eq!(
            p.signal(Signal::Cursor(false), t + secs(1) + AWAY_FOR),
            Change::Hide
        );
        // Escape is a close for sure: in step again.
        p.signal(Signal::Escape, t + secs(30));
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(31)), Change::Show);
    }

    // --- Closing without the key (change `inventory-close-x`, test24) ---

    #[test]
    fn the_close_button_sits_at_the_right_end_of_the_header() {
        for (w, h) in [(1920, 1080), (2560, 1440), (2560, 1080), (1280, 1024)] {
            let c = client(w, h);
            let g = default_grid(c);
            let x = g.close_button_area();
            // Inside the panel, above the equipment, right of every slot.
            let panel = g.panel_area();
            assert!(panel.contains(x.left, x.top), "{w}x{h}");
            assert!(x.top + x.height <= g.top + EQUIPMENT_TOP * g.cell_height + 0.01);
            for slot in EquipSlot::ALL {
                let a = g.slot_area(slot);
                let overlaps = a.left < x.left + x.width
                    && x.left < a.left + a.width
                    && a.top < x.top + x.height
                    && x.top < a.top + a.height;
                assert!(!overlaps, "{slot:?} at {w}x{h}");
            }
            // Its top edge is the client's at the reference layout's proportions.
            assert!(x.top >= f64::from(c.y) - 1.0, "{w}x{h}");
        }
        // 1080p: the X near the top-right corner of the screen is the close button.
        let c = client(1920, 1080);
        let g = default_grid(c);
        assert_eq!(g.click_at(c, 1890.0, 25.0), Some(ClickSpot::CloseButton));
        assert_eq!(g.click_at(c, 1900.0, 50.0), Some(ClickSpot::CloseButton));
        // 1440p, same place scaled.
        let c = client(2560, 1440);
        let g = default_grid(c);
        assert_eq!(g.click_at(c, 2520.0, 33.0), Some(ClickSpot::CloseButton));
    }

    #[test]
    fn clicks_on_items_and_slots_stay_on_the_panel() {
        let c = client(1920, 1080);
        let g = default_grid(c);
        // Every cell's centre and every slot's centre.
        for column in 0..COLUMNS {
            for row in 0..ROWS {
                let a = g.cell_area(Cell { column, row });
                let (x, y) = (a.left + a.width / 2.0, a.top + a.height / 2.0);
                assert_eq!(g.click_at(c, x, y), Some(ClickSpot::Panel));
            }
        }
        for slot in EquipSlot::ALL {
            let a = g.slot_area(slot);
            let (x, y) = (a.left + a.width / 2.0, a.top + a.height / 2.0);
            assert_eq!(g.click_at(c, x, y), Some(ClickSpot::Panel), "{slot:?}");
        }
        // The header's title, the frame between the slots and the gold row below the grid.
        assert_eq!(g.click_at(c, 1590.0, 30.0), Some(ClickSpot::Panel));
        assert_eq!(g.click_at(c, 1285.0, 400.0), Some(ClickSpot::Panel));
        assert_eq!(g.click_at(c, 1500.0, 870.0), Some(ClickSpot::Panel));
    }

    #[test]
    fn clicks_off_the_panel_are_outside_and_off_the_client_nothing() {
        let c = client(1920, 1080);
        let g = default_grid(c);
        // The game world, the stash or a vendor on the left, below the panel.
        assert_eq!(g.click_at(c, 600.0, 500.0), Some(ClickSpot::Outside));
        assert_eq!(g.click_at(c, 1200.0, 700.0), Some(ClickSpot::Outside));
        assert_eq!(g.click_at(c, 1600.0, 1050.0), Some(ClickSpot::Outside));
        // Another monitor, the taskbar: not the game.
        assert_eq!(g.click_at(c, -10.0, 500.0), None);
        assert_eq!(g.click_at(c, 1890.0, 1085.0), None);
        // A window moved on the desktop: the same rule from its corner.
        let moved = ScreenRect {
            x: -1920,
            y: 100,
            width: 1920,
            height: 1080,
        };
        let g = default_grid(moved);
        assert_eq!(
            g.click_at(moved, -30.0, 125.0),
            Some(ClickSpot::CloseButton)
        );
        assert_eq!(g.click_at(moved, -1000.0, 600.0), Some(ClickSpot::Outside));
    }

    #[test]
    fn a_calibration_moves_the_close_button_with_the_grid() {
        let c = client(1920, 1080);
        let cal = Calibration::from_clicks(c, (1230, 530), (1230 + 660, 530 + 240)).unwrap();
        let g = grid(c, &[cal]);
        let x = g.close_button_area();
        assert!((x.left - (g.left + 10.9 * g.cell_width)).abs() < 0.01);
        assert!((x.width - 1.6 * g.cell_width).abs() < 0.01);
    }

    #[test]
    fn the_close_button_closes_the_panel() {
        // test24: inventory opened with I, closed with the panel's X: the icons go.
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert!(p.watches_clicks());
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::CloseButton), t + secs(2)),
            Change::Hide
        );
        assert!(!p.is_open() && !p.watches_clicks());
        // In step: the next I opens.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(3)), Change::Show);
    }

    #[test]
    fn clicks_on_the_panel_keep_it_and_bring_the_icons_back() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        for n in 1..10 {
            assert_eq!(
                p.signal(Signal::Click(ClickSpot::Panel), t + secs(n)),
                Change::Keep
            );
        }
        assert!(p.shows());
        // Hidden by the cursor rule, a click on the panel shows them again.
        p.signal(Signal::Cursor(false), t + secs(30));
        assert!(!p.shows());
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::Panel), t + secs(31)),
            Change::Show
        );
    }

    #[test]
    fn rule_equipped_items_saved_for_a_character_come_back_after_a_restart() {
        // R-INV-013: after closing exiled and the game, the remembered items start empty;
        // the equipped items saved for the character are put back, so the icons draw again.
        let slot = |slot| Place::Slot { slot };
        let saved = |id: u64, place| Remembered {
            place,
            identity: id,
            data: id,
        };
        let mut entries: Vec<Remembered<u64>> = Vec::new();
        let put = restore_equipped(
            &mut entries,
            vec![
                saved(1, slot(EquipSlot::Helmet)),
                saved(2, slot(EquipSlot::Amulet)),
                saved(3, Place::Cell(Cell { column: 0, row: 0 })),
            ],
        );
        assert_eq!(put, 2, "the equipment comes back, never the bag");
        let (icons, pressed) = drawn(&entries, true, None, |d| *d);
        assert_eq!(icons.len(), 2, "both equipped icons are drawn again");
        assert!(pressed.contains(&EquipSlot::Helmet) && pressed.contains(&EquipSlot::Amulet));
        // A press of this run on a slot wins over what was saved there.
        let mut entries = vec![saved(9, slot(EquipSlot::Helmet))];
        let put = restore_equipped(
            &mut entries,
            vec![
                saved(1, slot(EquipSlot::Helmet)),
                saved(2, slot(EquipSlot::Amulet)),
            ],
        );
        assert_eq!(put, 1);
        assert_eq!(entries[0].data, 9, "the newer press is kept");
    }

    #[test]
    fn rule_the_mouse_hook_runs_only_while_the_panel_is_open_in_the_game() {
        // R-POL-016: the low-level mouse hook is installed only when `watches_clicks` is true
        // (`inventory.rs`, `sync_clicks`); outside that it is gone.
        let t = Instant::now();
        let mut p = Panel::default();
        assert!(!p.watches_clicks(), "closed: no hook");
        p.signal(Signal::InventoryKey, t);
        assert!(p.watches_clicks(), "open with the game in front: hook");
        p.signal(Signal::Foreground(false), t + secs(1));
        assert!(!p.watches_clicks(), "the game left the front: no hook");
        p.signal(Signal::Foreground(true), t + secs(2));
        assert!(p.watches_clicks(), "back in front: hook again");
        p.signal(Signal::Escape, t + secs(3));
        assert!(!p.watches_clicks(), "closed by Escape: no hook");
        p.signal(Signal::InventoryKey, t + secs(4));
        p.signal(Signal::ZoneChange, t + secs(5));
        assert!(!p.watches_clicks(), "a zone change closes it: no hook");
        p.signal(Signal::InventoryKey, t + secs(6));
        p.signal(Signal::Click(ClickSpot::CloseButton), t + secs(7));
        assert!(!p.watches_clicks(), "closed by its X: no hook");
    }

    #[test]
    fn a_click_off_the_panel_closes_it() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::Outside), t + secs(1)),
            Change::Hide
        );
        assert!(!p.is_open());
        // Hidden by the cursor rule: closed too, nothing to hide.
        p.signal(Signal::InventoryKey, t + secs(2));
        p.signal(Signal::Cursor(false), t + secs(2) + AWAY_FOR);
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::Outside), t + secs(20)),
            Change::Keep
        );
        assert!(!p.is_open());
    }

    #[test]
    fn clicks_do_nothing_while_closed_or_in_the_background() {
        let t = Instant::now();
        let mut p = Panel::default();
        for spot in [ClickSpot::CloseButton, ClickSpot::Panel, ClickSpot::Outside] {
            assert_eq!(p.signal(Signal::Click(spot), t), Change::Keep);
            assert!(!p.is_open());
        }
        p.signal(Signal::InventoryKey, t);
        p.signal(Signal::Foreground(false), t + secs(1));
        assert!(!p.watches_clicks());
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::Outside), t + secs(2)),
            Change::Keep
        );
        assert_eq!(
            p.signal(Signal::Foreground(true), t + secs(3)),
            Change::Show
        );
    }

    #[test]
    fn space_closes_all_panels_but_is_a_letter_in_the_chat() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(p.signal(Signal::Space, t + secs(1)), Change::Hide);
        assert!(!p.is_open());
        assert_eq!(p.signal(Signal::Space, t + secs(2)), Change::Keep);
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(3)), Change::Show);
        // "trade bob please": the spaces in the chat line change nothing.
        p.signal(Signal::Enter { alt: false }, t + secs(4));
        assert_eq!(p.signal(Signal::Space, t + secs(5)), Change::Keep);
        assert!(p.shows());
        p.signal(Signal::Enter { alt: false }, t + secs(6));
        assert_eq!(p.signal(Signal::Space, t + secs(7)), Change::Hide);
    }

    #[test]
    fn a_zone_change_closes_it_even_in_the_background() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        assert_eq!(p.signal(Signal::ZoneChange, t + secs(1)), Change::Hide);
        assert!(!p.is_open());
        p.signal(Signal::InventoryKey, t + secs(2));
        p.signal(Signal::Foreground(false), t + secs(3));
        assert_eq!(p.signal(Signal::ZoneChange, t + secs(4)), Change::Keep);
        assert!(!p.is_open());
        // Back in front: nothing shows, the panel is closed.
        assert_eq!(
            p.signal(Signal::Foreground(true), t + secs(5)),
            Change::Keep
        );
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(6)), Change::Show);
    }

    #[test]
    fn reset_closes() {
        let t = Instant::now();
        let mut p = Panel::default();
        p.signal(Signal::InventoryKey, t);
        p.signal(Signal::Enter { alt: false }, t);
        p.reset();
        assert!(!p.is_open() && !p.in_chat(t));
    }

    /// A calibration of 1920x1080 that matches the default layout's first and last cells.
    fn calibrated() -> Vec<Calibration> {
        calibrated_for(client(1920, 1080))
    }

    /// A calibration of client `c`, clicked on its default layout's corner cells.
    fn calibrated_for(c: ScreenRect) -> Vec<Calibration> {
        let g = default_grid(c);
        let centre = |col: f64, row: f64| {
            (
                (g.left + (col + 0.5) * g.cell_width).round() as i32,
                (g.top + (row + 0.5) * g.cell_height).round() as i32,
            )
        };
        vec![Calibration::from_clicks(c, centre(0.0, 0.0), centre(11.0, 4.0)).unwrap()]
    }

    fn centre_of(area: Area) -> (f64, f64) {
        (area.left + area.width / 2.0, area.top + area.height / 2.0)
    }

    #[test]
    fn a_press_on_an_equipment_slot_is_equipped_there() {
        let cal = calibrated();
        let c = client(1920, 1080);
        let g = grid(c, &cal);
        for slot in EquipSlot::ALL {
            let at = centre_of(g.slot_area(slot));
            assert_eq!(
                press_place(Some(c), Some(at), &cal),
                PressPlace::Equipped { slot },
                "{slot:?}"
            );
        }
    }

    #[test]
    fn a_press_on_the_bag_or_off_the_panel_is_not_equipped() {
        let cal = calibrated();
        let c = client(1920, 1080);
        let g = grid(c, &cal);
        let cell = centre_of(g.cell_area(Cell { column: 3, row: 2 }));
        assert_eq!(press_place(Some(c), Some(cell), &cal), PressPlace::Bag);
        // The stash side of the screen.
        assert_eq!(
            press_place(Some(c), Some((300.0, 500.0)), &cal),
            PressPlace::Elsewhere
        );
        assert_eq!(PressPlace::Bag.equipped(), None);
    }

    #[test]
    fn presses_in_the_gaps_of_the_default_layout_find_the_slot_next_to_them() {
        // Real F2 presses at 2560x1440 (client pixels, no calibration) that were "off the
        // grid and the equipment" before: each lands in a gap next to an equipped item.
        let c = client(2560, 1440);
        let presses = [
            (2016.0, 421.0),
            (1982.0, 434.0),
            (2115.0, 609.0),
            (2137.0, 593.0),
        ];
        for p in presses {
            assert!(
                matches!(
                    press_place(Some(c), Some(p), &[]),
                    PressPlace::Equipped { .. }
                ),
                "{p:?}"
            );
        }
        // Below the belt, above the charms: the belt.
        assert_eq!(
            press_place(Some(c), Some((2137.0, 593.0)), &[]),
            PressPlace::Equipped {
                slot: EquipSlot::Belt
            }
        );
        // Between the ring and the gloves: the one the pressed item fits.
        let gloves = |s: EquipSlot| s == EquipSlot::Gloves;
        let ring = |s: EquipSlot| s == EquipSlot::Ring1;
        for p in [(2016.0, 421.0), (1982.0, 434.0)] {
            assert_eq!(
                press_place_for(Some(c), Some(p), &[], gloves),
                PressPlace::Equipped {
                    slot: EquipSlot::Gloves
                },
                "{p:?}"
            );
            assert_eq!(
                press_place_for(Some(c), Some(p), &[], ring),
                PressPlace::Equipped {
                    slot: EquipSlot::Ring1
                },
                "{p:?}"
            );
        }
        // Far from every slot (the panel's frame, the stash side): still nothing.
        let g = default_grid(c);
        let frame = (g.left - 0.6 * g.cell_width, g.top - 5.0 * g.cell_height);
        assert_eq!(
            press_place(Some(c), Some(frame), &[]),
            PressPlace::Elsewhere
        );
        assert_eq!(
            press_place(Some(c), Some((300.0, 500.0)), &[]),
            PressPlace::Elsewhere
        );
        // The slots never overlap: a press on a slot is that slot, never a neighbour.
        for a in EquipSlot::ALL {
            for b in EquipSlot::ALL.into_iter().filter(|b| *b != a) {
                let (ra, rb) = (g.slot_area(a), g.slot_area(b));
                let overlap = ra.left < rb.left + rb.width
                    && rb.left < ra.left + ra.width
                    && ra.top < rb.top + rb.height
                    && rb.top < ra.top + ra.height;
                assert!(!overlap, "{a:?} {b:?}");
            }
        }
    }

    /// RULES.md R-INV-012: gear is saved only with the panel believed open or proven open
    /// by this press itself; a copyable thing in the game world where the closed panel
    /// would be is never saved as gear.
    #[test]
    fn rule_gear_is_saved_only_with_the_panel_open_or_proven_open() {
        let c = client(2560, 1440);
        let g = default_grid(c);
        let helmet = g.slot_area(EquipSlot::Helmet);
        let on_slot = (
            helmet.left + helmet.width / 2.0,
            helmet.top + helmet.height / 2.0,
        );
        let gap = (2016.0, 421.0);
        let equipped = |at| press_place(Some(c), Some(at), &[]);
        assert!(
            equipped(gap).equipped().is_some(),
            "the gap snaps to a slot"
        );
        let place =
            |at, open, copied| gear_place(equipped(at), Some(c), Some(at), &[], open, copied);
        // Believed open: saved, on the slot and in a gap next to it (snapped).
        assert_eq!(place(on_slot, true, true), equipped(on_slot));
        assert_eq!(place(gap, true, false), equipped(gap));
        // Believed closed, but this press copied the item from the slot itself: proven.
        assert_eq!(place(on_slot, false, true), equipped(on_slot));
        // Believed closed and no proof: never saved (a ground label in a gap, an old
        // clipboard), only priced.
        assert_eq!(place(gap, false, true), PressPlace::Elsewhere);
        assert_eq!(place(on_slot, false, false), PressPlace::Elsewhere);
        // Not equipped places are left as they are; no cursor is unknown.
        assert_eq!(
            gear_place(PressPlace::Bag, Some(c), Some(gap), &[], false, false),
            PressPlace::Bag
        );
        assert_eq!(
            gear_place(equipped(on_slot), None, None, &[], true, true),
            PressPlace::Unknown
        );
    }

    #[test]
    fn only_a_press_on_a_cell_or_a_slot_proves_the_panel_open() {
        let c = client(2560, 1440);
        let g = default_grid(c);
        // On a cell and on a slot: the item was on the panel.
        let cell = (g.left + 0.5 * g.cell_width, g.top + 0.5 * g.cell_height);
        assert!(g.proves_open(cell.0, cell.1));
        let helmet = g.slot_area(EquipSlot::Helmet);
        assert!(g.proves_open(
            helmet.left + helmet.width / 2.0,
            helmet.top + helmet.height / 2.0
        ));
        // In a gap between slots (saved as the slot next to it, but no proof), on the
        // panel's frame and in the game world: no.
        for (x, y) in [(2016.0, 421.0), (1982.0, 434.0), (2137.0, 593.0)] {
            assert!(g.place_at(x, y).is_some(), "{x}, {y} is still saved");
            assert!(!g.proves_open(x, y), "{x}, {y}");
        }
        assert!(!g.proves_open(g.left - 0.6 * g.cell_width, g.top - 5.0 * g.cell_height));
        assert!(!g.proves_open(300.0, 500.0));
    }

    #[test]
    fn without_a_calibration_the_default_layout_finds_the_equipped_slot() {
        // Denilson's 2560x1440 with no calibration: the icons sit on the slots, so an F2 on
        // the helmet is a press on the helmet (it saves), as on a calibrated panel.
        for c in [client(2560, 1440), client(1920, 1080)] {
            let g = default_grid(c);
            for slot in [EquipSlot::Helmet, EquipSlot::Ring1, EquipSlot::Weapon1] {
                assert_eq!(
                    press_place(Some(c), Some(centre_of(g.slot_area(slot))), &[]),
                    PressPlace::Equipped { slot },
                    "{c:?}"
                );
            }
            let cell = centre_of(g.cell_area(Cell { column: 3, row: 2 }));
            assert_eq!(press_place(Some(c), Some(cell), &[]), PressPlace::Bag);
            // A calibration of another client size leaves this one on the default layout.
            assert_eq!(
                press_place(
                    Some(c),
                    Some(centre_of(g.slot_area(EquipSlot::Helmet))),
                    &calibrated_for(client(3440, 1440))
                ),
                PressPlace::Equipped {
                    slot: EquipSlot::Helmet
                }
            );
        }
        // The game not in front, or no cursor: unknown, nothing saved.
        let c = client(1920, 1080);
        let helmet = centre_of(default_grid(c).slot_area(EquipSlot::Helmet));
        assert_eq!(press_place(None, Some(helmet), &[]), PressPlace::Unknown);
        assert_eq!(press_place(Some(c), None, &[]), PressPlace::Unknown);
    }

    #[test]
    fn the_equipped_values_toggle_hides_only_the_equipment_icons() {
        let cell = Place::Cell(Cell { column: 0, row: 0 });
        let slot = Place::Slot {
            slot: EquipSlot::Helmet,
        };
        assert!(icon_shows(cell, true) && icon_shows(slot, true));
        assert!(icon_shows(cell, false));
        assert!(!icon_shows(slot, false));
    }

    #[test]
    fn equipped_values_off_stays_off_on_every_refresh_and_two_toggles_restore_them() {
        let places = [
            Place::Cell(Cell { column: 3, row: 1 }),
            Place::Slot {
                slot: EquipSlot::Helmet,
            },
            Place::Slot {
                slot: EquipSlot::Weapon1,
            },
        ];
        let drawn = |values: bool| -> Vec<Place> {
            places
                .iter()
                .copied()
                .filter(|p| icon_shows(*p, values))
                .collect()
        };
        let on = drawn(true);
        assert_eq!(on.len(), 3);
        let mut values = true;
        values = !values;
        // Off: every redraw (the inventory closed and opened again, a new press) draws the
        // bag only.
        for _ in 0..3 {
            assert_eq!(drawn(values), vec![places[0]]);
        }
        values = !values;
        assert_eq!(drawn(values), on);
    }

    fn entry(place: Place, identity: u64) -> Remembered<u64> {
        Remembered {
            place,
            identity,
            data: identity,
        }
    }

    #[test]
    fn a_bag_icon_lives_only_until_the_next_press() {
        let helmet = Place::Slot {
            slot: EquipSlot::Helmet,
        };
        let a = Place::Cell(Cell { column: 1, row: 1 });
        let b = Place::Cell(Cell { column: 5, row: 2 });
        let mut list = Vec::new();
        remember_press(&mut list, entry(helmet, 1));
        remember_press(&mut list, entry(a, 2));
        assert_eq!(list.len(), 2);
        // The next press on the bag: the earlier bag icon goes, the helmet stays.
        remember_press(&mut list, entry(b, 3));
        assert_eq!(list.iter().map(|e| e.data).collect::<Vec<_>>(), vec![1, 3]);
        // The next press on a slot drops the bag icon too.
        remember_press(
            &mut list,
            entry(
                Place::Slot {
                    slot: EquipSlot::Ring1,
                },
                4,
            ),
        );
        assert_eq!(list.iter().map(|e| e.data).collect::<Vec<_>>(), vec![1, 4]);
    }

    #[test]
    fn an_item_priced_by_the_badge_on_screen_gets_one_pill_not_two() {
        // F2 on the equipped helmet (press 7) with the inventory open: the badge at the
        // cursor already shows its price, so the helmet's slot icon waits for the badge.
        let helmet = Place::Slot {
            slot: EquipSlot::Helmet,
        };
        let boots = Place::Slot {
            slot: EquipSlot::Boots,
        };
        let cell = Place::Cell(Cell { column: 2, row: 1 });
        let mut list = Vec::new();
        remember(&mut list, entry(boots, 3));
        remember(&mut list, entry(cell, 5));
        remember_press(&mut list, entry(helmet, 7));
        let places = |badge: Option<u64>| -> Vec<Place> {
            drawn(&list, true, badge, |id| *id)
                .0
                .into_iter()
                .map(|e| e.place)
                .collect()
        };
        assert_eq!(places(Some(7)), vec![boots]);
        // The helmet stays pressed: its captured gear price does not take the icon's place.
        let (_, pressed) = drawn(&list, true, Some(7), |id| *id);
        assert!(pressed.contains(&EquipSlot::Helmet) && pressed.contains(&EquipSlot::Boots));
        // The badge went: the helmet's icon comes back, once.
        assert_eq!(places(None), vec![boots, helmet]);
        // The badge of another press (off the panel) covers nothing here.
        assert_eq!(places(Some(99)), vec![boots, helmet]);
        // Equipped values off: only the bag, and the bag item of the badge waits too.
        remember(&mut list, entry(cell, 8));
        assert_eq!(
            drawn(&list, false, Some(8), |id| *id).0.len(),
            0,
            "the bag item under the badge is drawn by the badge alone"
        );
        assert_eq!(drawn(&list, false, None, |id| *id).0.len(), 1);
    }

    #[test]
    fn answering_which_character_keeps_the_items_pressed_while_unsure() {
        let helmet = Place::Slot {
            slot: EquipSlot::Helmet,
        };
        let boots = Place::Slot {
            slot: EquipSlot::Boots,
        };
        let ring = Place::Slot {
            slot: EquipSlot::Ring1,
        };
        // Known before: helmet 1 and boots 2. Pressed while unsure: a new helmet (3) and
        // the ring (4).
        let mut known = vec![entry(helmet, 1), entry(boots, 2)];
        let unsure = vec![entry(helmet, 3), entry(ring, 4)];
        adopt(unsure, &mut known);
        let mut ids: Vec<_> = known.iter().map(|e| e.data).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec![2, 3, 4], "the newer helmet wins, nothing is lost");
    }

    #[test]
    fn a_new_login_drops_only_the_unknown_characters_items() {
        let mut lists = std::collections::HashMap::new();
        lists.insert(("Dawn", Some("Fenrir")), vec![1]);
        lists.insert(("Dawn", None), vec![2]);
        lists.insert(("Standard", None), vec![3]);
        assert!(drop_unknown(&mut lists));
        assert_eq!(lists.len(), 1);
        assert!(lists.contains_key(&("Dawn", Some("Fenrir"))));
        assert!(!drop_unknown(&mut lists), "nothing left to drop");
    }

    #[test]
    fn closing_or_dismissing_forgets_only_the_bag() {
        let mut list = vec![
            entry(
                Place::Slot {
                    slot: EquipSlot::Boots,
                },
                1,
            ),
            entry(Place::Cell(Cell { column: 0, row: 0 }), 2),
        ];
        assert!(forget_bag(&mut list));
        assert_eq!(list.len(), 1);
        assert!(matches!(list[0].place, Place::Slot { .. }));
        // Nothing left to forget.
        assert!(!forget_bag(&mut list));
    }

    #[test]
    fn press_place_follows_the_game_window_at_any_resolution_and_offset() {
        // Calibrated from the default layout of each client, wherever the window is: the
        // same slot and cell come back for 1080p, 1440p, 4K, ultrawide, a window not at
        // 0,0 and a game on a secondary monitor.
        let clients = [
            client(1920, 1080),
            client(2560, 1440),
            client(3840, 2160),
            client(3440, 1440),
            ScreenRect {
                x: 320,
                y: 180,
                width: 1280,
                height: 720,
            },
            ScreenRect {
                x: 1920,
                y: -200,
                width: 2560,
                height: 1440,
            },
        ];
        for c in clients {
            let g = default_grid(c);
            let centre = |col: f64, row: f64| {
                (
                    (g.left + (col + 0.5) * g.cell_width).round() as i32 - c.x,
                    (g.top + (row + 0.5) * g.cell_height).round() as i32 - c.y,
                )
            };
            let cal =
                vec![Calibration::from_clicks(c, centre(0.0, 0.0), centre(11.0, 4.0)).unwrap()];
            let cal_grid = grid(c, &cal);
            // The calibration lands within a pixel of the layout.
            assert!((cal_grid.left - g.left).abs() <= 1.0, "{c:?}");
            let helmet = centre_of(cal_grid.slot_area(EquipSlot::Helmet));
            assert_eq!(
                press_place(Some(c), Some(helmet), &cal),
                PressPlace::Equipped {
                    slot: EquipSlot::Helmet
                },
                "{c:?}"
            );
            let cell = centre_of(cal_grid.cell_area(Cell { column: 6, row: 3 }));
            assert_eq!(
                press_place(Some(c), Some(cell), &cal),
                PressPlace::Bag,
                "{c:?}"
            );
            // The same window at another size: that calibration is not reused; the default
            // layout of that size places the press.
            let other = ScreenRect {
                width: c.width + 100,
                ..c
            };
            let default_helmet = centre_of(default_grid(other).slot_area(EquipSlot::Helmet));
            assert_eq!(
                press_place(Some(other), Some(default_helmet), &cal),
                PressPlace::Equipped {
                    slot: EquipSlot::Helmet
                }
            );
        }
    }

    #[test]
    fn a_press_on_the_panel_proves_it_open() {
        let t0 = Instant::now();
        // A key exiled missed: believed closed while open in the game.
        let mut panel = Panel::default();
        assert_eq!(panel.signal(Signal::PressOnPanel, t0), Change::Show);
        assert!(panel.shows());
        assert!(panel.watches_clicks());
        // Already open: nothing changes on the screen, and the press never closes it.
        assert_eq!(panel.signal(Signal::PressOnPanel, t0), Change::Keep);
        assert!(panel.is_open());
        // Hidden by the cursor rule: the press (the cursor is on the panel) shows them again.
        let later = t0 + AWAY_FOR + Duration::from_secs(1);
        panel.signal(Signal::Cursor(false), later);
        assert!(!panel.shows());
        assert_eq!(panel.signal(Signal::PressOnPanel, later), Change::Show);
        // The next inventory key closes it, as the game does.
        assert_eq!(panel.signal(Signal::InventoryKey, later), Change::Hide);
        assert!(!panel.is_open());
    }

    /// Every signal but the two that can show the icons (the key on a closed panel, a press
    /// that copied an item from the panel).
    fn quiet_signals() -> Vec<Signal> {
        vec![
            Signal::Escape,
            Signal::Space,
            Signal::ZoneChange,
            Signal::Enter { alt: false },
            Signal::Enter { alt: true },
            Signal::Foreground(true),
            Signal::Foreground(false),
            Signal::Cursor(true),
            Signal::Cursor(false),
            Signal::Click(ClickSpot::Panel),
            Signal::Click(ClickSpot::CloseButton),
            Signal::Click(ClickSpot::Outside),
        ]
    }

    #[test]
    fn rule_a_key_after_a_click_off_never_shows_the_icons_over_the_closed_panel() {
        // test37 (1.0.2): B opens the inventory, a click on the game world (walking) hides
        // the icons while the game keeps the inventory open, and the next B closes it in the
        // game. That B used to be read as an open: the icons were drawn over the world with
        // the inventory closed, and every later B stayed inverted.
        let t = Instant::now();
        let mut p = Panel::default();
        assert_eq!(p.signal(Signal::InventoryKey, t), Change::Show);
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::Outside), t + secs(1)),
            Change::Hide
        );
        assert!(!p.shows() && !p.is_open());
        // The game closes its inventory: nothing shows.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(2)), Change::Keep);
        assert!(!p.shows() && !p.is_open());
        // In step with the game again: the next B opens it, the one after closes it.
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(3)), Change::Show);
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(4)), Change::Hide);
        // Hidden by the cursor rule, then a click off: the same.
        p.signal(Signal::InventoryKey, t + secs(5));
        p.signal(Signal::Cursor(false), t + secs(5) + AWAY_FOR);
        assert_eq!(
            p.signal(Signal::Click(ClickSpot::Outside), t + secs(20)),
            Change::Keep
        );
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(21)), Change::Keep);
        assert!(!p.shows());
        assert_eq!(p.signal(Signal::InventoryKey, t + secs(22)), Change::Show);
    }

    #[test]
    fn a_dismissed_panel_is_closed_by_its_x_and_every_close_sign_and_opened_by_a_press() {
        let t = Instant::now();
        let dismissed = || {
            let mut p = Panel::default();
            p.signal(Signal::InventoryKey, t);
            p.signal(Signal::Click(ClickSpot::Outside), t + secs(1));
            p
        };
        // Still watched: its X is a real close, so the next key opens.
        for close in [
            Signal::Click(ClickSpot::CloseButton),
            Signal::Escape,
            Signal::Space,
            Signal::ZoneChange,
        ] {
            let mut p = dismissed();
            assert!(p.watches_clicks() && !p.is_open());
            assert_eq!(p.signal(close, t + secs(2)), Change::Keep, "{close:?}");
            assert!(!p.watches_clicks(), "{close:?}");
            assert_eq!(
                p.signal(Signal::InventoryKey, t + secs(3)),
                Change::Show,
                "{close:?}"
            );
        }
        // More clicks off it, on it, the cursor, the focus: no icon, still dismissed.
        let mut p = dismissed();
        for s in [
            Signal::Click(ClickSpot::Outside),
            Signal::Click(ClickSpot::Panel),
            Signal::Cursor(true),
            Signal::Foreground(false),
            Signal::Foreground(true),
        ] {
            assert_eq!(p.signal(s, t + secs(2)), Change::Keep, "{s:?}");
            assert!(!p.shows() && p.watches_clicks(), "{s:?}");
        }
        // An F2 that copied an item from it proves it open.
        assert_eq!(p.signal(Signal::PressOnPanel, t + secs(3)), Change::Show);
        assert!(p.is_open());
    }

    #[test]
    fn rule_no_icon_shows_on_a_panel_nobody_opened() {
        // The start (the app or the hook started, a login, a zone, the game back in front,
        // the overlay closed, a settings save): without the inventory key on a closed panel or
        // a press that copied an item from it, no sequence of signals ever shows the icons.
        let t = Instant::now();
        let starts: Vec<(&str, Panel)> = vec![
            ("fresh", Panel::default()),
            ("reset", {
                let mut p = Panel::default();
                p.signal(Signal::InventoryKey, t);
                p.reset();
                p
            }),
            ("forgotten", {
                let mut p = Panel::default();
                p.forget();
                p
            }),
            ("dismissed", {
                let mut p = Panel::default();
                p.signal(Signal::InventoryKey, t);
                p.signal(Signal::Click(ClickSpot::Outside), t);
                p
            }),
        ];
        for (name, start) in starts {
            for first in quiet_signals() {
                for second in quiet_signals() {
                    let mut p = start;
                    for (i, s) in [first, second, first].into_iter().enumerate() {
                        let change = p.signal(s, t + secs(i as u64 + 1));
                        assert_ne!(change, Change::Show, "{name}: {first:?} then {second:?}");
                        assert!(!p.shows(), "{name}: {first:?} then {second:?}");
                    }
                }
            }
        }
    }
}
