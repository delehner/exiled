//! One key combination: parsing, the canonical text form and the checks against Windows,
//! clipboard and Path of Exile 2 default keys.

use std::fmt;
use std::str::FromStr;

/// The key of a shortcut (never a modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// `A`..=`Z`, stored as the ASCII uppercase letter.
    Letter(u8),
    /// `0`..=`9` on the main row.
    Digit(u8),
    /// `F1`..=`F12`.
    F(u8),
    /// `Numpad0`..=`Numpad9`.
    Numpad(u8),
    /// Space, navigation keys and punctuation, by canonical name (see [`NAMED`]).
    Named(&'static str),
}

/// Canonical name and accepted spellings (uppercase) of the named keys. Canonical names are
/// also what `tauri-plugin-global-shortcut` parses; the W3C `KeyboardEvent.code` names are
/// accepted so the UI can send what the browser reports.
const NAMED: &[(&str, &[&str])] = &[
    ("Space", &["SPACE"]),
    ("Insert", &["INSERT"]),
    ("Delete", &["DELETE", "DEL"]),
    ("Home", &["HOME"]),
    ("End", &["END"]),
    ("PageUp", &["PAGEUP", "PGUP"]),
    ("PageDown", &["PAGEDOWN", "PGDN"]),
    ("`", &["`", "BACKQUOTE"]),
    ("-", &["-", "MINUS"]),
    ("=", &["=", "EQUAL"]),
    ("[", &["[", "BRACKETLEFT"]),
    ("]", &["]", "BRACKETRIGHT"]),
    ("\\", &["\\", "BACKSLASH"]),
    (";", &[";", "SEMICOLON"]),
    ("'", &["'", "QUOTE"]),
    (",", &[",", "COMMA"]),
    (".", &[".", "PERIOD"]),
    ("/", &["/", "SLASH"]),
];

/// Keys that exist but are not offered as hotkeys (the game, the chat or Windows need them).
const UNSUPPORTED: &[&str] = &[
    "TAB",
    "ENTER",
    "NUMPADENTER",
    "ESCAPE",
    "ESC",
    "BACKSPACE",
    "CAPSLOCK",
    "NUMLOCK",
    "SCROLLLOCK",
    "PRINTSCREEN",
    "PAUSE",
    "ARROWUP",
    "ARROWDOWN",
    "ARROWLEFT",
    "ARROWRIGHT",
    "UP",
    "DOWN",
    "LEFT",
    "RIGHT",
    "CONTEXTMENU",
    "NUMPADADD",
    "NUMPADSUBTRACT",
    "NUMPADMULTIPLY",
    "NUMPADDIVIDE",
    "NUMPADDECIMAL",
];

impl Key {
    fn parse(token: &str) -> Result<Self, ParseError> {
        let upper = token.to_ascii_uppercase();
        let bytes = upper.as_bytes();
        // "D" or "KeyD".
        let letter = match bytes {
            [c] if c.is_ascii_uppercase() => Some(*c),
            [b'K', b'E', b'Y', c] if c.is_ascii_uppercase() => Some(*c),
            _ => None,
        };
        if let Some(c) = letter {
            return Ok(Key::Letter(c));
        }
        // "1" or "Digit1".
        let digit = match bytes {
            [c] if c.is_ascii_digit() => Some(*c),
            [b'D', b'I', b'G', b'I', b'T', c] if c.is_ascii_digit() => Some(*c),
            _ => None,
        };
        if let Some(c) = digit {
            return Ok(Key::Digit(c - b'0'));
        }
        if let Some(n) = upper.strip_prefix("NUMPAD").and_then(single_digit) {
            return Ok(Key::Numpad(n));
        }
        if let Some(n) = upper
            .strip_prefix('F')
            .filter(|rest| !rest.starts_with('0'))
            .and_then(|rest| rest.parse::<u8>().ok())
        {
            return if (1..=12).contains(&n) {
                Ok(Key::F(n))
            } else {
                Err(ParseError::Unsupported(token.to_owned()))
            };
        }
        if let Some((name, _)) = NAMED
            .iter()
            .find(|(_, spellings)| spellings.contains(&upper.as_str()))
        {
            return Ok(Key::Named(name));
        }
        if UNSUPPORTED.contains(&upper.as_str()) {
            return Err(ParseError::Unsupported(token.to_owned()));
        }
        Err(ParseError::Unknown(token.to_owned()))
    }

