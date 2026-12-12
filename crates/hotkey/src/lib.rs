//! The overlay's global hotkeys: parsing and checking key combinations, and the hotkey
//! settings saved in `settings.json`.
//!
//! - [`Shortcut`]: one key combination (`Ctrl+Shift+Y`), parsed from what the player or the
//!   settings UI typed, with [`Shortcut::rejection`] (unusable: fires while typing, or a
//!   Windows, clipboard or game-critical key) and [`Shortcut::warning`] (clashes with a Path
//!   of Exile 2 default binding or AltGr, but allowed).
//! - [`Hotkeys`]: the configurable hotkeys, with [`Hotkeys::check`] for the settings UI
//!   and [`Hotkeys::sanitized`] for files written by older versions or by hand.
//!
//! - [`press`]: what one press of the vendor search hotkey does (the key sequence, the gating
//!   and the clipboard order), against a small I/O trait the app implements.
//!
//! Pure Rust, no Tauri: registering the hotkeys is the app's job.

pub mod press;
mod shortcut;
pub mod watch;

use serde::{Deserialize, Serialize};

pub use shortcut::{Key, ParseError, Shortcut};

/// What a hotkey does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Copy the hovered item (when allowed) and price it.
    PriceCheck,
    /// Show the overlay, or hide it when shown.
    ToggleOverlay,
    /// Let mouse clicks pass through the overlay, or stop.
    ClickThrough,
    /// Fill the game's search box with the vendor search (opt-in, see [`press`]).
    VendorSearch,
    /// Show or hide the values of the equipped items (the icons over the inventory's
    /// equipment slots; change `gear-equipped-only`). Nothing is sent to the game.
    GearValues,
    /// Show the active guide's window for the zone the player is in, or hide it when shown
    /// (change `guide-window`). Nothing is sent to the game.
    ZoneGuide,
    /// Show the overlay with the character picker open (change `character-profiles`).
    /// Nothing is sent to the game.
    PickCharacter,
}

impl Action {
    /// In the order the settings show them; earlier ones win a duplicate.
    pub const ALL: [Action; 7] = [
        Action::PriceCheck,
        Action::ToggleOverlay,
        Action::ClickThrough,
        Action::VendorSearch,
        Action::GearValues,
        Action::ZoneGuide,
        Action::PickCharacter,
    ];

    /// Shown to the player (tray, overlay warning, settings).
    pub fn label(self) -> &'static str {
        match self {
            Action::PriceCheck => "price check",
            Action::ToggleOverlay => "show/hide overlay",
            Action::ClickThrough => "click-through",
            Action::VendorSearch => "vendor search",
            Action::GearValues => "show/hide equipped values",
            Action::ZoneGuide => "show/hide zone guide",
            Action::PickCharacter => "pick character",
        }
    }

    /// The default key combination (ADR 0008): F-row keys Path of Exile 2 does not bind
    /// (it binds F1 and F8), away from the left-hand movement and skill keys, one press each
    /// while the right hand stays on the mouse. F5 and F9 are left free: Awakened PoE Trade
    /// and Exiled Exchange 2 use them for chat commands. The vendor search takes F6 (free in
    /// both, and next to F2-F4); it only registers while its own setting is on. The equipped
    /// values toggle takes F10 (no game binding, not used by those tools, and outside the
    /// vendor search's first fallback F7). The zone guide takes F7 (no game binding, not
    /// used by those tools; a file whose vendor search fell back to F7 keeps it, and the
    /// zone guide then takes F11). The character picker (change
    /// `character-profiles`) takes Shift+F3, next to show/hide overlay: every free single
    /// F-row key is already a default or a fallback.
    pub fn default_keys(self) -> &'static str {
        match self {
            Action::PriceCheck => "F2",
            Action::ToggleOverlay => "F3",
            Action::ClickThrough => "F4",
            Action::VendorSearch => "F6",
            Action::GearValues => "F10",
            Action::ZoneGuide => "F7",
            Action::PickCharacter => "Shift+F3",
        }
    }

    /// Keys tried, in order, when the default is taken by another hotkey the player set
    /// (an old file with the click-through on F6, say). Free F-row keys without warnings.
    pub fn fallback_keys(self) -> &'static [&'static str] {
        match self {
            Action::VendorSearch => &["F7", "F10", "F11"],
            Action::GearValues => &["F11", "F7"],
            Action::ZoneGuide => &["F11"],
            Action::PickCharacter => &["Shift+F4"],
            _ => &[],
        }
    }

    /// The defaults of ADR 0007, replaced by ADR 0008 (D is a movement key). The vendor
    /// search came after, so it has none.
    pub fn old_default_keys(self) -> Option<&'static str> {
        match self {
            Action::PriceCheck => Some("Ctrl+D"),
            Action::ToggleOverlay => Some("Ctrl+Shift+D"),
            Action::ClickThrough => Some("Ctrl+Shift+Y"),
            Action::VendorSearch
            | Action::GearValues
            | Action::ZoneGuide
            | Action::PickCharacter => None,
        }
    }
}

