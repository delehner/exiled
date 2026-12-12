//! What one manual press of a hotkey sends to the game, as pure data and a fixed order of
//! steps (no input is sent here: the app turns [`KeyEvent`]s into `SendInput` calls).
//!
//! - [`chord`]: the key events of one `Ctrl+<letter>`, used by the price check (`Ctrl+C`) and
//!   the vendor search (`Ctrl+F`, `Ctrl+A`, `Ctrl+V`).
//! - [`run`]: the vendor search press, once: gate on the setting and the game window, save
//!   the clipboard, write exiled's own text, `Ctrl+F`, `Ctrl+A`, `Ctrl+V`, restore the
//!   clipboard. Never repeats, never clicks, never presses Enter or any other key.

use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

/// Pause after a vendor press before another can start: holding the key repeats it, and a
/// repeat must not become a second run.
pub const COOLDOWN: Duration = Duration::from_millis(600);

/// Why [`Busy::try_acquire`] refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Another press that sends input or touches the clipboard is running.
    Running,
    /// The last one ended less than the cooldown ago.
    Cooldown,
}

/// One flag shared by every press that sends input to the game or touches the clipboard
/// (the price check's Ctrl+C and the vendor search): whichever comes second is dropped.
#[derive(Debug)]
pub struct Busy {
    state: Mutex<(bool, Option<Instant>)>,
}

impl Default for Busy {
    fn default() -> Self {
        Self::new()
    }
}

impl Busy {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new((false, None)),
        }
    }

    /// Takes the flag unless a press runs or the last one ended less than `cooldown` before
    /// `now`. It is released (and the end time kept) when the permit drops.
    pub fn try_acquire(&self, now: Instant, cooldown: Duration) -> Result<Permit<'_>, Refused> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.0 {
            return Err(Refused::Running);
        }
        if state
            .1
            .is_some_and(|ended| now.saturating_duration_since(ended) < cooldown)
        {
            return Err(Refused::Cooldown);
        }
        state.0 = true;
        Ok(Permit { busy: self })
    }
}

/// Holds [`Busy`] until dropped.
#[derive(Debug)]
pub struct Permit<'a> {
    busy: &'a Busy,
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut state = self
            .busy
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *state = (false, Some(Instant::now()));
    }
}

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
    /// The game lost the focus between two keys: the rest was not sent.
    Aborted,
}

/// The effects of a press, implemented by the app (and by a recorder in tests).
pub trait Io {
    /// Path of Exile 2 is the foreground window.
    fn game_focused(&mut self) -> bool;
    /// The clipboard text, or `None` when empty or not text.
    fn read_clipboard(&mut self) -> Option<String>;
    fn write_clipboard(&mut self, text: &str) -> Result<(), String>;
    /// Changes whenever anything writes the clipboard (not its content).
    fn clipboard_sequence(&mut self) -> u32;
    /// `Ctrl+<letter>`, one batch ([`chord`]).
    fn send_chord(&mut self, letter: u8) -> Result<(), String>;
    fn pause(&mut self, how_long: Duration);
}

/// One press of the vendor search hotkey. `text` runs only after the gate (setting on and
/// game in front), so a press outside the game never looks at the build.
///
/// The clipboard is read once (to put it back) and written with our text, then with the old
/// text, after the keys were sent, also when writing or sending failed. The old text is not
/// put back when something else wrote the clipboard meanwhile (the player copied), nor when
/// it was empty or not text. The game must still be in front before each key; if not, the
/// rest is not sent.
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
    let written = io.write_clipboard(&text);
    let ours = io.clipboard_sequence();
    let sent = match written {
        Ok(()) => send_sequence(io),
        Err(e) => Err(Stop::Failed(e)),
    };
    if matches!(sent, Ok(())) {
        io.pause(PASTE_WAIT);
    }
    let restored = match saved {
        Some(previous) if io.clipboard_sequence() == ours => io.write_clipboard(&previous),
        _ => Ok(()),
    };
    match (sent, restored) {
        (Ok(()), Ok(())) => Outcome::Filled,
        (Err(Stop::Aborted), _) => Outcome::Aborted,
        (Err(Stop::Failed(e)), _) | (Ok(()), Err(e)) => Outcome::Failed(e),
    }
}

enum Stop {
    Failed(String),
    Aborted,
}

