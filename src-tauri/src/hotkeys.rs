//! Global hotkeys that could not be registered (usually because another app owns them).
//!
//! The tests here are not run in CI: the `exiled` test binary fails to load on Windows
//! (comctl32 v6 manifest is only embedded in the bin) and the crate does not build on
//! Linux without webkit2gtk. Run them with `cargo test -p exiled` on Linux with webkit2gtk.
//!
//! A failed hotkey never stops the app: it is logged, shown in the tray and reported to
//! the UI so the overlay can warn the player.

use serde::Serialize;

/// A hotkey exiled wanted but could not register.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HotkeyIssue {
    /// Keys as the player types them, e.g. `"Alt+D"`.
    pub keys: &'static str,
    /// What the hotkey does, e.g. `"price check"`.
    pub action: &'static str,
}

impl HotkeyIssue {
    /// Text of the disabled tray menu item.
    pub fn menu_label(&self) -> String {
        format!("{} unavailable (used by another app)", self.keys)
    }
}

/// Tray tooltip: the app name, plus the unavailable keys when there are any.
pub fn tooltip(issues: &[HotkeyIssue]) -> String {
    if issues.is_empty() {
        return "exiled".into();
    }
    let keys: Vec<&str> = issues.iter().map(|i| i.keys).collect();
    format!("exiled - {} unavailable", keys.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRICE: HotkeyIssue = HotkeyIssue {
        keys: "Alt+D",
        action: "price check",
    };
    const CLICK: HotkeyIssue = HotkeyIssue {
        keys: "Alt+Shift+T",
        action: "click-through",
    };

    #[test]
    fn tooltip_is_the_app_name_without_issues() {
        assert_eq!(tooltip(&[]), "exiled");
    }

    #[test]
    fn tooltip_lists_unavailable_keys() {
        assert_eq!(tooltip(&[PRICE]), "exiled - Alt+D unavailable");
        assert_eq!(
            tooltip(&[PRICE, CLICK]),
            "exiled - Alt+D, Alt+Shift+T unavailable"
        );
    }

    #[test]
    fn menu_label_names_the_keys() {
        assert_eq!(
            PRICE.menu_label(),
            "Alt+D unavailable (used by another app)"
        );
    }
}