/// Version of the default hotkeys. Settings saved with an older one (or none) get
/// [`Hotkeys::migrate_defaults`] when loaded.
pub const DEFAULTS_VERSION: u32 = 2;

/// The configurable hotkeys as saved in `settings.json`. A missing field takes its default
/// (files from before configurable hotkeys); `null` turns that hotkey off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub price_check: Option<String>,
    pub toggle_overlay: Option<String>,
    pub click_through: Option<String>,
    /// Only registered while the "Vendor search hotkey" setting is on
    /// ([`Hotkeys::registered`]).
    pub vendor_search: Option<String>,
    /// Shows or hides the equipped items' values (change `gear-equipped-only`). A file from
    /// before it has no field: the default.
    pub gear_values: Option<String>,
    /// Shows or hides the active guide's window for the current zone (change
    /// `guide-window`). A file from before it has no field: the default.
    pub zone_guide: Option<String>,
    /// Opens the character picker (change `character-profiles`). A file from before it has
    /// no field: the default.
    pub pick_character: Option<String>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            price_check: Some(Action::PriceCheck.default_keys().into()),
            toggle_overlay: Some(Action::ToggleOverlay.default_keys().into()),
            click_through: Some(Action::ClickThrough.default_keys().into()),
            vendor_search: Some(Action::VendorSearch.default_keys().into()),
            gear_values: Some(Action::GearValues.default_keys().into()),
            zone_guide: Some(Action::ZoneGuide.default_keys().into()),
            pick_character: Some(Action::PickCharacter.default_keys().into()),
        }
    }
}

/// How bad a [`Problem`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// The hotkey cannot be saved.
    Error,
    /// The hotkey works but may clash with the game or the keyboard layout.
    Warning,
}

/// Something wrong with one hotkey, for the settings UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub action: Action,
    pub level: Level,
    pub message: String,
}

/// Result of [`Hotkeys::check`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Checked {
    /// The hotkeys in canonical form; the ones that could not be parsed are kept as given.
    pub hotkeys: Hotkeys,
    pub problems: Vec<Problem>,
}

impl Checked {
    /// The first error, if any: what saving the hotkeys would be refused for.
    pub fn first_error(&self) -> Option<&Problem> {
        self.problems.iter().find(|p| p.level == Level::Error)
    }
}

impl Hotkeys {
    pub fn get(&self, action: Action) -> Option<&str> {
        match action {
            Action::PriceCheck => self.price_check.as_deref(),
            Action::ToggleOverlay => self.toggle_overlay.as_deref(),
            Action::ClickThrough => self.click_through.as_deref(),
            Action::VendorSearch => self.vendor_search.as_deref(),
            Action::GearValues => self.gear_values.as_deref(),
            Action::ZoneGuide => self.zone_guide.as_deref(),
            Action::PickCharacter => self.pick_character.as_deref(),
        }
    }

    pub fn set(&mut self, action: Action, keys: Option<String>) {
        let slot = match action {
            Action::PriceCheck => &mut self.price_check,
            Action::ToggleOverlay => &mut self.toggle_overlay,
            Action::ClickThrough => &mut self.click_through,
            Action::VendorSearch => &mut self.vendor_search,
            Action::GearValues => &mut self.gear_values,
            Action::ZoneGuide => &mut self.zone_guide,
            Action::PickCharacter => &mut self.pick_character,
        };
        *slot = keys;
    }

