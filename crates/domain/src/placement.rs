//! Where the mini HUD's badge of an F2 press goes (change `gear-equipped-only`): at the
//! cursor read once at the press, a little below and to the right so it never covers the
//! cursor's tip, flipped near an edge and kept inside the game window on the cursor's
//! monitor.
//!
//! Every position is in physical pixels (`GetCursorPos`, the monitor's and the game's
//! client rectangles: exiled is per-monitor DPI aware, so they share one space); only the
//! gap and the badge's size are logical and scale with the monitor's factor.

use crate::inventory::ScreenRect;

/// Gap between the cursor's tip and the badge, in logical pixels.
pub const CURSOR_GAP: f64 = 16.0;

/// A logical size in physical pixels at `scale` (1.5 at 150%).
pub fn physical(logical: (f64, f64), scale: f64) -> (u32, u32) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    (
        (logical.0 * scale).round().max(0.0) as u32,
        (logical.1 * scale).round().max(0.0) as u32,
    )
}

/// Where the badge must stay: the game's client area where it overlaps the cursor's
/// monitor, else the whole monitor (no game rectangle, or none on this monitor).
pub fn bounds(monitor: ScreenRect, client: Option<ScreenRect>) -> ScreenRect {
    let Some(c) = client else {
        return monitor;
    };
    let left = i64::from(monitor.x).max(i64::from(c.x));
    let top = i64::from(monitor.y).max(i64::from(c.y));
    let right =
        (i64::from(monitor.x) + i64::from(monitor.width)).min(i64::from(c.x) + i64::from(c.width));
    let bottom = (i64::from(monitor.y) + i64::from(monitor.height))
        .min(i64::from(c.y) + i64::from(c.height));
    if right <= left || bottom <= top {
        return monitor;
    }
    ScreenRect {
        x: left as i32,
        y: top as i32,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    }
}

