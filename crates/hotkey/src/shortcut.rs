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
    ("Tab", &["TAB"]),
    ("ArrowUp", &["ARROWUP", "UP"]),
    ("ArrowDown", &["ARROWDOWN", "DOWN"]),
    ("ArrowLeft", &["ARROWLEFT", "LEFT"]),
    ("ArrowRight", &["ARROWRIGHT", "RIGHT"]),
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

/// Keys that exist but are not offered as hotkeys (the chat, menus or Windows need them to
/// work).
const UNSUPPORTED: &[&str] = &[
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
            ParseError::NoKey => f.write_str("Add a key to the modifiers (for example Ctrl+F2)"),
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
    /// Windows, clipboard or copy shortcut that must keep working. Only safety and function:
    /// gameplay keys are the player's call and only get a [`Shortcut::warning`]. `None` =
    /// usable.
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
            Key::Named("Tab") if only(false, true, false) => "switches windows",
            Key::Named("Space") if only(false, true, false) => "opens the window menu",
            Key::Named("Delete") if self.ctrl && self.alt => "opens the Windows security screen",
            _ => return None,
        };
        Some(format!("{keys} {reason}; pick another"))
    }

    /// A clash worth knowing about that does not stop the shortcut from working: its key is
    /// one players use to move (WASD, arrows, Space) or for skills, flasks or panels (the
    /// left-hand cluster, Tab, or a Path of Exile 2 default binding), with or without
    /// modifiers, or AltGr. `None` = no known clash. Exiled's defaults never warn (ADR 0008).
    pub fn warning(&self) -> Option<String> {
        let keys = self.to_string();
        let key = self.key;
        if is_movement(key) {
            return Some(format!(
                "{key} is a movement key in Path of Exile 2 (WASD, arrows, dodge on Space); \
                 {keys} will get in the way while you move"
            ));
        }
        if let Some(use_) = gameplay_use(key) {
            return Some(format!(
                "{key} is a gameplay key in Path of Exile 2 ({use_}); {keys} can get in the way \
                 while you play"
            ));
        }
        if self.ctrl && self.alt {
            return Some(
                "Ctrl+Alt is AltGr on many keyboard layouts; it may stop you typing some \
                 characters"
                    .into(),
            );
        }
        None
    }
}

