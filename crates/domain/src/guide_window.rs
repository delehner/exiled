//! The active guide's window in the mini HUD (change `guide-window`): its layout (the
//! horizontal pill, or a narrow and tall panel), where the player left it and how tall the
//! panel is, all relative to the game's client area, so a saved place survives another
//! resolution, a windowed game moved elsewhere or a monitor with another scale.
//!
//! Positions are in physical pixels (the game's client rectangle and the window's own
//! rectangle share one space: exiled is per-monitor DPI aware); the panel's height and the
//! pointer's moves are logical (CSS pixels) and scale with the monitor's factor.

use serde::{Deserialize, Serialize};

use crate::inventory::ScreenRect;

/// The guide window's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuideLayout {
    /// The pill: one wide line (and the place's top highlights under the title).
    #[default]
    Horizontal,
    /// A narrow, tall panel with every highlight of the place.
    Vertical,
}

/// Where the window sits in the game's client area: the middle of its top edge, as a share
/// of the area's width (`x`) and height (`y`), each 0..=1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuideAnchor {
    pub x: f64,
    pub y: f64,
}

impl GuideAnchor {
    /// Finite and within 0..=1 (a hand-edited file); `None` when not usable at all.
    fn sanitized(self) -> Option<Self> {
        (self.x.is_finite() && self.y.is_finite()).then(|| Self {
            x: self.x.clamp(0.0, 1.0),
            y: self.y.clamp(0.0, 1.0),
        })
    }
}

// Settings compare with `Eq`: the values are finite once sanitized (a NaN never stays).
impl Eq for GuideAnchor {}

/// The pill's default place: top center, 20% down the game (under the zone name banner and
/// the boss life bar, above the character).
pub const DEFAULT_HORIZONTAL: GuideAnchor = GuideAnchor { x: 0.5, y: 0.20 };
/// The panel's default place: on the left, under the buffs, away from the minimap and the
/// quest tracker on the right.
pub const DEFAULT_VERTICAL: GuideAnchor = GuideAnchor { x: 0.13, y: 0.22 };

/// The panel's height bounds, in logical pixels (the game's client area also bounds it).
pub const MIN_VERTICAL_HEIGHT: f64 = 120.0;
pub const MAX_VERTICAL_HEIGHT: f64 = 2000.0;

/// The guide window's settings (`settings.json` `guide_window`). Only the window's own
/// controls change them (the layout toggle, a move, a resize, **Reset position**), never a
/// settings save. Missing fields take their defaults.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuideWindow {
    pub layout: GuideLayout,
    /// Where the player left the pill (`None`: the default place).
    pub horizontal: Option<GuideAnchor>,
    /// Where the player left the panel (`None`: the default place).
    pub vertical: Option<GuideAnchor>,
    /// The panel's height the player chose, in logical pixels (`None`: as tall as its
    /// content).
    pub vertical_height: Option<f64>,
}

impl Eq for GuideWindow {}

impl GuideWindow {
    /// The place of the current layout.
    pub fn anchor(&self) -> GuideAnchor {
        match self.layout {
            GuideLayout::Horizontal => self.horizontal.unwrap_or(DEFAULT_HORIZONTAL),
            GuideLayout::Vertical => self.vertical.unwrap_or(DEFAULT_VERTICAL),
        }
    }

    /// Keeps `anchor` as the place of the current layout.
    pub fn set_anchor(&mut self, anchor: GuideAnchor) {
        let anchor = anchor.sanitized();
        match self.layout {
            GuideLayout::Horizontal => self.horizontal = anchor,
            GuideLayout::Vertical => self.vertical = anchor,
        }
    }

    /// Back to the default places and height (the layout stays).
    pub fn reset(&mut self) {
        *self = Self {
            layout: self.layout,
            ..Self::default()
        };
    }

    /// Usable values for a file written by hand: anchors within the area, a finite height
    /// within bounds (else none).
    pub fn sanitized(self) -> Self {
        Self {
            layout: self.layout,
            horizontal: self.horizontal.and_then(GuideAnchor::sanitized),
            vertical: self.vertical.and_then(GuideAnchor::sanitized),
            vertical_height: self
                .vertical_height
                .filter(|h| h.is_finite())
                .map(|h| h.clamp(MIN_VERTICAL_HEIGHT, MAX_VERTICAL_HEIGHT)),
        }
    }

    /// The panel's height in logical pixels for content `natural` tall: the player's
    /// choice, else the content's height, never under [`MIN_VERTICAL_HEIGHT`].
    pub fn panel_height(&self, natural: f64) -> f64 {
        let natural = if natural.is_finite() { natural } else { 0.0 };
        self.vertical_height
            .unwrap_or(natural)
            .clamp(MIN_VERTICAL_HEIGHT, MAX_VERTICAL_HEIGHT)
    }
}