/// The badge's top-left corner for the cursor at `cursor` (physical): [`CURSOR_GAP`] below
/// and to the right of it, on the other side when it would cross the right or bottom edge
/// of `area`, and always inside `area` (pinned to its top-left when it does not fit).
pub fn near_cursor(
    cursor: (i32, i32),
    area: ScreenRect,
    scale: f64,
    size: (u32, u32),
) -> (i32, i32) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let gap = (CURSOR_GAP * scale).round() as i64;
    let (x, y) = (i64::from(cursor.0), i64::from(cursor.1));
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let (left, top) = (i64::from(area.x), i64::from(area.y));
    let right = left + i64::from(area.width);
    let bottom = top + i64::from(area.height);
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
    fn just_below_right_of_the_cursor() {
        assert_eq!(near_cursor((800, 400), FHD, 1.0, (90, 24)), (816, 416));
    }

    #[test]
    fn the_gap_and_size_scale_with_the_monitor_but_not_the_cursor() {
        // 150%: the cursor is already physical; only the gap and size grow.
        let size = physical((90.0, 24.0), 1.5);
        assert_eq!(size, (135, 36));
        assert_eq!(near_cursor((1200, 600), FHD, 1.5, size), (1224, 624));
        // 200% on a 4K monitor.
        let uhd = ScreenRect {
            width: 3840,
            height: 2160,
            ..FHD
        };
        assert_eq!(
            near_cursor((3000, 1500), uhd, 2.0, physical((90.0, 24.0), 2.0)),
            (3032, 1532)
        );
        // A bad factor reads as 100%.
        assert_eq!(physical((90.0, 24.0), f64::NAN), (90, 24));
    }

    #[test]
    fn flips_at_the_right_and_bottom_edges() {
        assert_eq!(
            near_cursor((1900, 1070), FHD, 1.0, (90, 24)),
            (1900 - 16 - 90, 1070 - 16 - 24)
        );
    }

    #[test]
    fn stays_inside_the_game_window() {
        // A windowed game at (100, 100), 1280×720, on a 1920×1080 monitor: near its
        // right edge the badge flips inside the game, not just inside the monitor.
        let game = ScreenRect {
            x: 100,
            y: 100,
            width: 1280,
            height: 720,
        };
        let area = bounds(FHD, Some(game));
        assert_eq!(area, game);
        let (x, y) = near_cursor((1370, 300), area, 1.0, (90, 24));
        assert_eq!((x, y), (1370 - 16 - 90, 316));
        assert!(x + 90 <= 1380);
    }

    #[test]
    fn a_monitor_left_of_the_main_one() {
        let left = ScreenRect {
            x: -2560,
            y: 0,
            width: 2560,
            height: 1440,
        };
        let (x, y) = near_cursor((-10, 5), bounds(left, None), 1.0, (90, 24));
        assert!(x >= -2560 && x + 90 <= 0, "{x}");
        assert_eq!(y, 21);
    }

    #[test]
    fn a_game_on_another_monitor_leaves_the_cursor_monitor() {
        let other = ScreenRect {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        assert_eq!(bounds(FHD, Some(other)), FHD);
    }

    #[test]
    fn too_small_an_area_pins_to_its_corner() {
        let tiny = ScreenRect {
            x: 0,
            y: 0,
            width: 60,
            height: 20,
        };
        assert_eq!(near_cursor((30, 10), tiny, 1.0, (90, 24)), (0, 0));
    }

    #[test]
    fn at_100_percent_the_badge_is_always_16_px_from_the_cursor_at_any_resolution() {
        // (game client area, its monitor): 1080p, 1440p, 4K, ultrawide, a windowed game not
        // at 0,0, and a game on a secondary monitor right of the main one.
        let cases = [
            (FHD, FHD),
            (
                ScreenRect {
                    x: 0,
                    y: 0,
                    width: 2560,
                    height: 1440,
                },
                ScreenRect {
                    x: 0,
                    y: 0,
                    width: 2560,
                    height: 1440,
                },
            ),
            (
                ScreenRect {
                    x: 0,
                    y: 0,
                    width: 3840,
                    height: 2160,
                },
                ScreenRect {
                    x: 0,
                    y: 0,
                    width: 3840,
                    height: 2160,
                },
            ),
            (
                ScreenRect {
                    x: 0,
                    y: 0,
                    width: 3440,
                    height: 1440,
                },
                ScreenRect {
                    x: 0,
                    y: 0,
                    width: 3440,
                    height: 1440,
                },
            ),
            (
                ScreenRect {
                    x: 320,
                    y: 180,
                    width: 1280,
                    height: 720,
                },
                FHD,
            ),
            (
                ScreenRect {
                    x: 1920,
                    y: -200,
                    width: 2560,
                    height: 1440,
                },
                ScreenRect {
                    x: 1920,
                    y: -200,
                    width: 2560,
                    height: 1440,
                },
            ),
        ];
        for (client, monitor) in cases {
            let area = bounds(monitor, Some(client));
            // A cursor in the middle of the game, wherever the game is.
            let cursor = (
                client.x + client.width as i32 / 2,
                client.y + client.height as i32 / 2,
            );
            let size = physical((90.0, 24.0), 1.0);
            assert_eq!(
                near_cursor(cursor, area, 1.0, size),
                (cursor.0 + 16, cursor.1 + 16),
                "{client:?}"
            );
            // At the game's bottom-right corner: flipped, still inside the game.
            let corner = (
                client.x + client.width as i32 - 2,
                client.y + client.height as i32 - 2,
            );
            let (x, y) = near_cursor(corner, area, 1.0, size);
            assert!(x >= client.x && x + 90 <= client.x + client.width as i32);
            assert!(y >= client.y && y + 24 <= client.y + client.height as i32);
        }
    }

    #[test]
    fn a_game_across_two_monitors_keeps_the_part_on_the_cursor_monitor() {
        let game = ScreenRect {
            x: 1600,
            y: 100,
            width: 1280,
            height: 720,
        };
        assert_eq!(
            bounds(FHD, Some(game)),
            ScreenRect {
                x: 1600,
                y: 100,
                width: 320,
                height: 720,
            }
        );
    }
}