    fn is_function_key(self) -> bool {
        matches!(self, Key::F(_))
    }
}

fn single_digit(s: &str) -> Option<u8> {
    match s.as_bytes() {
        [c] if c.is_ascii_digit() => Some(c - b'0'),
        _ => None,
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Letter(c) => write!(f, "{}", *c as char),
            Key::Digit(n) => write!(f, "{n}"),
            Key::F(n) => write!(f, "F{n}"),
            Key::Numpad(n) => write!(f, "Numpad{n}"),
            Key::Named(name) => f.write_str(name),
        }
    }
}

/// Why a shortcut's text could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Nothing, or an empty part (`"Ctrl++"`).
    Empty,
    /// Only modifiers.
    NoKey,
    /// More than one non-modifier key.
    TwoKeys(String, String),
    /// The Windows key: its combinations belong to Windows.
    WindowsKey,
    /// A real key exiled does not offer (Tab, Enter, Esc, arrows...).
    Unsupported(String),
    Unknown(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => f.write_str("Press a key combination"),
            ParseError::NoKey => f.write_str("Add a key to the modifiers (for example Ctrl+D)"),
            ParseError::TwoKeys(a, b) => write!(f, "Use one key, not {a} and {b}"),
            ParseError::WindowsKey => f.write_str("The Windows key is kept for Windows shortcuts"),
            ParseError::Unsupported(k) => write!(f, "{k} cannot be used as a hotkey"),
            ParseError::Unknown(k) => write!(f, "Unknown key: {k}"),
        }
    }
}

impl std::error::Error for ParseError {}

/// A key combination such as `Ctrl+Shift+D`. Its [`Display`](fmt::Display) form is the
/// canonical one: modifiers in the order Ctrl, Alt, Shift, then the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: Key,
}

impl FromStr for Shortcut {
    type Err = ParseError;

    /// Case-insensitive; spaces around `+` are fine (`"ctrl + d"`). Accepts the W3C key
    /// codes the browser reports (`"Ctrl+KeyD"`, `"Alt+Digit1"`).
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ParseError::Empty);
        }
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        let mut key: Option<(Key, &str)> = None;
        for token in text.split('+').map(str::trim) {
            if token.is_empty() {
                return Err(ParseError::Empty);
            }
            match token.to_ascii_uppercase().as_str() {
                "CTRL" | "CONTROL" | "CONTROLLEFT" | "CONTROLRIGHT" => ctrl = true,
                "ALT" | "ALTLEFT" | "ALTRIGHT" | "OPTION" => alt = true,
                "SHIFT" | "SHIFTLEFT" | "SHIFTRIGHT" => shift = true,
                "WIN" | "WINDOWS" | "SUPER" | "META" | "METALEFT" | "METARIGHT" | "OSLEFT"
                | "OSRIGHT" | "CMD" | "COMMAND" => return Err(ParseError::WindowsKey),
                _ => {
                    let parsed = Key::parse(token)?;
                    if let Some((_, first)) = key {
                        return Err(ParseError::TwoKeys(first.to_owned(), token.to_owned()));
                    }
                    key = Some((parsed, token));
                }
            }
        }
        let (key, _) = key.ok_or(ParseError::NoKey)?;
        Ok(Shortcut {
            ctrl,
            alt,
            shift,
            key,
        })
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        if self.shift {
            f.write_str("Shift+")?;
        }
        write!(f, "{}", self.key)
    }
}