    /// The hotkeys to register: these, without the vendor search unless the player turned
    /// it on. Its keys stay reserved in [`Hotkeys::check`] either way.
    pub fn registered(&self, vendor_search_on: bool) -> Hotkeys {
        let mut out = self.clone();
        if !vendor_search_on {
            out.vendor_search = None;
        }
        out
    }

    /// Parses and checks every hotkey: unreadable or rejected keys and duplicates (the later
    /// action loses) are errors; clashes with game defaults or AltGr are warnings. Blank
    /// text counts as off.
    pub fn check(&self) -> Checked {
        self.check_edited(None)
    }

    /// [`Hotkeys::check`] for a change the player just made to `edited`: a duplicate is
    /// reported on the edited hotkey, never on the one that already had those keys.
    pub fn check_edited(&self, edited: Option<Action>) -> Checked {
        let mut hotkeys = self.clone();
        let mut problems = Vec::new();
        let mut used: Vec<(Shortcut, Action)> = Vec::new();
        let order = Action::ALL
            .into_iter()
            .filter(|a| Some(*a) != edited)
            .chain(edited);
        for action in order {
            let Some(text) = self.get(action).map(str::trim) else {
                continue;
            };
            if text.is_empty() {
                hotkeys.set(action, None);
                continue;
            }
            let error = |message: String| Problem {
                action,
                level: Level::Error,
                message,
            };
            let shortcut = match text.parse::<Shortcut>() {
                Ok(shortcut) => shortcut,
                Err(e) => {
                    problems.push(error(e.to_string()));
                    continue;
                }
            };
            hotkeys.set(action, Some(shortcut.to_string()));
            if let Some(reason) = shortcut.rejection() {
                problems.push(error(reason));
                continue;
            }
            // Holding C for the hotkey would mix with the C exiled sends.
            if action == Action::PriceCheck && shortcut.key == Key::Letter(b'C') {
                problems.push(error(format!(
                    "{shortcut}: the price check presses C itself; pick another key"
                )));
                continue;
            }
            if let Some((_, other)) = used.iter().find(|(s, _)| *s == shortcut) {
                problems.push(error(format!(
                    "{shortcut} is already the {} hotkey; change that one first or pick another",
                    other.label()
                )));
                continue;
            }
            used.push((shortcut, action));
            if let Some(message) = shortcut.warning() {
                problems.push(Problem {
                    action,
                    level: Level::Warning,
                    message,
                });
            }
        }
        problems.sort_by_key(|p| Action::ALL.iter().position(|a| *a == p.action));
        Checked { hotkeys, problems }
    }

    /// Hotkeys saved under defaults `version` brought to the current defaults: each hotkey
    /// still on its old default moves to the new one; the player's own choices are kept. A
    /// new default another hotkey already uses is not taken (the old one stays, and
    /// [`Hotkeys::sanitized`] deals with it).
    pub fn migrate_defaults(&self, version: u32) -> Hotkeys {
        let mut out = self.clone();
        if version >= DEFAULTS_VERSION {
            return out;
        }
        let canonical = |keys: &str| keys.parse::<Shortcut>().ok();
        for action in Action::ALL {
            let on_old_default = action.old_default_keys().is_some_and(|old| {
                self.get(action)
                    .and_then(canonical)
                    .is_some_and(|s| Some(s) == canonical(old))
            });
            if !on_old_default {
                continue;
            }
            let new = action.default_keys();
            let taken = Action::ALL
                .iter()
                .filter(|other| **other != action)
                .filter_map(|other| out.get(*other).and_then(canonical))
                .any(|s| Some(s) == canonical(new));
            if !taken {
                out.set(action, Some(new.to_owned()));
            }
        }
        out
    }

