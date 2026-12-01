//! What to do with the prompt on screen: keep it, replace it, close it or bring it back.
//! Pure: the shell passes what the HUD shows.

use super::Prompt;

/// What the shell's pump does with the prompt on screen (`active_guide.rs`).
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Nothing to show, or the prompt is already on screen.
    Idle,
    /// The HUD is busy (badge, toast, icons, calibration, the overlay): look again soon.
    Wait,
    /// Close the pill `id` (its prompt is done); the HUD's hide brings the next one.
    Close(u64),
    /// Show this prompt (new, a replacement, or back after being covered).
    Show(Prompt),
}

/// The next step for the prompt on screen `current`, the queue's head and the HUD.
/// `on_screen`: the pill id the HUD shows; `free`: the HUD shows nothing and the overlay is
/// closed; `relevant`: the current prompt still asks for something.
pub fn step(
    current: Option<&(u64, Prompt)>,
    relevant: bool,
    head: Option<&Prompt>,
    head_is_a_place: bool,
    on_screen: Option<u64>,
    free: bool,
) -> Step {
    match current {
        Some((id, _)) if !relevant => {
            if on_screen == Some(*id) {
                Step::Close(*id)
            } else {
                // Not on screen: just forget it, then go on with the queue.
                head.map_or(Step::Idle, |h| {
                    if free {
                        Step::Show(h.clone())
                    } else {
                        Step::Wait
                    }
                })
            }
        }
        Some((id, prompt)) => {
            let replace = head.filter(|_| head_is_a_place);
            if on_screen == Some(*id) {
                // On screen: only a new place replaces it; reminders wait behind it.
                return replace.map_or(Step::Idle, |h| Step::Show(h.clone()));
            }
            if !free {
                return Step::Wait;
            }
            Step::Show(replace.unwrap_or(prompt).clone())
        }
        None => match head {
            None => Step::Idle,
            Some(_) if !free => Step::Wait,
            Some(h) => Step::Show(h.clone()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::active::Body;

    fn prompt(key: &str, place: bool) -> crate::active::Prompt {
        crate::active::Prompt {
            key: key.into(),
            category: crate::active::Category::Zone,
            guide: true,
            body: if place {
                Body::Town {
                    area: key.into(),
                    next: None,
                }
            } else {
                Body::Passives { points: 1 }
            },
        }
    }

    #[test]
    fn a_prompt_on_screen_stays_and_reminders_wait_behind_it() {
        let cur = (7, prompt("zone:a", true));
        let reminder = prompt("passives", false);
        // Nothing new: nothing happens (no re-fit, no move).
        assert_eq!(
            step(Some(&cur), true, None, false, Some(7), false),
            Step::Idle
        );
        // A reminder waits behind it.
        assert_eq!(
            step(Some(&cur), true, Some(&reminder), false, Some(7), false),
            Step::Idle
        );
    }

    #[test]
    fn a_new_place_replaces_the_prompt_on_screen() {
        let cur = (7, prompt("zone:a", true));
        let next = prompt("zone:b", true);
        assert_eq!(
            step(Some(&cur), true, Some(&next), true, Some(7), false),
            Step::Show(next)
        );
    }

    #[test]
    fn a_prompt_the_log_resolved_closes_itself() {
        let cur = (7, prompt("zone:a", true));
        assert_eq!(
            step(Some(&cur), false, None, false, Some(7), false),
            Step::Close(7)
        );
    }

    #[test]
    fn a_covered_prompt_comes_back_when_the_hud_is_free() {
        let cur = (7, prompt("zone:a", true));
        // The F2 badge is up: wait.
        assert_eq!(step(Some(&cur), true, None, false, None, false), Step::Wait);
        // The badge went (or the game started again): the same prompt shows again.
        assert_eq!(
            step(Some(&cur), true, None, false, None, true),
            Step::Show(cur.1.clone())
        );
        // Nothing current, nothing waiting.
        assert_eq!(step(None, false, None, false, None, true), Step::Idle);
    }
}