/// Path of Exile 2 default key bindings without a modifier, from the `[ACTION_KEYS]` section
/// of `poe2_production_Config.ini` (see `docs/install.md`, Hotkeys).
const GAME_KEYS: &[(Key, &str)] = &[
    (Key::Letter(b'B'), "the events panel"),
    (Key::Letter(b'C'), "the character panel"),
    (Key::Letter(b'D'), "detonate"),
    (Key::Letter(b'E'), "a skill"),
    (Key::Letter(b'F'), "picking up items"),
    (Key::Letter(b'G'), "the skills panel"),
    (Key::Letter(b'H'), "the challenges panel"),
    (Key::Letter(b'I'), "the inventory"),
    (Key::Letter(b'J'), "the social panel"),
    (Key::Letter(b'K'), "the cosmetics panel"),
    (Key::Letter(b'L'), "the ladder"),
    (Key::Letter(b'M'), "the shop"),
    (Key::Letter(b'N'), "the cosmetics stash"),
    (Key::Letter(b'O'), "the options"),
    (Key::Letter(b'P'), "the passive tree"),
    (Key::Letter(b'Q'), "a skill"),
    (Key::Letter(b'R'), "a skill"),
    (Key::Letter(b'T'), "a skill"),
    (Key::Letter(b'U'), "the world map"),
    (Key::Letter(b'V'), "the league mechanic"),
    (Key::Letter(b'W'), "a skill"),
    (Key::Letter(b'X'), "weapon swap"),
    (Key::Letter(b'Z'), "item labels"),
    (Key::Digit(1), "the life flask"),
    (Key::Digit(2), "the mana flask"),
    (Key::Digit(6), "a temporary skill"),
    (Key::Digit(7), "a temporary skill"),
    (Key::Named("`"), "minion commands"),
    (Key::Named("'"), "the league panel"),
    (Key::Named("/"), "the currency exchange"),
    (Key::Named("Space"), "dodge roll"),
    (Key::Named("PageUp"), "zoom"),
    (Key::Named("PageDown"), "zoom"),
    (Key::F(1), "the performance overlay"),
    (Key::F(8), "screenshots"),
];

fn game_use(key: Key) -> Option<&'static str> {
    GAME_KEYS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, use_)| *use_)
}

impl Shortcut {
    /// Why the shortcut cannot be used at all, if so: it would fire while typing, or it is a
    /// Windows, clipboard or game key that must keep working. `None` = usable.
    pub fn rejection(&self) -> Option<String> {
        let keys = self.to_string();
        if !self.ctrl && !self.alt && !self.key.is_function_key() {
            return Some(format!(
                "Add Ctrl or Alt: {keys} would fire while you type in chat"
            ));
        }
        let only = |ctrl, alt, shift| (self.ctrl, self.alt, self.shift) == (ctrl, alt, shift);
        let reason = match self.key {
            // exiled sends Ctrl+C itself; its own hotkey would catch it. Ctrl+Alt+C is the
            // game's advanced copy.
            Key::Letter(b'C') if self.ctrl => "copies items in the game",
            Key::Letter(b'V') if only(true, false, false) => "pastes (chat, stash search)",
            Key::Letter(b'X') if only(true, false, false) => "cuts text",
            Key::Letter(b'A') if only(true, false, false) => "selects all text",
            Key::Letter(b'Z') if only(true, false, false) => "undoes in text fields",
            Key::Letter(b'F') if only(true, false, false) => "searches the stash",
            Key::F(4) if self.alt => "closes the game window",
            Key::Named("Space") if only(false, true, false) => "opens the window menu",
            Key::Named("Delete") if self.ctrl && self.alt => "opens the Windows security screen",
            _ => return None,
        };
        Some(format!("{keys} {reason}; pick another"))
    }