    /// Hotkeys safe to register, for settings loaded from disk (older versions, hand edits):
    /// canonical form, and each unusable hotkey replaced by its default, or turned off when
    /// the default is taken by another hotkey. Returns what was changed, for the log.
    pub fn sanitized(&self) -> (Hotkeys, Vec<String>) {
        let checked = self.check();
        let mut out = checked.hotkeys;
        let mut notes = Vec::new();
        for problem in checked.problems {
            if problem.level != Level::Error {
                continue;
            }
            let action = problem.action;
            let default = action.default_keys();
            let free = |keys: &str| {
                Action::ALL
                    .iter()
                    .filter(|other| **other != action)
                    .filter_map(|other| out.get(*other))
                    .all(|taken| taken != keys)
            };
            let replacement = std::iter::once(default)
                .chain(action.fallback_keys().iter().copied())
                .find(|keys| free(keys))
                .map(str::to_owned);
            notes.push(format!(
                "{} hotkey {:?} not usable ({}); {}",
                action.label(),
                self.get(action).unwrap_or_default(),
                problem.message,
                match &replacement {
                    Some(keys) => format!("using {keys}"),
                    None => "turned off".to_owned(),
                }
            ));
            out.set(action, replacement);
        }
        // A replacement can't create a new error: defaults pass every check and are only
        // used when no other hotkey has them.
        (out, notes)
    }

