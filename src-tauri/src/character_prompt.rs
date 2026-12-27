//! The in-game "which character?" question (change `auto-reconfirm-character`).
//!
//! After a login the log never names the character picked. `log_watcher::Identity`
//! re-confirms the character played before when the login's first zone is its last zone
//! (and no other known character's); when it cannot, it asks (`Progress::ask`), and this
//! module shows the question in the mini HUD (`hud::pick`): the player's own characters of
//! the league (saved profiles; never another player's name), most recently played first,
//! "another / new character" (the overlay's picker) and ✕.
//!
//! The question has a window of its own (change `independent-overlay-windows`): it shows
//! while the game is on screen, whatever else is open (the overlay, the F2 badge, the
//! inventory icons, a toast, the guide window), and opening or closing those never hides it.
//! The guide's prompts wait for its answer only because they would show the wrong
//! character's marks, never for room on the screen. It closes when the log proves a character,
//! when the player picks anywhere, chooses nobody or dismisses it (✕: not again until the
//! next login), and on a new login. The HUD is not focusable: a click never takes the focus
//! from the game. Nothing is sent to the game; no name is logged.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::State;
use crate::hud::{self, PickChoice, PickPrompt};

/// Most characters listed.
const MAX_CHOICES: usize = 6;
/// While the question is wanted but its window could not show (the HUD not ready yet), look
/// again this often.
const RETRY: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct CharacterPrompt {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// The login (`Progress::switches`) the player dismissed the question for.
    dismissed: Option<u32>,
    retrying: bool,
}

impl CharacterPrompt {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn init(app: &AppHandle) {
    app.manage(CharacterPrompt::default());
}

/// The login the question is wanted for and the character its first zone points at, when
/// the log asks and the player did not dismiss it for this login.
fn wanted(app: &AppHandle) -> Option<(u32, Option<String>)> {
    let state = app.try_state::<Arc<State>>()?;
    let crate::game_log::LogStatus::Watching(snapshot) = state.game_log.status() else {
        return None;
    };
    let p = snapshot.progress;
    if !p.ask || !p.unsure {
        return None;
    }
    // A profile still active (the same login read again after a restart keeps the player's
    // character, `ProfileStore::follow_log`): nothing to ask, as the strip says.
    if state.gear.active_name().is_some() {
        return None;
    }
    let prompt = app.try_state::<CharacterPrompt>()?;
    if prompt.lock().dismissed == Some(p.switches) {
        return None;
    }
    Some((p.switches, p.suggestion))
}

/// The log asks which character plays and the player did not dismiss it: the active
/// guide's prompts wait (they would show the wrong character's marks, and the question
/// would replace them a moment later).
pub fn pending(app: &AppHandle) -> bool {
    wanted(app).is_some()
}

/// The question's choices: the league's characters, most recently played first, at most
/// [`MAX_CHOICES`] (the one the zone points at is always in).
pub fn choices(
    mut roster: Vec<(String, String, Option<u32>, u64)>,
    here: Option<&str>,
) -> Vec<PickChoice> {
    roster.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.0.cmp(&b.0)));
    if let Some(here) = here
        && let Some(i) = roster.iter().position(|c| c.0 == here)
        && i >= MAX_CHOICES
    {
        let c = roster.remove(i);
        roster.insert(MAX_CHOICES - 1, c);
    }
    roster
        .into_iter()
        .take(MAX_CHOICES)
        .map(|(name, class, level, _)| PickChoice {
            here: Some(name.as_str()) == here,
            name,
            class,
            level,
        })
        .collect()
}

/// Looks again off the caller's stack (the log and the HUD may hold their locks).
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        pump(&app);
    });
}

/// Shows or hides the question as the log and the game allow. `true` while it is on the
/// HUD (the active guide's prompts wait for the answer).
pub fn pump(app: &AppHandle) -> bool {
    let showing = hud::shows(app, hud::Showing::Pick);
    let Some((login, here)) = wanted(app) else {
        if showing {
            hud::hide_pick(app);
        }
        return false;
    };
    let on_screen = crate::lifecycle::shown(app);
    // The overlay has its own picker: one question at a time, and never on top of the
    // overlay taking its clicks (change `independent-overlay-windows`).
    let overlay = hud::overlay_open(app);
    if showing {
        if !on_screen || !domain::hud_windows::HudWindow::Pick.may_show(overlay) {
            hud::hide_pick(app);
            retry(app);
            return false;
        }
        return true;
    }
    if !on_screen {
        // The game's start or restore brings it back (`lifecycle` frees the HUD).
        return false;
    }
    if !domain::hud_windows::HudWindow::Pick.may_show(overlay) {
        // Back when the overlay closes.
        retry(app);
        return false;
    }
    let Some(state) = app.try_state::<Arc<State>>() else {
        return false;
    };
    let prompt = PickPrompt {
        id: u64::from(login),
        choices: choices(state.gear.recent_roster(), here.as_deref()),
    };
    let already = hud::asks(app, prompt.id);
    if hud::pick(app, prompt) {
        if !already {
            log::info!("character: asked in game which character plays");
        }
        true
    } else {
        retry(app);
        false
    }
}

/// Looks again in a moment (at most one retry waits).
fn retry(app: &AppHandle) {
    let Some(prompt) = app.try_state::<CharacterPrompt>() else {
        return;
    };
    {
        let mut inner = prompt.lock();
        if inner.retrying {
            return;
        }
        inner.retrying = true;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(RETRY)).await;
        if let Some(prompt) = app.try_state::<CharacterPrompt>() {
            prompt.lock().retrying = false;
        }
        pump(&app);
    });
}

/// ✕ on the question `id` (the login it asked about): it closes and stays away until the
/// next login.
#[tauri::command]
pub fn hud_pick_dismiss(app: AppHandle, id: u64) {
    if let (Ok(login), Some(prompt)) = (u32::try_from(id), app.try_state::<CharacterPrompt>()) {
        prompt.lock().dismissed = Some(login);
    }
    hud::hide_pick(&app);
}

/// "Another / new character" on the question: the overlay opens on the character picker
/// (without taking the focus from the game), and the question stays away for this login.
#[tauri::command]
pub fn hud_pick_other(app: AppHandle, id: u64) {
    hud_pick_dismiss(app.clone(), id);
    crate::open_character_picker(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, at: u64) -> (String, String, Option<u32>, u64) {
        (name.into(), "Monk".into(), Some(10), at)
    }

    #[test]
    fn most_recent_first_and_the_zone_match_marked_and_kept() {
        let roster = (0..9)
            .map(|i| c(&format!("Char_{i}"), i))
            .collect::<Vec<_>>();
        let picked = choices(roster.clone(), Some("Char_0"));
        let names: Vec<&str> = picked.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["Char_8", "Char_7", "Char_6", "Char_5", "Char_4", "Char_0"]
        );
        assert!(picked[5].here);
        assert_eq!(picked.iter().filter(|p| p.here).count(), 1);
        let picked = choices(roster, None);
        assert_eq!(picked.len(), MAX_CHOICES);
        assert!(picked.iter().all(|p| !p.here));
    }
}
