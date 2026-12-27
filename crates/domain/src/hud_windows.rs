//! Which mini HUD windows give way to the open overlay (changes `independent-overlay-windows`
//! and `independent-overlay-windows`). The windows open and close on their own, but three of
//! them would sit on top of the overlay (every window is always on top and not focusable, so
//! the one shown last wins) and take its clicks: the F2 badge (the overlay shows the same
//! item), the guide window (the overlay has the Guide tab) and the "Which character?"
//! question (the overlay has its own picker). Those hide while the overlay is open and come
//! back when it closes (the badge does not: its press is over). The toasts and the inventory
//! icons stay: they sit over the game's panel, not where the overlay opens.

/// A mini HUD window (`src-tauri/src/hud.rs` `Surface`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudWindow {
    Badge,
    Toast,
    Icons,
    Guide,
    Pick,
}

impl HudWindow {
    pub const ALL: [HudWindow; 5] = [
        HudWindow::Badge,
        HudWindow::Toast,
        HudWindow::Icons,
        HudWindow::Guide,
        HudWindow::Pick,
    ];

    /// Hidden when the overlay opens, and not shown while it is open.
    pub const fn gives_way_to_overlay(self) -> bool {
        matches!(self, HudWindow::Badge | HudWindow::Guide | HudWindow::Pick)
    }

    /// Whether the window may show now, with the overlay open or not.
    pub const fn may_show(self, overlay_open: bool) -> bool {
        !(overlay_open && self.gives_way_to_overlay())
    }
}

/// Whether the guide's next prompt may show: never over the open overlay, and never before
/// the "Which character?" question is answered (the marks would be the wrong character's).
pub const fn guide_may_show(overlay_open: bool, question_pending: bool) -> bool {
    HudWindow::Guide.may_show(overlay_open) && !question_pending
}

/// Whether a window must be drawn again for `next` (its view and its place): not when it
/// shows exactly that already (QA B17: the inventory icons were drawn twice in the same
/// millisecond, the badge's fade and the press's price both redrawing, each draw a move of a
/// topmost window counted against the per-second budget).
pub fn redraw_needed<V: PartialEq, A: PartialEq>(shown: Option<(&V, &A)>, next: (&V, &A)) -> bool {
    shown != Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_icons_at_the_same_place_are_drawn_once() {
        let icons = vec!["helmet 12c", "ring 3c"];
        let area = (100, 200, 640, 480);
        assert!(redraw_needed(None, (&icons, &area)), "nothing on screen");
        assert!(!redraw_needed(Some((&icons, &area)), (&icons, &area)));
        let priced = vec!["helmet 12c", "ring 4c"];
        assert!(
            redraw_needed(Some((&icons, &area)), (&priced, &area)),
            "a price"
        );
        let moved = (100, 200, 800, 600);
        assert!(
            redraw_needed(Some((&icons, &area)), (&icons, &moved)),
            "a resize"
        );
    }

    #[test]
    fn the_open_overlay_hides_the_badge_the_guide_and_the_question_only() {
        let hidden: Vec<_> = HudWindow::ALL
            .into_iter()
            .filter(|w| !w.may_show(true))
            .collect();
        assert_eq!(
            hidden,
            vec![HudWindow::Badge, HudWindow::Guide, HudWindow::Pick]
        );
        // With the overlay closed, every window shows.
        assert!(HudWindow::ALL.into_iter().all(|w| w.may_show(false)));
    }

    #[test]
    fn the_guide_waits_for_the_overlay_and_the_question() {
        assert!(guide_may_show(false, false));
        assert!(!guide_may_show(true, false), "never over the open overlay");
        assert!(!guide_may_show(false, true), "after the question's answer");
        assert!(!guide_may_show(true, true));
    }
}
