//! What one manual press of a hotkey sends to the game, as pure data and a fixed order of
//! steps (no input is sent here: the app turns [`KeyEvent`]s into `SendInput` calls).
//!
//! - [`chord`]: the key events of one `Ctrl+<letter>`, used by the price check (`Ctrl+C`) and
//!   the vendor search (`Ctrl+F`, `Ctrl+A`, `Ctrl+V`).
//! - [`run`]: the vendor search press, once: gate on the setting and the game window, save
//!   the clipboard, write exiled's own text, `Ctrl+F`, `Ctrl+A`, `Ctrl+V`, restore the
//!   clipboard. Never repeats, never clicks, never presses Enter or any other key.

use std::time::Duration;

/// A key the app may press for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vk {
    Ctrl,
    LeftShift,
    RightShift,
    LeftAlt,
    RightAlt,
    /// An ASCII capital letter, `b'A'..=b'Z'` (the same value as its Windows virtual key).
    Letter(u8),
}

/// One key going down or up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Vk,
    pub up: bool,
}

/// The modifiers the player still holds when the hotkey fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub ctrl: bool,
    pub left_shift: bool,
    pub right_shift: bool,
    pub left_alt: bool,
    pub right_alt: bool,
}

/// One `Ctrl+<letter>`, to be sent as a single batch so no other input lands in the middle.
///
/// - Player already holding Ctrl (a Ctrl+... hotkey): no Ctrl is injected, only the Shift/Alt
///   releases and the letter down, up. The player's own Ctrl stays down, untouched.
/// - Otherwise: Ctrl down first (so releasing a held Alt does not open the window menu), then
///   the releases, the letter down, up, and Ctrl up.
///
/// Every Shift or Alt still held from the hotkey gets a key-up, so the game sees Ctrl+letter
/// and not Ctrl+Shift+letter. Those releases are not undone on purpose (that would be more
/// input).
///
/// # Panics
///
/// If `letter` is not an ASCII capital letter.
pub fn chord(letter: u8, held: Held) -> Vec<KeyEvent> {
    assert!(letter.is_ascii_uppercase(), "chords are Ctrl+<letter>");
    let ev = |key, up| KeyEvent { key, up };
    let mut out = Vec::with_capacity(8);
    if !held.ctrl {
        out.push(ev(Vk::Ctrl, false));
    }
    for (down, key) in [
        (held.left_shift, Vk::LeftShift),
        (held.right_shift, Vk::RightShift),
        (held.left_alt, Vk::LeftAlt),
        (held.right_alt, Vk::RightAlt),
    ] {
        if down {
            out.push(ev(key, true));
        }
    }
    out.push(ev(Vk::Letter(letter), false));
    out.push(ev(Vk::Letter(letter), true));
    if !held.ctrl {
        out.push(ev(Vk::Ctrl, true));
    }
    out
}

/// The letters of the vendor press, in order: Ctrl+F (focus the search box), Ctrl+A (select
/// what is in it), Ctrl+V (paste over it). No Enter: the game highlights as the text changes.
pub const SEQUENCE: [u8; 3] = *b"FAV";
/// Wait after Ctrl+F for the game to open the search box.
pub const OPEN_WAIT: Duration = Duration::from_millis(120);
/// Wait between the next keys.
pub const KEY_GAP: Duration = Duration::from_millis(40);
/// Wait after Ctrl+V for the game to read the clipboard, before the old one is put back.
pub const PASTE_WAIT: Duration = Duration::from_millis(300);

/// The text a press would paste, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    Ready(String),
    /// No imported build.
    NoBuild,
    /// A build, but the chosen terms leave an empty search.
    Empty,
}

/// What a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Setting off or the game window not in front: nothing happened, not even a toast.
    Ignored,
    NoBuild,
    Empty,
    /// The three chords were sent and the old clipboard put back.
    Filled,
    Failed(String),
}

