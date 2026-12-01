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

/// Escape, which closes the game's panels: the icons hide with it.
pub const VK_ESCAPE: u16 = 0x1B;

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
    fn other_keys_are_refused() {
        for bad in ["", "Ctrl+I", "Esc", "F13", "F0", "Shift", "ii", "é"] {
            assert_eq!(canonical(bad), None, "{bad}");
        }
    }
}
