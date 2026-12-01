//! The overlay follows Path of Exile 2 (change `overlay-follows-game`): the app starts with
//! Windows in the background (tray only), waits for the game, and only while the game runs
//! shows the launcher and arms the global hotkeys. When the game closes, the overlay hides,
//! the hotkeys are released and the app stays in the tray.
//!
//! Pure rules, tested without a desktop: the state machine fed by the shell's poll of the
//! game window ([`GameWatch`]), how the app was started ([`launched_in_background`]) and
//! what to do with the "start with Windows" entry ([`autostart_plan`]) and which windows
//! hide and come back when the game is minimized and restored ([`MinimizeWatch`]). The shell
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

/// The exiled windows on screen (or to bring back): the overlay, the launcher button and
/// the mini HUD (the F2 badge, a toast, the inventory icons or the guide pill).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Windows {
    pub overlay: bool,
    pub launcher: bool,
    pub hud: bool,
}

impl Windows {
    /// At least one of them.
    pub fn any(self) -> bool {
        self.overlay || self.launcher || self.hud
    }
}

/// A change of the game window's minimized state the shell acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Minimize {
    /// The game was minimized: hide these (the ones that were showing).
    Hide(Windows),
    /// The game is back: show these again, without taking the focus.
    Restore(Windows),
}

/// The exiled windows follow the game window's minimize and restore (change
/// `overlay-follows-minimize`): what was showing when the game was minimized hides, and
/// only that comes back when it is restored. Fed by the shell's minimize hook and by its
/// poll (both may report the same state: a repeat does nothing).
#[derive(Debug, Clone, Default)]
pub struct MinimizeWatch {
    /// What was hidden at the minimize; `Some` while the game is minimized.
    stash: Option<Windows>,
}