/// `pos` (a window's top-left corner) moved so a `size` window is inside `area`; pinned to
/// the area's top-left corner when it does not fit.
pub fn clamp(pos: (i32, i32), size: (u32, u32), area: ScreenRect) -> (i32, i32) {
    let (left, top) = (i64::from(area.x), i64::from(area.y));
    let right = left + i64::from(area.width);
    let bottom = top + i64::from(area.height);
    let x = i64::from(pos.0).min(right - i64::from(size.0)).max(left);
    let y = i64::from(pos.1).min(bottom - i64::from(size.1)).max(top);
    (x as i32, y as i32)
}

/// The top-left corner of a `size` window at `anchor` in `area`, inside it.
pub fn place(anchor: GuideAnchor, area: ScreenRect, size: (u32, u32)) -> (i32, i32) {
    let anchor = anchor.sanitized().unwrap_or(DEFAULT_HORIZONTAL);
    let center = f64::from(area.x) + anchor.x * f64::from(area.width);
    let x = (center - f64::from(size.0) / 2.0).round() as i64;
    let y = (f64::from(area.y) + anchor.y * f64::from(area.height)).round() as i64;
    clamp(
        (
            x.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
            y.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
        ),
        size,
        area,
    )
}

/// The anchor of a `size` window at `pos` in `area` (what is saved after a move): the
/// inverse of [`place`] for a window inside the area.
pub fn anchor_of(pos: (i32, i32), size: (u32, u32), area: ScreenRect) -> GuideAnchor {
    let (w, h) = (f64::from(area.width.max(1)), f64::from(area.height.max(1)));
    let center = f64::from(pos.0) + f64::from(size.0) / 2.0;
    GuideAnchor {
        x: ((center - f64::from(area.x)) / w).clamp(0.0, 1.0),
        y: ((f64::from(pos.1) - f64::from(area.y)) / h).clamp(0.0, 1.0),
    }
}

/// Where a window dragged from `start` goes when the pointer moved from `from` to `to`
/// (logical pixels, the page's `screenX`/`screenY`): the move in physical pixels at
/// `scale`, kept inside `area`.
pub fn dragged(
    start: (i32, i32),
    from: (f64, f64),
    to: (f64, f64),
    scale: f64,
    size: (u32, u32),
    area: ScreenRect,
) -> (i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let delta = |a: f64, b: f64| {
        let d = (b - a) * scale;
        if d.is_finite() {
            d.round().clamp(-1e6, 1e6) as i64
        } else {
            0
        }
    };
    let x = i64::from(start.0) + delta(from.0, to.0);
    let y = i64::from(start.1) + delta(from.1, to.1);
    clamp(
        (
            x.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
            y.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
        ),
        size,
        area,
    )
}