/// The effects of a press, implemented by the app (and by a recorder in tests).
pub trait Io {
    /// Path of Exile 2 is the foreground window.
    fn game_focused(&mut self) -> bool;
    /// The clipboard text, or `None` when empty or not text.
    fn read_clipboard(&mut self) -> Option<String>;
    fn write_clipboard(&mut self, text: &str) -> Result<(), String>;
    /// `Ctrl+<letter>`, one batch ([`chord`]).
    fn send_chord(&mut self, letter: u8) -> Result<(), String>;
    fn pause(&mut self, how_long: Duration);
}

/// One press of the vendor search hotkey. `text` runs only after the gate (setting on and
/// game in front), so a press outside the game never looks at the build.
///
/// The clipboard is read once (to put it back) and written with our text, then with the old
/// text, always after the keys were sent, also when sending failed. An empty or non-text
/// clipboard is not restored (there is nothing to put back).
pub fn run(io: &mut impl Io, enabled: bool, text: impl FnOnce() -> Text) -> Outcome {
    if !enabled || !io.game_focused() {
        return Outcome::Ignored;
    }
    let text = match text() {
        Text::Ready(text) => text,
        Text::NoBuild => return Outcome::NoBuild,
        Text::Empty => return Outcome::Empty,
    };
    let saved = io.read_clipboard();
    if let Err(e) = io.write_clipboard(&text) {
        return Outcome::Failed(e);
    }
    let sent = send_sequence(io);
    if sent.is_ok() {
        io.pause(PASTE_WAIT);
    }
    let restored = match saved {
        Some(previous) => io.write_clipboard(&previous),
        None => Ok(()),
    };
    match sent.and(restored) {
        Ok(()) => Outcome::Filled,
        Err(e) => Outcome::Failed(e),
    }
}