impl MinimizeWatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// The game is minimized, as far as the watch knows.
    pub fn minimized(&self) -> bool {
        self.stash.is_some()
    }

    /// The game's window is now `minimized` or not; `None` when this look did not find it
    /// (the game closing, maybe from the taskbar while minimized): nothing changes, so the
    /// windows stay hidden until the game is seen again or the game watch says it closed
    /// ([`MinimizeWatch::reset`]). `showing`: the exiled windows on screen
    /// now (read at a minimize). `wanted`: what may still come back (read at a restore):
    /// the launcher's setting, and whether the HUD still has something to show (a badge
    /// whose time ran out while the game was minimized does not come back; a pending guide
    /// prompt does). The overlay comes back only if it was showing, the HUD only if it was
    /// showing and still has its view; the launcher follows its setting (it is only ever
    /// hidden while the game runs when the setting is off, and the setting may change while
    /// the game is minimized).
    pub fn observe(
        &mut self,
        minimized: Option<bool>,
        showing: Windows,
        wanted: Windows,
    ) -> Option<Minimize> {
        let minimized = minimized?;
        match (self.stash, minimized) {
            (None, true) => {
                self.stash = Some(showing);
                Some(Minimize::Hide(showing))
            }
            (Some(stash), false) => {
                self.stash = None;
                Some(Minimize::Restore(Windows {
                    overlay: stash.overlay && wanted.overlay,
                    launcher: wanted.launcher,
                    hud: stash.hud && wanted.hud,
                }))
            }
            _ => None,
        }
    }

    /// Windows that showed after the minimize hid the others (a hotkey whose check ran just
    /// before it): they hide too and come back with the rest. What to hide; nothing when the
    /// game is not minimized.
    pub fn also_hide(&mut self, showing: Windows) -> Windows {
        let Some(stash) = self.stash.as_mut() else {
            return Windows::default();
        };
        stash.overlay |= showing.overlay;
        stash.launcher |= showing.launcher;
        stash.hud |= showing.hud;
        showing
    }

    /// The game closed (or started again): nothing to bring back.
    pub fn reset(&mut self) {
        self.stash = None;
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

    const ALL: Windows = Windows {
        overlay: true,
        launcher: true,
        hud: true,
    };
    const NONE: Windows = Windows {
        overlay: false,
        launcher: false,
        hud: false,
    };

    #[test]
    fn a_minimize_hides_what_was_showing_and_a_restore_brings_back_only_that() {
        let mut watch = MinimizeWatch::new();
        let showing = Windows {
            overlay: false,
            launcher: true,
            hud: true,
        };
        assert_eq!(
            watch.observe(Some(true), showing, ALL),
            Some(Minimize::Hide(showing))
        );
        assert!(watch.minimized());
        // The hook and the poll both see it: a repeat does nothing.
        assert_eq!(watch.observe(Some(true), NONE, ALL), None);
        // The overlay was hidden before the minimize: it stays hidden.
        assert_eq!(
            watch.observe(Some(false), NONE, ALL),
            Some(Minimize::Restore(showing))
        );
        // A launcher turned on while the game was minimized shows at the restore.
        let launcher_off = Windows {
            launcher: false,
            ..ALL
        };
        watch.observe(Some(true), launcher_off, ALL);
        assert_eq!(
            watch.observe(Some(false), NONE, ALL),
            Some(Minimize::Restore(ALL))
        );
        assert!(!watch.minimized());
        assert_eq!(watch.observe(Some(false), ALL, ALL), None);
    }

    #[test]
    fn a_restore_leaves_out_what_went_away_while_minimized() {
        let mut watch = MinimizeWatch::new();
        watch.observe(Some(true), ALL, ALL);
        // The badge's time ran out and the launcher was turned off meanwhile.
        let wanted = Windows {
            overlay: true,
            launcher: false,
            hud: false,
        };
        assert_eq!(
            watch.observe(Some(false), NONE, wanted),
            Some(Minimize::Restore(Windows {
                overlay: true,
                launcher: false,
                hud: false,
            }))
        );
    }

    #[test]
    fn nothing_showing_means_nothing_to_bring_back() {
        let mut watch = MinimizeWatch::new();
        assert_eq!(
            watch.observe(Some(true), NONE, ALL),
            Some(Minimize::Hide(NONE))
        );
        let launcher_off = Windows {
            launcher: false,
            ..ALL
        };
        let restored = watch.observe(Some(false), NONE, launcher_off);
        assert_eq!(restored, Some(Minimize::Restore(NONE)));
        assert!(!NONE.any());
        assert!(ALL.any());
    }

    #[test]
    fn a_look_without_the_game_window_keeps_the_windows_hidden() {
        let mut watch = MinimizeWatch::new();
        watch.observe(Some(true), ALL, ALL);
        // Closed from the taskbar while minimized: the window is gone before the game watch
        // calls it closed. Nothing comes back over the desktop.
        assert_eq!(watch.observe(None, NONE, ALL), None);
        assert!(watch.minimized());
        // Without a minimize, a miss changes nothing either.
        let mut fresh = MinimizeWatch::new();
        assert_eq!(fresh.observe(None, ALL, ALL), None);
        assert!(!fresh.minimized());
    }

    #[test]
    fn a_window_shown_right_after_the_minimize_hides_and_comes_back_with_the_rest() {
        let mut watch = MinimizeWatch::new();
        let launcher = Windows {
            launcher: true,
            ..NONE
        };
        watch.observe(Some(true), launcher, ALL);
        // A hotkey's overlay landed after the hide.
        let overlay = Windows {
            overlay: true,
            ..NONE
        };
        assert_eq!(watch.also_hide(overlay), overlay);
        assert_eq!(
            watch.observe(Some(false), NONE, ALL),
            Some(Minimize::Restore(Windows {
                overlay: true,
                launcher: true,
                hud: false,
            }))
        );
        // Not minimized: nothing to hide.
        assert_eq!(watch.also_hide(ALL), NONE);
    }

    #[test]
    fn an_overlay_closed_while_minimized_stays_closed() {
        let mut watch = MinimizeWatch::new();
        watch.observe(Some(true), ALL, ALL);
        let closed = Windows {
            overlay: false,
            ..ALL
        };
        assert_eq!(
            watch.observe(Some(false), NONE, closed),
            Some(Minimize::Restore(closed))
        );
    }

    #[test]
    fn a_game_closed_while_minimized_forgets_the_windows() {
        let mut watch = MinimizeWatch::new();
        watch.observe(Some(true), ALL, ALL);
        watch.reset();
        assert!(!watch.minimized());
        // The next game starts restored: no restore of the old session's windows.
        assert_eq!(watch.observe(Some(false), NONE, ALL), None);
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
