//! The inventory key the mini HUD observes (change `mini-hud`): a single key the game uses
//! to open the inventory (default `I`), never registered as a hotkey (that would take it
//! from the game) and never sent: a passive low-level keyboard hook only looks at whether
//! it went down.

/// The default inventory key of Path of Exile 2.
pub const DEFAULT_INVENTORY_KEY: &str = "I";

/// The key's canonical name (`I`, `7`, `F5`, `Tab`) when it is one the inventory can be on:
/// a letter, a digit, F1–F12 or Tab. Anything else (modifiers, Escape, combinations) is
/// `None`.
pub fn canonical(name: &str) -> Option<String> {
    let name = name.trim();
    let upper = name.to_ascii_uppercase();
    if upper.len() == 1 && upper.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Some(upper);
    }
    if upper == "TAB" {
        return Some("Tab".into());
    }
    let n: u8 = upper.strip_prefix('F')?.parse().ok()?;
    (1..=12).contains(&n).then(|| format!("F{n}"))
}

/// The Windows virtual-key code of a [`canonical`] key name.
pub fn virtual_key(name: &str) -> Option<u16> {
    let name = canonical(name)?;
    let first = name.as_bytes()[0];
    match name.as_str() {
        "Tab" => Some(0x09),
        n if n.len() == 1 => Some(u16::from(first)),
        n => Some(0x70 + n[1..].parse::<u16>().ok()? - 1),
    }
}

/// The name of a virtual-key code the hook forwards (the inventory key or Escape), for the
/// debug log: the inverse of [`virtual_key`], `Esc` for Escape.
pub fn key_name(vk: u16) -> Option<String> {
    match vk {
        VK_ESCAPE => Some("Esc".into()),
        0x09 => Some("Tab".into()),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(u32::from(vk)).map(String::from),
        0x70..=0x7B => Some(format!("F{}", vk - 0x70 + 1)),
        _ => None,
    }
}

/// The key the inventory hook must observe now, or `None` for no hook: only while the
/// game runs and the **Inventory icons** setting is on, and only for a usable key. The shell
/// recomputes it under one lock on every change (game start and end, settings save), so the
/// last change always wins.
pub fn watched_key(icons_on: bool, in_game: bool, key: &str) -> Option<u16> {
    if icons_on && in_game {
        virtual_key(key)
    } else {
        None
    }
}

/// Escape, which closes the game's panels: the icons hide with it.
pub const VK_ESCAPE: u16 = 0x1B;
/// Enter, which opens and sends the game's chat: while a chat line is typed, the inventory
/// key is a letter (change `inventory-icons-follow-panel`, ADR 0014). Never named in the log.
pub const VK_RETURN: u16 = 0x0D;
/// Space, the game's "close all panels" (change `inventory-close-x`, ADR 0015): forwarded by
/// the hook only while the inventory panel is believed open. Never named in the log.
pub const VK_SPACE: u16 = 0x20;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes() {
        assert_eq!(canonical(" i "), Some("I".into()));
        assert_eq!(virtual_key("I"), Some(0x49));
        assert_eq!(virtual_key("7"), Some(0x37));
        assert_eq!(virtual_key("f5"), Some(0x74));
        assert_eq!(virtual_key("F12"), Some(0x7B));
        assert_eq!(virtual_key("tab"), Some(0x09));
        assert_eq!(virtual_key(DEFAULT_INVENTORY_KEY), Some(0x49));
    }

    #[test]
    fn names_back_from_codes() {
        for name in ["B", "I", "7", "F1", "F12", "Tab"] {
            assert_eq!(key_name(virtual_key(name).unwrap()).as_deref(), Some(name));
        }
        assert_eq!(key_name(VK_ESCAPE).as_deref(), Some("Esc"));
        assert_eq!(key_name(0x10), None);
    }

    #[test]
    fn letters_are_watched() {
        // A player who moved the inventory to B (the reported case).
        assert_eq!(canonical("b"), Some("B".into()));
        assert_eq!(watched_key(true, true, "B"), Some(0x42));
        assert_eq!(watched_key(true, true, "b"), Some(0x42));
    }

    #[test]
    fn hook_only_with_the_game_and_the_setting() {
        assert_eq!(watched_key(true, true, "I"), Some(0x49));
        assert_eq!(watched_key(false, true, "I"), None);
        assert_eq!(watched_key(true, false, "I"), None);
        assert_eq!(watched_key(false, false, "I"), None);
        assert_eq!(watched_key(true, true, "Ctrl+I"), None);
    }

    #[test]
    fn other_keys_are_refused() {
        for bad in ["", "Ctrl+I", "Esc", "F13", "F0", "Shift", "ii", "é"] {
            assert_eq!(canonical(bad), None, "{bad}");
        }
    }
}