fn send_sequence(io: &mut impl Io) -> Result<(), String> {
    for (i, letter) in SEQUENCE.into_iter().enumerate() {
        io.send_chord(letter)?;
        if i + 1 < SEQUENCE.len() {
            io.pause(if i == 0 { OPEN_WAIT } else { KEY_GAP });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(key: Vk) -> KeyEvent {
        KeyEvent { key, up: false }
    }
    fn up(key: Vk) -> KeyEvent {
        KeyEvent { key, up: true }
    }

    #[test]
    fn a_plain_chord_is_ctrl_down_letter_ctrl_up() {
        assert_eq!(
            chord(b'C', Held::default()),
            vec![
                down(Vk::Ctrl),
                down(Vk::Letter(b'C')),
                up(Vk::Letter(b'C')),
                up(Vk::Ctrl)
            ]
        );
    }

    #[test]
    fn a_held_ctrl_is_left_alone() {
        let held = Held {
            ctrl: true,
            ..Held::default()
        };
        assert_eq!(
            chord(b'F', held),
            vec![down(Vk::Letter(b'F')), up(Vk::Letter(b'F'))]
        );
    }

    #[test]
    fn held_shift_and_alt_are_released_after_ctrl_goes_down() {
        let held = Held {
            left_shift: true,
            right_alt: true,
            ..Held::default()
        };
        assert_eq!(
            chord(b'A', held),
            vec![
                down(Vk::Ctrl),
                up(Vk::LeftShift),
                up(Vk::RightAlt),
                down(Vk::Letter(b'A')),
                up(Vk::Letter(b'A')),
                up(Vk::Ctrl)
            ]
        );
    }

    #[test]
    #[should_panic(expected = "Ctrl+<letter>")]
    fn only_letters_are_chords() {
        chord(b'1', Held::default());
    }

    #[test]
    fn the_press_is_exactly_ctrl_f_ctrl_a_ctrl_v() {
        assert_eq!(&SEQUENCE, b"FAV");
        assert!(!SEQUENCE.contains(&b'C'), "never a copy");
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Step {
        Focus,
        Read,
        Write(String),
        Chord(u8),
        Pause(Duration),
    }

    struct Rec {
        steps: Vec<Step>,
        focused: bool,
        clipboard: Option<String>,
        fail_on_chord: Option<u8>,
    }

    impl Rec {
        fn new(focused: bool) -> Self {
            Self {
                steps: Vec::new(),
                focused,
                clipboard: Some("old".into()),
                fail_on_chord: None,
            }
        }
    }

    impl Io for Rec {
        fn game_focused(&mut self) -> bool {
            self.steps.push(Step::Focus);
            self.focused
        }
        fn read_clipboard(&mut self) -> Option<String> {
            self.steps.push(Step::Read);
            self.clipboard.clone()
        }
        fn write_clipboard(&mut self, text: &str) -> Result<(), String> {
            self.steps.push(Step::Write(text.into()));
            self.clipboard = Some(text.into());
            Ok(())
        }
        fn send_chord(&mut self, letter: u8) -> Result<(), String> {
            self.steps.push(Step::Chord(letter));
            if self.fail_on_chord == Some(letter) {
                Err("blocked".into())
            } else {
                Ok(())
            }
        }
        fn pause(&mut self, how_long: Duration) {
            self.steps.push(Step::Pause(how_long));
        }
    }

    fn ready() -> Text {
        Text::Ready("filter".into())
    }

    #[test]
    fn the_clipboard_is_saved_first_and_restored_last() {
        let mut io = Rec::new(true);
        assert_eq!(run(&mut io, true, ready), Outcome::Filled);
        assert_eq!(
            io.steps,
            vec![
                Step::Focus,
                Step::Read,
                Step::Write("filter".into()),
                Step::Chord(b'F'),
                Step::Pause(OPEN_WAIT),
                Step::Chord(b'A'),
                Step::Pause(KEY_GAP),
                Step::Chord(b'V'),
                Step::Pause(PASTE_WAIT),
                Step::Write("old".into()),
            ]
        );
        assert_eq!(io.clipboard.as_deref(), Some("old"));
    }

    #[test]
    fn nothing_happens_with_the_setting_off() {
        let mut io = Rec::new(true);
        assert_eq!(run(&mut io, false, || panic!("no text")), Outcome::Ignored);
        assert!(
            io.steps.is_empty(),
            "not even a focus check: {:?}",
            io.steps
        );
    }

    #[test]
    fn nothing_happens_when_the_game_is_not_in_front() {
        let mut io = Rec::new(false);
        assert_eq!(run(&mut io, true, || panic!("no text")), Outcome::Ignored);
        assert_eq!(io.steps, vec![Step::Focus]);
        assert_eq!(io.clipboard.as_deref(), Some("old"));
    }

    #[test]
    fn without_a_build_or_text_nothing_is_sent_or_touched() {
        for (text, outcome) in [
            (Text::NoBuild, Outcome::NoBuild),
            (Text::Empty, Outcome::Empty),
        ] {
            let mut io = Rec::new(true);
            assert_eq!(run(&mut io, true, || text), outcome);
            assert_eq!(io.steps, vec![Step::Focus]);
        }
    }

    #[test]
    fn a_failed_send_stops_the_press_and_still_restores_the_clipboard() {
        let mut io = Rec::new(true);
        io.fail_on_chord = Some(b'A');
        assert_eq!(run(&mut io, true, ready), Outcome::Failed("blocked".into()));
        let chords: Vec<_> = io
            .steps
            .iter()
            .filter(|s| matches!(s, Step::Chord(_)))
            .collect();
        assert_eq!(chords, vec![&Step::Chord(b'F'), &Step::Chord(b'A')]);
        assert_eq!(io.steps.last(), Some(&Step::Write("old".into())));
    }

    #[test]
    fn an_empty_clipboard_is_not_written_back() {
        let mut io = Rec::new(true);
        io.clipboard = None;
        assert_eq!(run(&mut io, true, ready), Outcome::Filled);
        assert_eq!(io.steps.last(), Some(&Step::Pause(PASTE_WAIT)));
    }
}