fn send_sequence(io: &mut impl Io) -> Result<(), Stop> {
    for (i, letter) in SEQUENCE.into_iter().enumerate() {
        if !io.game_focused() {
            return Err(Stop::Aborted);
        }
        io.send_chord(letter).map_err(Stop::Failed)?;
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
        /// Focus answers in order; the last one repeats.
        focus: Vec<bool>,
        clipboard: Option<String>,
        seq: u32,
        fail_on_chord: Option<u8>,
        fail_first_write: bool,
        /// The player copies something right after this chord.
        copy_after: Option<u8>,
    }

    impl Rec {
        fn new(focused: bool) -> Self {
            Self {
                steps: Vec::new(),
                focus: vec![focused],
                clipboard: Some("old".into()),
                seq: 1,
                fail_on_chord: None,
                fail_first_write: false,
                copy_after: None,
            }
        }
    }

    impl Io for Rec {
        fn game_focused(&mut self) -> bool {
            self.steps.push(Step::Focus);
            if self.focus.len() > 1 {
                self.focus.remove(0)
            } else {
                self.focus[0]
            }
        }
        fn read_clipboard(&mut self) -> Option<String> {
            self.steps.push(Step::Read);
            self.clipboard.clone()
        }
        fn write_clipboard(&mut self, text: &str) -> Result<(), String> {
            self.steps.push(Step::Write(text.into()));
            if std::mem::take(&mut self.fail_first_write) {
                return Err("no clipboard".into());
            }
            self.clipboard = Some(text.into());
            self.seq += 1;
            Ok(())
        }
        fn clipboard_sequence(&mut self) -> u32 {
            self.seq
        }
        fn send_chord(&mut self, letter: u8) -> Result<(), String> {
            self.steps.push(Step::Chord(letter));
            if self.copy_after == Some(letter) {
                self.clipboard = Some("player copy".into());
                self.seq += 1;
            }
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
                Step::Focus,
                Step::Chord(b'F'),
                Step::Pause(OPEN_WAIT),
                Step::Focus,
                Step::Chord(b'A'),
                Step::Pause(KEY_GAP),
                Step::Focus,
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
    fn losing_the_focus_between_keys_stops_and_restores_the_clipboard() {
        // In front at the gate and for Ctrl+F, then gone before Ctrl+A.
        let mut io = Rec::new(true);
        io.focus = vec![true, true, false];
        assert_eq!(run(&mut io, true, ready), Outcome::Aborted);
        let chords: Vec<_> = io
            .steps
            .iter()
            .filter(|s| matches!(s, Step::Chord(_)))
            .collect();
        assert_eq!(chords, vec![&Step::Chord(b'F')]);
        assert_eq!(io.steps.last(), Some(&Step::Write("old".into())));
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
    fn a_failed_write_sends_nothing_and_still_tries_to_restore() {
        let mut io = Rec::new(true);
        io.fail_first_write = true;
        assert_eq!(
            run(&mut io, true, ready),
            Outcome::Failed("no clipboard".into())
        );
        assert!(!io.steps.iter().any(|s| matches!(s, Step::Chord(_))));
        assert_eq!(io.steps.last(), Some(&Step::Write("old".into())));
    }

    #[test]
    fn a_copy_by_the_player_meanwhile_is_not_overwritten() {
        let mut io = Rec::new(true);
        io.copy_after = Some(b'V');
        assert_eq!(run(&mut io, true, ready), Outcome::Filled);
        assert_eq!(io.clipboard.as_deref(), Some("player copy"));
        assert!(!io.steps.contains(&Step::Write("old".into())));
    }

    #[test]
    fn an_empty_clipboard_is_not_written_back() {
        let mut io = Rec::new(true);
        io.clipboard = None;
        assert_eq!(run(&mut io, true, ready), Outcome::Filled);
        assert_eq!(io.steps.last(), Some(&Step::Pause(PASTE_WAIT)));
    }

    #[test]
    fn a_second_press_while_one_runs_is_refused() {
        let busy = Busy::new();
        let now = Instant::now();
        let first = busy.try_acquire(now, COOLDOWN).unwrap();
        assert_eq!(
            busy.try_acquire(now, Duration::ZERO).unwrap_err(),
            Refused::Running
        );
        drop(first);
        assert!(busy.try_acquire(now + COOLDOWN * 2, COOLDOWN).is_ok());
    }

    #[test]
    fn a_repeat_inside_the_cooldown_is_refused() {
        let busy = Busy::new();
        drop(busy.try_acquire(Instant::now(), COOLDOWN).unwrap());
        // Auto-repeat of a held key arrives right after the run ended.
        let soon = Instant::now() + Duration::from_millis(50);
        assert_eq!(
            busy.try_acquire(soon, COOLDOWN).unwrap_err(),
            Refused::Cooldown
        );
        // The price check has no cooldown.
        assert!(busy.try_acquire(soon, Duration::ZERO).is_ok());
    }

    #[test]
    fn a_press_after_the_cooldown_runs() {
        let busy = Busy::new();
        drop(busy.try_acquire(Instant::now(), COOLDOWN).unwrap());
        let later = Instant::now() + COOLDOWN + Duration::from_millis(10);
        assert!(busy.try_acquire(later, COOLDOWN).is_ok());
    }
}
