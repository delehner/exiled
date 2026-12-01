//! The overlay follows Path of Exile 2 (change `overlay-follows-game`): the app starts with
//! Windows in the background (tray only), waits for the game, and only while the game runs
//! shows the launcher and arms the global hotkeys. When the game closes, the overlay hides,
//! the hotkeys are released and the app stays in the tray.
//!
//! Pure rules, tested without a desktop: the state machine fed by the shell's poll of the
//! game window ([`GameWatch`]), how the app was started ([`launched_in_background`]) and
//! what to do with the "start with Windows" entry ([`autostart_plan`]). The shell
//! (`src-tauri/src/lifecycle.rs`) looks for the window, writes the registry and shows or
//! hides the windows. Nothing here sends anything to the game.

use std::time::Duration;

/// How often the shell looks for the game window. Each look is a handful of cheap window
/// lookups, so waiting costs next to nothing.
pub const POLL_INTERVAL: Duration = Duration::from_millis(2500);

/// Looks in a row without the game before it counts as closed: the client briefly has no
/// window while it switches between fullscreen and windowed, and a single miss must not
/// hide the overlay in the middle of a session.
pub const EXIT_AFTER_MISSES: u8 = 2;

/// The argument the "start with Windows" entry passes: the app was started by Windows, not
/// by the player.
pub const BACKGROUND_ARG: &str = "--background";

/// Whether the game is running, as far as the app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No game window: tray only, no launcher, no hotkeys.
    Waiting,
    /// The game is running: launcher (when on) and hotkeys.
    InGame,
}

/// A change the shell acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The game appeared: show the launcher and arm the hotkeys.
    Started,
    /// The game is gone: hide the overlay and the launcher, release the hotkeys.
    Exited,
}

/// The game's state from successive looks at its window. Starts [`Phase::Waiting`], so the
/// first look that sees the game reports [`Change::Started`].
#[derive(Debug, Clone)]
pub struct GameWatch {
    phase: Phase,
    misses: u8,
}

impl Default for GameWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl GameWatch {
    pub fn new() -> Self {
        Self {
            phase: Phase::Waiting,
            misses: 0,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// One look: `running` is whether the game window was found. Returns the change to act
    /// on, if any. The game starts on the first look that sees it and ends after
    /// [`EXIT_AFTER_MISSES`] looks in a row without it.
    pub fn observe(&mut self, running: bool) -> Option<Change> {
        match (self.phase, running) {
            (Phase::Waiting, true) => {
                self.phase = Phase::InGame;
                self.misses = 0;
                Some(Change::Started)
            }
            (Phase::Waiting, false) => None,
            (Phase::InGame, true) => {
                self.misses = 0;
                None
            }
            (Phase::InGame, false) => {
                self.misses = self.misses.saturating_add(1);
                if self.misses >= EXIT_AFTER_MISSES {
                    self.phase = Phase::Waiting;
                    self.misses = 0;
                    Some(Change::Exited)
                } else {
                    None
                }
            }
        }
    }
}

/// The app was started by the "start with Windows" entry (it passes [`BACKGROUND_ARG`]),
/// not by the player. `args` without the program name.
pub fn launched_in_background<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|a| a.as_ref() == BACKGROUND_ARG)
}

/// The command line of the "start with Windows" entry for the executable at `exe`.
pub fn autostart_command(exe: &str) -> String {
    format!("\"{exe}\" {BACKGROUND_ARG}")
}

/// What to do with the "start with Windows" entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutostartPlan {
    /// It is already as the setting wants.
    Keep,
    /// Write it (missing, or pointing at another executable after a reinstall).
    Write,
    /// Remove it (the setting is off).
    Remove,
}

/// The entry `current` (as read, `None` when missing) against the setting and the
/// `wanted` command line ([`autostart_command`]). Only our own entry is ever touched; the
/// player turning exiled off in Task Manager is kept by Windows elsewhere and respected.
pub fn autostart_plan(enabled: bool, current: Option<&str>, wanted: &str) -> AutostartPlan {
    match (enabled, current) {
        (true, Some(c)) if c.eq_ignore_ascii_case(wanted) => AutostartPlan::Keep,
        (true, _) => AutostartPlan::Write,
        (false, Some(_)) => AutostartPlan::Remove,
        (false, None) => AutostartPlan::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_waiting_and_the_first_sighting_starts_the_game() {
        let mut watch = GameWatch::new();
        assert_eq!(watch.phase(), Phase::Waiting);
        assert_eq!(watch.observe(false), None);
        assert_eq!(watch.observe(false), None);
        assert_eq!(watch.observe(true), Some(Change::Started));
        assert_eq!(watch.phase(), Phase::InGame);
        // Still there: nothing new.
        assert_eq!(watch.observe(true), None);
    }

    #[test]
    fn the_game_ends_only_after_misses_in_a_row() {
        let mut watch = GameWatch::new();
        watch.observe(true);
        // One miss (fullscreen switch) and back: still in game, and the count restarts.
        assert_eq!(watch.observe(false), None);
        assert_eq!(watch.observe(true), None);
        assert_eq!(watch.observe(false), None);
        assert_eq!(watch.phase(), Phase::InGame);
        assert_eq!(watch.observe(false), Some(Change::Exited));
        assert_eq!(watch.phase(), Phase::Waiting);
        // Closed stays closed until the game comes back, then starts again.
        assert_eq!(watch.observe(false), None);
        assert_eq!(watch.observe(true), Some(Change::Started));
    }

    #[test]
    fn a_restart_between_looks_is_one_exit_and_one_start() {
        let mut watch = GameWatch::new();
        let looks = [true, false, false, true, true, false, false];
        let changes: Vec<Change> = looks.iter().filter_map(|&r| watch.observe(r)).collect();
        assert_eq!(
            changes,
            [
                Change::Started,
                Change::Exited,
                Change::Started,
                Change::Exited
            ]
        );
    }

    #[test]
    fn background_launch_is_the_autostart_argument() {
        assert!(launched_in_background(["--background"]));
        assert!(launched_in_background(["--foo", "--background"]));
        assert!(!launched_in_background(Vec::<String>::new()));
        assert!(!launched_in_background(["--Background", "background"]));
    }

    #[test]
    fn autostart_entry_follows_the_setting() {
        let wanted = autostart_command(r"C:\Program Files\exiled\exiled.exe");
        assert_eq!(
            wanted,
            r#""C:\Program Files\exiled\exiled.exe" --background"#
        );
        assert_eq!(autostart_plan(true, None, &wanted), AutostartPlan::Write);
        assert_eq!(
            autostart_plan(true, Some(&wanted), &wanted),
            AutostartPlan::Keep
        );
        // Windows paths are not case sensitive.
        assert_eq!(
            autostart_plan(true, Some(&wanted.to_uppercase()), &wanted),
            AutostartPlan::Keep
        );
        // Reinstalled elsewhere: point it at the new executable.
        assert_eq!(
            autostart_plan(true, Some(r#""D:\old\exiled.exe" --background"#), &wanted),
            AutostartPlan::Write
        );
        assert_eq!(
            autostart_plan(false, Some(&wanted), &wanted),
            AutostartPlan::Remove
        );
        assert_eq!(autostart_plan(false, None, &wanted), AutostartPlan::Keep);
    }
}