/// The panel's new height (logical pixels) when its bottom edge is dragged by `dy` logical
/// pixels from `start`, for a window whose top is `top` in `area` (physical): within
/// [`MIN_VERTICAL_HEIGHT`] and the room left under the top.
pub fn resized(start: f64, dy: f64, top: i32, scale: f64, area: ScreenRect) -> f64 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let room = (i64::from(area.y) + i64::from(area.height) - i64::from(top)).max(0) as f64 / scale;
    let max = room.clamp(MIN_VERTICAL_HEIGHT, MAX_VERTICAL_HEIGHT);
    let h = start + if dy.is_finite() { dy } else { 0.0 };
    if h.is_finite() {
        h.round().clamp(MIN_VERTICAL_HEIGHT, max)
    } else {
        start.clamp(MIN_VERTICAL_HEIGHT, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: ScreenRect = ScreenRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    #[test]
    fn the_default_pill_sits_top_center_20_percent_down() {
        let w = GuideWindow::default();
        assert_eq!(w.layout, GuideLayout::Horizontal);
        // As before this change: centered, 20% down.
        assert_eq!(place(w.anchor(), FHD, (360, 30)), (780, 216));
        // The panel defaults to the left side.
        let v = GuideWindow {
            layout: GuideLayout::Vertical,
            ..GuideWindow::default()
        };
        let (x, y) = place(v.anchor(), FHD, (300, 500));
        assert!((0..960).contains(&x) && y == 238, "{x},{y}");
    }

    #[test]
    fn a_saved_place_is_relative_to_the_game_at_any_resolution_and_offset() {
        // The player left the pill near the top right of a 1080p game.
        let size = (400, 40);
        let anchor = anchor_of((1400, 100), size, FHD);
        assert_eq!(place(anchor, FHD, size), (1400, 100));
        // The same place on a 1440p game, and on a windowed 1280×720 game at (300, 200) on
        // a monitor left of the main one: the same share of the game, inside it.
        let qhd = ScreenRect {
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
        };
        let (x, y) = place(anchor, qhd, size);
        assert_eq!(x + 200, ((1600.0 / 1920.0) * 2560.0_f64).round() as i32);
        assert_eq!(y, ((100.0 / 1080.0) * 1440.0_f64).round() as i32);
        let windowed = ScreenRect {
            x: -2260,
            y: 200,
            width: 1280,
            height: 720,
        };
        let (x, y) = place(anchor, windowed, size);
        assert!(x >= -2260 && x + 400 <= -2260 + 1280, "{x}");
        assert!(y >= 200 && y + 40 <= 920, "{y}");
        // Round trip: the anchor read back from where it landed is the same.
        let back = anchor_of((x, y), size, windowed);
        assert!((back.x - anchor.x).abs() < 0.002 && (back.y - anchor.y).abs() < 0.002);
    }

    #[test]
    fn the_window_is_always_inside_the_game() {
        // Saved at the far right edge, then the window grew: still inside.
        let edge = GuideAnchor { x: 1.0, y: 1.0 };
        assert_eq!(place(edge, FHD, (300, 500)), (1620, 580));
        // Bigger than the game: pinned to its top-left corner.
        let tiny = ScreenRect {
            x: 50,
            y: 60,
            width: 200,
            height: 100,
        };
        assert_eq!(place(DEFAULT_HORIZONTAL, tiny, (400, 40)), (50, 80));
        assert_eq!(place(edge, tiny, (400, 400)), (50, 60));
        // A hand-edited anchor out of range or not a number.
        let bad = GuideAnchor {
            x: f64::NAN,
            y: 7.0,
        };
        assert_eq!(place(bad, FHD, (360, 30)), (780, 216));
        assert_eq!(clamp((-500, 5000), (100, 40), FHD), (0, 1040));
    }

    #[test]
    fn a_drag_moves_by_the_pointer_and_stays_inside() {
        // 100%: 30 px right and 12 px down.
        assert_eq!(
            dragged(
                (780, 216),
                (900.0, 230.0),
                (930.0, 242.0),
                1.0,
                (360, 30),
                FHD
            ),
            (810, 228)
        );
        // 150%: the pointer's logical move is 1.5× in physical pixels.
        assert_eq!(
            dragged((780, 216), (0.0, 0.0), (20.0, -10.0), 1.5, (360, 30), FHD),
            (810, 201)
        );
        // Dragged off the game: held at its edge.
        assert_eq!(
            dragged(
                (780, 216),
                (0.0, 0.0),
                (5000.0, -900.0),
                1.0,
                (360, 30),
                FHD
            ),
            (1560, 0)
        );
        // Junk from the page does not move it.
        assert_eq!(
            dragged(
                (780, 216),
                (0.0, 0.0),
                (f64::NAN, f64::INFINITY),
                1.0,
                (360, 30),
                FHD
            ),
            (780, 216)
        );
    }

    #[test]
    fn the_panel_height_is_bounded_by_its_minimum_and_the_game() {
        let w = GuideWindow::default();
        assert_eq!(w.panel_height(80.0), MIN_VERTICAL_HEIGHT);
        assert_eq!(w.panel_height(420.0), 420.0);
        let chosen = GuideWindow {
            vertical_height: Some(600.0),
            ..w
        };
        assert_eq!(chosen.panel_height(420.0), 600.0);
        // Resizing: by the pointer, at least the minimum, at most down to the game's bottom.
        assert_eq!(resized(400.0, 50.0, 200, 1.0, FHD), 450.0);
        assert_eq!(resized(400.0, -900.0, 200, 1.0, FHD), MIN_VERTICAL_HEIGHT);
        assert_eq!(resized(400.0, 5000.0, 200, 1.0, FHD), 880.0);
        // 150%: the room is in logical pixels.
        assert_eq!(resized(400.0, 5000.0, 180, 1.5, FHD), 600.0);
        assert_eq!(resized(400.0, f64::NAN, 200, 1.0, FHD), 400.0);
    }

    #[test]
    fn settings_shape_defaults_and_sanitizing() {
        // A file from before this change: the defaults.
        let w: GuideWindow = serde_json::from_str("{}").unwrap();
        assert_eq!(w, GuideWindow::default());
        let mut w = GuideWindow {
            layout: GuideLayout::Vertical,
            ..GuideWindow::default()
        };
        w.set_anchor(GuideAnchor { x: 0.9, y: 0.4 });
        w.vertical_height = Some(500.0);
        let json = serde_json::to_value(w).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "layout": "vertical",
                "horizontal": null,
                "vertical": {"x": 0.9, "y": 0.4},
                "vertical_height": 500.0
            })
        );
        let back: GuideWindow = serde_json::from_value(json).unwrap();
        assert_eq!(back, w);
        // Each layout keeps its own place.
        assert_eq!(back.anchor(), GuideAnchor { x: 0.9, y: 0.4 });
        let pill = GuideWindow {
            layout: GuideLayout::Horizontal,
            ..back
        };
        assert_eq!(pill.anchor(), DEFAULT_HORIZONTAL);
        // Hand edits: out of range, not a number, a silly height.
        let edited: GuideWindow = serde_json::from_str(
            r#"{"layout":"vertical","horizontal":{"x":-3,"y":2},"vertical_height":99999}"#,
        )
        .unwrap();
        let fixed = edited.sanitized();
        assert_eq!(fixed.horizontal, Some(GuideAnchor { x: 0.0, y: 1.0 }));
        assert_eq!(fixed.vertical_height, Some(MAX_VERTICAL_HEIGHT));
        // Reset: default places and height, the layout stays.
        let mut r = back;
        r.reset();
        assert_eq!(
            r,
            GuideWindow {
                layout: GuideLayout::Vertical,
                ..GuideWindow::default()
            }
        );
    }
}