    /// The hotkeys to register: every one that is on and passes [`Hotkeys::check`].
    pub fn bindings(&self) -> Vec<(Action, Shortcut)> {
        let checked = self.check();
        Action::ALL
            .into_iter()
            .filter(|action| {
                !checked
                    .problems
                    .iter()
                    .any(|p| p.action == *action && p.level == Level::Error)
            })
            .filter_map(|action| {
                let shortcut = checked.hotkeys.get(action)?.parse().ok()?;
                Some((action, shortcut))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(p: &str, o: &str, c: &str) -> Hotkeys {
        let opt = |s: &str| (s != "-").then(|| s.to_owned());
        Hotkeys {
            price_check: opt(p),
            toggle_overlay: opt(o),
            click_through: opt(c),
            vendor_search: Some("F6".into()),
            gear_values: Some("F10".into()),
            // Off: these tests are about the other hotkeys (its own tests are below).
            zone_guide: None,
            pick_character: Some("Shift+F3".into()),
        }
    }

    #[test]
    fn defaults_are_valid_distinct_and_without_warnings() {
        let checked = Hotkeys::default().check();
        assert_eq!(checked.problems, vec![]);
        assert_eq!(checked.hotkeys, Hotkeys::default());
        assert_eq!(
            Hotkeys::default().bindings(),
            vec![
                (Action::PriceCheck, "F2".parse().unwrap()),
                (Action::ToggleOverlay, "F3".parse().unwrap()),
                (Action::ClickThrough, "F4".parse().unwrap()),
                (Action::VendorSearch, "F6".parse().unwrap()),
                (Action::GearValues, "F10".parse().unwrap()),
                (Action::ZoneGuide, "F7".parse().unwrap()),
                (Action::PickCharacter, "Shift+F3".parse().unwrap()),
            ]
        );
    }

    #[test]
    fn the_pick_character_default_is_free_of_warnings() {
        for text in std::iter::once(Action::PickCharacter.default_keys())
            .chain(Action::PickCharacter.fallback_keys().iter().copied())
        {
            let shortcut: Shortcut = text.parse().unwrap();
            assert_eq!(shortcut.rejection(), None, "{text}");
            assert_eq!(shortcut.warning(), None, "{text}");
        }
    }

    #[test]
    fn the_vendor_search_registers_only_when_on() {
        let hotkeys = Hotkeys::default();
        assert_eq!(hotkeys.registered(true), hotkeys);
        let off = hotkeys.registered(false);
        assert_eq!(off.vendor_search, None);
        assert_eq!(off.bindings().len(), 6);
        assert!(
            off.bindings()
                .iter()
                .all(|(action, _)| *action != Action::VendorSearch)
        );
        // Its key stays reserved while it is off: another hotkey cannot take F6.
        let taken = Hotkeys {
            click_through: Some("F6".into()),
            ..Hotkeys::default()
        };
        assert_eq!(taken.check().problems[0].action, Action::VendorSearch);
    }

    #[test]
    fn the_vendor_search_default_is_not_a_game_key() {
        let shortcut: Shortcut = Action::VendorSearch.default_keys().parse().unwrap();
        assert_eq!(shortcut.rejection(), None);
        assert_eq!(shortcut.warning(), None);
    }

    #[test]
    fn the_vendor_search_cannot_be_the_keys_it_sends() {
        for text in ["Ctrl+F", "Ctrl+A", "Ctrl+V"] {
            let mut hotkeys = Hotkeys::default();
            hotkeys.set(Action::VendorSearch, Some(text.into()));
            assert_eq!(
                hotkeys.check().first_error().map(|p| p.action),
                Some(Action::VendorSearch),
                "{text}"
            );
        }
    }

    #[test]
    fn serialized_shape_missing_fields_and_null() {
        assert_eq!(
            serde_json::to_value(Hotkeys::default()).unwrap(),
            serde_json::json!({
                "price_check": "F2",
                "toggle_overlay": "F3",
                "click_through": "F4",
                "vendor_search": "F6",
                "gear_values": "F10",
                "zone_guide": "F7",
                "pick_character": "Shift+F3"
            })
        );
        // Missing = default; null = off.
        let partial: Hotkeys =
            serde_json::from_str(r#"{"price_check":"Alt+S","click_through":null}"#).unwrap();
        assert_eq!(
            partial,
            Hotkeys {
                zone_guide: Some("F7".into()),
                ..keys("Alt+S", "F3", "-")
            }
        );
        // A file from before the vendor search has no field for it: the default.
        assert_eq!(partial.vendor_search.as_deref(), Some("F6"));
        assert_eq!(
            serde_json::to_value(Action::ToggleOverlay).unwrap(),
            "toggle_overlay"
        );
    }

    #[test]
    fn check_canonicalizes_and_reports_errors_and_warnings() {
        let checked = keys("ctrl+keyy", "Alt+Shift+T", "Ctrl+Hyper").check();
        assert_eq!(
            checked.hotkeys,
            keys("Ctrl+Y", "Alt+Shift+T", "Ctrl+Hyper"),
            "unparsable text is kept as given"
        );
        assert_eq!(
            checked.problems,
            vec![
                Problem {
                    action: Action::ToggleOverlay,
                    level: Level::Warning,
                    message: sc_warning("Alt+Shift+T"),
                },
                Problem {
                    action: Action::ClickThrough,
                    level: Level::Error,
                    message: "Unknown key: Hyper".into(),
                },
            ]
        );
        assert_eq!(
            checked.first_error().map(|p| p.action),
            Some(Action::ClickThrough)
        );
    }

    fn sc_warning(text: &str) -> String {
        text.parse::<Shortcut>().unwrap().warning().unwrap()
    }

    #[test]
    fn duplicates_are_an_error_on_the_later_action() {
        let checked = keys("F2", "shift+ctrl+y", "Ctrl+Shift+Y").check();
        assert_eq!(
            checked.problems,
            vec![Problem {
                action: Action::ClickThrough,
                level: Level::Error,
                message: "Ctrl+Shift+Y is already the show/hide overlay hotkey; change that one \
                          first or pick another"
                    .into(),
            }]
        );
    }

    #[test]
    fn the_edited_hotkey_loses_a_duplicate() {
        // The player records Ctrl+Shift+Y (the click-through key) for the price check.
        let candidate = keys("Ctrl+Shift+Y", "F3", "Ctrl+Shift+Y");
        let checked = candidate.check_edited(Some(Action::PriceCheck));
        assert_eq!(checked.problems.len(), 1);
        assert_eq!(checked.problems[0].action, Action::PriceCheck);
        assert!(
            checked.problems[0]
                .message
                .starts_with("Ctrl+Shift+Y is already the click-through hotkey")
        );
        // Without an edited hotkey the later one in the list loses.
        assert_eq!(candidate.check().problems[0].action, Action::ClickThrough);
    }

    #[test]
    fn c_is_refused_for_the_price_check_only() {
        let checked = keys("Alt+C", "-", "Alt+Shift+C").check();
        let errors: Vec<_> = checked
            .problems
            .iter()
            .filter(|p| p.level == Level::Error)
            .collect();
        assert_eq!(errors.len(), 1, "{:?}", checked.problems);
        assert_eq!(errors[0].action, Action::PriceCheck);
        assert_eq!(
            errors[0].message,
            "Alt+C: the price check presses C itself; pick another key"
        );
    }

    #[test]
    fn rejected_keys_are_errors_and_blank_is_off() {
        let checked = keys("Ctrl+C", "  ", "D").check();
        assert_eq!(checked.hotkeys, keys("Ctrl+C", "-", "D"));
        let errors: Vec<_> = checked
            .problems
            .iter()
            .map(|p| (p.action, p.level))
            .collect();
        assert_eq!(
            errors,
            vec![
                (Action::PriceCheck, Level::Error),
                (Action::ClickThrough, Level::Error)
            ]
        );
    }

    #[test]
    fn bindings_skip_off_and_invalid_hotkeys() {
        let bindings = keys("Ctrl+C", "-", "F7").bindings();
        assert_eq!(
            bindings,
            vec![
                (Action::ClickThrough, "F7".parse().unwrap()),
                (Action::VendorSearch, "F6".parse().unwrap()),
                (Action::GearValues, "F10".parse().unwrap()),
                (Action::PickCharacter, "Shift+F3".parse().unwrap()),
            ]
        );
    }

    #[test]
    fn sanitized_replaces_unusable_hotkeys_with_defaults() {
        let (fixed, notes) = keys("Win+D", "Alt+F4", "f4").sanitized();
        assert_eq!(
            fixed,
            Hotkeys {
                zone_guide: None,
                ..Hotkeys::default()
            }
        );
        assert_eq!(notes.len(), 2);
        assert!(notes[0].starts_with("price check hotkey \"Win+D\" not usable"));
        assert!(notes[0].ends_with("using F2"));
    }

    #[test]
    fn sanitized_turns_off_when_the_default_is_taken() {
        // The player moved the price check to the overlay's default, then the overlay key
        // became unusable: it can't fall back to its default.
        let (fixed, notes) = keys("F3", "F3", "-").sanitized();
        assert_eq!(fixed, keys("F3", "-", "-"));
        assert!(notes[0].ends_with("turned off"), "{notes:?}");
        assert_eq!(fixed.check().problems, vec![]);
    }

    #[test]
    fn the_vendor_search_takes_a_fallback_when_f6_is_taken() {
        // An old file that put the click-through on F6: the vendor search is not lost.
        let (fixed, notes) = keys("F2", "F3", "F6").sanitized();
        assert_eq!(fixed.vendor_search.as_deref(), Some("F7"));
        assert_eq!(fixed.click_through.as_deref(), Some("F6"));
        assert!(notes[0].ends_with("using F7"), "{notes:?}");
        assert_eq!(fixed.check().problems, vec![]);
        // And the next one when that is taken too.
        let (fixed, _) = Hotkeys {
            toggle_overlay: Some("F7".into()),
            ..keys("F2", "F3", "F6")
        }
        .sanitized();
        assert_eq!(fixed.vendor_search.as_deref(), Some("F11"));
        assert_eq!(fixed.gear_values.as_deref(), Some("F10"));
    }

    #[test]
    fn the_equipped_values_toggle_has_a_free_default_and_moves_when_taken() {
        let shortcut: Shortcut = Action::GearValues.default_keys().parse().unwrap();
        assert_eq!(shortcut.rejection(), None);
        assert_eq!(shortcut.warning(), None);
        for text in Action::GearValues.fallback_keys() {
            let s: Shortcut = text.parse().unwrap();
            assert_eq!((s.rejection(), s.warning()), (None, None), "{text}");
        }
        // A file from before it: the default, F10.
        let old: Hotkeys =
            serde_json::from_str(r#"{"price_check":"F2","vendor_search":"F6"}"#).unwrap();
        assert_eq!(old.gear_values.as_deref(), Some("F10"));
        // The player already uses F10 for another hotkey: it takes F11.
        let (fixed, notes) = Hotkeys {
            click_through: Some("F10".into()),
            ..Hotkeys::default()
        }
        .sanitized();
        assert_eq!(fixed.gear_values.as_deref(), Some("F11"));
        assert!(
            notes[0].starts_with("show/hide equipped values hotkey"),
            "{notes:?}"
        );
        assert_eq!(fixed.check().problems, vec![]);
        // Rebindable, and off with null.
        let mut mine = Hotkeys::default();
        mine.set(Action::GearValues, Some("Alt+F7".into()));
        assert_eq!(mine.check().problems, vec![]);
        mine.set(Action::GearValues, None);
        assert!(
            mine.bindings()
                .iter()
                .all(|(a, _)| *a != Action::GearValues)
        );
    }

    #[test]
    fn the_fallback_keys_are_free_of_errors_and_warnings() {
        for text in Action::VendorSearch.fallback_keys() {
            let shortcut: Shortcut = text.parse().unwrap();
            assert_eq!(shortcut.rejection(), None, "{text}");
            assert_eq!(shortcut.warning(), None, "{text}");
        }
    }

    #[test]
    fn sanitized_keeps_valid_choices_and_warnings() {
        let mine = keys("Alt+Q", "F7", "-");
        let (fixed, notes) = mine.sanitized();
        assert_eq!(fixed, mine, "a warning is the player's call");
        assert!(notes.is_empty());
    }

    #[test]
    fn movement_keys_are_the_players_call() {
        let mine = keys("Alt+D", "Ctrl+Space", "Ctrl+W");
        let checked = mine.check();
        assert!(checked.problems.iter().all(|p| p.level == Level::Warning));
        assert_eq!(checked.problems.len(), 3);
        let (fixed, notes) = mine.sanitized();
        assert_eq!(fixed, mine);
        assert!(notes.is_empty());
    }

    #[test]
    fn old_defaults_move_to_the_new_ones() {
        let old = keys("Ctrl+D", "Ctrl+Shift+D", "ctrl+shift+keyy");
        let new = Hotkeys {
            zone_guide: None,
            ..Hotkeys::default()
        };
        assert_eq!(old.migrate_defaults(1), new);
        assert_eq!(old.migrate_defaults(0), new);
        // Already on the current defaults version: the player chose these keys.
        assert_eq!(old.migrate_defaults(DEFAULTS_VERSION), old);
    }

    #[test]
    fn migration_keeps_custom_choices() {
        let mine = keys("Ctrl+D", "Alt+Y", "-");
        assert_eq!(mine.migrate_defaults(1), keys("F2", "Alt+Y", "-"));
        // A new default the player already uses elsewhere is not taken.
        let mine = keys("Ctrl+D", "F2", "Ctrl+Shift+Y");
        assert_eq!(mine.migrate_defaults(1), keys("Ctrl+D", "F2", "F4"));
    }

    #[test]
    fn the_zone_guide_has_a_free_default_and_moves_when_taken() {
        let shortcut: Shortcut = Action::ZoneGuide.default_keys().parse().unwrap();
        assert_eq!((shortcut.rejection(), shortcut.warning()), (None, None));
        for text in Action::ZoneGuide.fallback_keys() {
            let s: Shortcut = text.parse().unwrap();
            assert_eq!((s.rejection(), s.warning()), (None, None), "{text}");
        }
        // Not one of exiled's other defaults.
        for action in Action::ALL {
            if action != Action::ZoneGuide {
                assert_ne!(action.default_keys(), Action::ZoneGuide.default_keys());
            }
        }
        // A file from before it: the default, F7.
        let old: Hotkeys =
            serde_json::from_str(r#"{"price_check":"F2","gear_values":"F10"}"#).unwrap();
        assert_eq!(old.zone_guide.as_deref(), Some("F7"));
        // An older file whose vendor search fell back to F7: the vendor search keeps it,
        // the zone guide takes F11.
        let (fixed, notes) = Hotkeys {
            vendor_search: Some("F7".into()),
            ..Hotkeys::default()
        }
        .sanitized();
        assert_eq!(fixed.vendor_search.as_deref(), Some("F7"));
        assert_eq!(fixed.zone_guide.as_deref(), Some("F11"));
        assert!(
            notes[0].starts_with("show/hide zone guide hotkey"),
            "{notes:?}"
        );
        assert_eq!(fixed.check().problems, vec![]);
        // Rebindable, and off with null.
        let mut mine = Hotkeys::default();
        mine.set(Action::ZoneGuide, Some("Alt+F7".into()));
        assert_eq!(mine.check().problems, vec![]);
        assert!(
            mine.bindings()
                .contains(&(Action::ZoneGuide, "Alt+F7".parse().unwrap()))
        );
        mine.set(Action::ZoneGuide, None);
        assert!(mine.bindings().iter().all(|(a, _)| *a != Action::ZoneGuide));
        assert_eq!(
            serde_json::to_value(Action::ZoneGuide).unwrap(),
            "zone_guide"
        );
    }
}