/// Movement and dodge: WASD, the arrow keys and Space (dodge roll).
fn is_movement(key: Key) -> bool {
    matches!(
        key,
        Key::Letter(b'W' | b'A' | b'S' | b'D')
            | Key::Named("Space" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight")
    )
}

/// The left-hand cluster players keep their fingers on (skills, flasks, panels), whether or
/// not the game binds the key by default; WASD and Space are movement, checked first.
const LEFT_CLUSTER: &[Key] = &[
    Key::Letter(b'Q'),
    Key::Letter(b'E'),
    Key::Letter(b'R'),
    Key::Letter(b'T'),
    Key::Letter(b'F'),
    Key::Letter(b'G'),
    Key::Letter(b'Z'),
    Key::Letter(b'X'),
    Key::Letter(b'C'),
    Key::Letter(b'V'),
    Key::Letter(b'B'),
    Key::Digit(1),
    Key::Digit(2),
    Key::Digit(3),
    Key::Digit(4),
    Key::Digit(5),
    Key::Named("`"),
    Key::Named("Tab"),
];

/// What the game uses the key for, for keys players press while playing: a Path of Exile 2
/// default binding, or the left-hand cluster.
fn gameplay_use(key: Key) -> Option<&'static str> {
    game_use(key).or_else(|| {
        LEFT_CLUSTER
            .contains(&key)
            .then_some("left-hand gameplay keys")
    })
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
            "Ctrl+Tab",
            "Ctrl+ArrowUp",
            "Alt+ArrowLeft",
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
        assert_eq!(err("Ctrl+Escape"), ParseError::Unsupported("Escape".into()));
        assert_eq!(
            err("Ctrl+Backspace"),
            ParseError::Unsupported("Backspace".into())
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
        for text in ["D", "Shift+D", "Space", "Numpad1", "Shift+1", "Shift+Y"] {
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
            "Alt+Tab",
        ] {
            assert!(sc(text).rejection().is_some(), "{text} should be rejected");
        }
        assert_eq!(
            sc("Alt+Tab").rejection().unwrap(),
            "Alt+Tab switches windows; pick another"
        );
        // Tab with other modifiers is a gameplay key (map): a warning, not a refusal.
        assert_eq!(sc("Ctrl+Tab").rejection(), None);
        assert_eq!(sc("Alt+Shift+Tab").rejection(), None);
        assert_eq!(
            sc("Ctrl+C").rejection().unwrap(),
            "Ctrl+C copies items in the game; pick another"
        );
        // Only the exact clipboard shortcuts are taken.
        assert_eq!(sc("Ctrl+Shift+V").rejection(), None);
        assert_eq!(sc("Alt+C").rejection(), None);
    }

    #[test]
    fn movement_keys_warn_but_the_player_may_use_them() {
        for text in [
            "Ctrl+W",
            "Ctrl+Shift+A",
            "Alt+S",
            "Ctrl+D",
            "Ctrl+Shift+D",
            "Ctrl+Alt+Shift+D",
            "Ctrl+Space",
            "Shift+Alt+Space",
            "Ctrl+ArrowUp",
            "Alt+Left",
        ] {
            assert_eq!(sc(text).rejection(), None, "{text}");
            let warning = sc(text).warning().unwrap();
            assert!(warning.contains("movement key"), "{text}: {warning}");
        }
        assert_eq!(
            sc("Ctrl+D").warning().unwrap(),
            "D is a movement key in Path of Exile 2 (WASD, arrows, dodge on Space); Ctrl+D will \
             get in the way while you move"
        );
    }

    #[test]
    fn gameplay_keys_warn_with_any_modifier() {
        let warns = |t: &str| sc(t).rejection().is_none() && sc(t).warning().is_some();
        // Left-hand cluster, bound by default or not.
        for text in [
            "Ctrl+Q",
            "Ctrl+T",
            "Alt+E",
            "Ctrl+Shift+R",
            "Ctrl+G",
            "Alt+B",
            "Ctrl+Shift+X",
            "Alt+1",
            "Ctrl+3",
            "Ctrl+5",
            "Ctrl+`",
            "Alt+C",
            "Ctrl+Tab",
        ] {
            assert!(warns(text), "{text}");
        }
        // Path of Exile 2 default bindings outside the cluster.
        for text in [
            "Ctrl+U",
            "Ctrl+I",
            "Alt+P",
            "Ctrl+Shift+O",
            "Ctrl+6",
            "F1",
            "F8",
        ] {
            assert!(warns(text), "{text}");
        }
        assert!(warns("Ctrl+Alt+Y"), "AltGr");
        assert_eq!(
            sc("Ctrl+Shift+Q").warning().unwrap(),
            "Q is a gameplay key in Path of Exile 2 (a skill); Ctrl+Shift+Q can get in the way \
             while you play"
        );
        assert_eq!(
            sc("Ctrl+G").warning().unwrap(),
            "G is a gameplay key in Path of Exile 2 (the skills panel); Ctrl+G can get in the \
             way while you play"
        );
    }

    #[test]
    fn defaults_and_free_keys_have_no_warning() {
        for text in [
            "F2",
            "F3",
            "F4",
            "Ctrl+F2",
            "F6",
            "F10",
            "Ctrl+Shift+Y",
            "Alt+Y",
            "Ctrl+Numpad1",
            "Ctrl+Home",
        ] {
            assert_eq!(sc(text).rejection(), None, "{text}");
            assert_eq!(sc(text).warning(), None, "{text}");
        }
    }
}