    /// A clash worth knowing about that does not stop the shortcut from working: a Path of
    /// Exile 2 default binding, or AltGr. `None` = no known clash.
    pub fn warning(&self) -> Option<String> {
        let keys = self.to_string();
        let key = self.key;
        if self.ctrl {
            let second_bar = matches!(key, Key::Letter(b'Q' | b'W' | b'E' | b'R' | b'T'));
            if second_bar && !self.alt && !self.shift {
                return Some(format!(
                    "Path of Exile 2 uses {keys} for a skill on the second skill bar by default"
                ));
            }
            if key == Key::Letter(b'U') && !self.alt && !self.shift {
                return Some(format!(
                    "Path of Exile 2 opens the atlas passive tree with {keys} by default"
                ));
            }
            if second_bar || matches!(key, Key::Named("Space") | Key::Digit(1 | 2)) {
                let use_ = game_use(key).unwrap_or("a game action");
                return Some(format!(
                    "While you hold Ctrl for the second skill bar, {key} ({use_}) would reach \
                     exiled instead of the game"
                ));
            }
            if self.alt {
                return Some(
                    "Ctrl+Alt is AltGr on many keyboard layouts; it may stop you typing some \
                     characters"
                        .into(),
                );
            }
            return None;
        }
        let use_ = game_use(key)?;
        if !self.alt && !self.shift {
            return Some(format!("Path of Exile 2 uses {key} for {use_} by default"));
        }
        Some(format!(
            "Path of Exile 2 uses {key} for {use_}; while you hold Alt (highlight) or Shift \
             (attack in place), {key} would reach exiled instead of the game"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    #[test]
    fn parses_and_prints_canonical_form() {
        assert_eq!(sc("Ctrl+D").to_string(), "Ctrl+D");
        assert_eq!(sc("shift + ctrl + d").to_string(), "Ctrl+Shift+D");
        assert_eq!(sc("Alt+Control+KeyD").to_string(), "Ctrl+Alt+D");
        assert_eq!(sc("ControlLeft+Digit1").to_string(), "Ctrl+1");
        assert_eq!(sc("Ctrl+f5").to_string(), "Ctrl+F5");
        assert_eq!(sc("F12").to_string(), "F12");
        assert_eq!(sc("Ctrl+Backquote").to_string(), "Ctrl+`");
        assert_eq!(sc("Ctrl+Numpad7").to_string(), "Ctrl+Numpad7");
        assert_eq!(sc("Ctrl+pgup").to_string(), "Ctrl+PageUp");
        assert_eq!(sc("Ctrl+Space").to_string(), "Ctrl+Space");
        assert_eq!(sc("Alt+Shift+T"), sc("Shift+Alt+T"));
    }

    #[test]
    fn canonical_form_parses_back_to_the_same_shortcut() {
        for text in [
            "Ctrl+Alt+Shift+Z",
            "Ctrl+0",
            "Alt+F9",
            "Ctrl+Numpad0",
            "Ctrl+Delete",
            "Ctrl+-",
            "Ctrl+=",
            "Ctrl+[",
            "Ctrl+]",
            "Ctrl+\\",
            "Ctrl+;",
            "Ctrl+'",
            "Ctrl+,",
            "Ctrl+.",
            "Ctrl+/",
            "Ctrl+Insert",
            "Ctrl+Home",
            "Ctrl+End",
            "Ctrl+PageDown",
        ] {
            let parsed = sc(text);
            assert_eq!(parsed.to_string(), text);
            assert_eq!(sc(&parsed.to_string()), parsed);
        }
    }

    #[test]
    fn invalid_text_is_rejected() {
        let err = |t: &str| t.parse::<Shortcut>().unwrap_err();
        assert_eq!(err(""), ParseError::Empty);
        assert_eq!(err("   "), ParseError::Empty);
        assert_eq!(err("Ctrl++"), ParseError::Empty);
        assert_eq!(err("Ctrl+Shift"), ParseError::NoKey);
        assert_eq!(err("Ctrl+D+E"), ParseError::TwoKeys("D".into(), "E".into()));
        assert_eq!(err("Win+D"), ParseError::WindowsKey);
        assert_eq!(err("Ctrl+MetaLeft+D"), ParseError::WindowsKey);
        assert_eq!(err("Ctrl+Tab"), ParseError::Unsupported("Tab".into()));
        assert_eq!(
            err("Ctrl+ArrowUp"),
            ParseError::Unsupported("ArrowUp".into())
        );
        assert_eq!(err("Ctrl+Enter"), ParseError::Unsupported("Enter".into()));
        assert_eq!(err("Ctrl+F13"), ParseError::Unsupported("F13".into()));
        assert_eq!(err("Ctrl+F0"), ParseError::Unknown("F0".into()));
        assert_eq!(err("Ctrl+Hyper"), ParseError::Unknown("Hyper".into()));
        assert_eq!(err("Ctrl+DD"), ParseError::Unknown("DD".into()));
        assert_eq!(err("Ctrl+Numpad10"), ParseError::Unknown("Numpad10".into()));
        assert_eq!(
            err("Ctrl+Hyper").to_string(),
            "Unknown key: Hyper",
            "messages are shown in the settings"
        );
    }

    #[test]
    fn keys_without_ctrl_or_alt_are_rejected_except_function_keys() {
        for text in ["D", "Shift+D", "Space", "Numpad1", "Shift+1"] {
            let reason = sc(text).rejection().unwrap();
            assert!(reason.starts_with("Add Ctrl or Alt"), "{text}: {reason}");
        }
        assert_eq!(sc("F6").rejection(), None);
        assert_eq!(sc("Shift+F6").rejection(), None);
    }

    #[test]
    fn clipboard_windows_and_game_critical_keys_are_rejected() {
        for text in [
            "Ctrl+C",
            "Ctrl+Alt+C",
            "Ctrl+Shift+C",
            "Ctrl+V",
            "Ctrl+X",
            "Ctrl+A",
            "Ctrl+Z",
            "Ctrl+F",
            "Alt+F4",
            "Ctrl+Alt+F4",
            "Alt+Space",
            "Ctrl+Alt+Delete",
        ] {
            assert!(sc(text).rejection().is_some(), "{text} should be rejected");
        }
        assert_eq!(
            sc("Ctrl+C").rejection().unwrap(),
            "Ctrl+C copies items in the game; pick another"
        );
        // Only the exact clipboard shortcuts are taken.
        assert_eq!(sc("Ctrl+Shift+V").rejection(), None);
        assert_eq!(sc("Alt+C").rejection(), None);
    }

    #[test]
    fn game_defaults_warn_but_are_allowed() {
        let warns = |t: &str| sc(t).rejection().is_none() && sc(t).warning().is_some();
        assert!(warns("Ctrl+Q"));
        assert!(warns("Ctrl+T"));
        assert!(warns("Ctrl+U"));
        assert!(warns("Ctrl+Space"));
        assert!(warns("Ctrl+Shift+W"));
        assert!(warns("Alt+D"), "Alt (highlight) + D (detonate)");
        assert!(warns("Alt+Shift+T"), "the old click-through key");
        assert!(warns("Alt+1"));
        assert!(warns("F1"));
        assert!(warns("F8"));
        assert!(warns("Ctrl+Alt+Y"), "AltGr");
        assert_eq!(
            sc("Alt+D").warning().unwrap(),
            "Path of Exile 2 uses D for detonate; while you hold Alt (highlight) or Shift \
             (attack in place), D would reach exiled instead of the game"
        );
    }

    #[test]
    fn defaults_and_free_keys_have_no_warning() {
        for text in [
            "Ctrl+D",
            "Ctrl+Shift+D",
            "Ctrl+Shift+Y",
            "Alt+Y",
            "Alt+S",
            "F6",
            "Ctrl+F5",
        ] {
            assert_eq!(sc(text).rejection(), None, "{text}");
            assert_eq!(sc(text).warning(), None, "{text}");
        }
    }
}
