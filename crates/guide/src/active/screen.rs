//! What to do with the prompt on screen: keep it, replace it, close it or bring it back.
//! Pure: the shell passes what the HUD shows.

use super::{ActiveGuide, Prompt, Queue};

/// The shell's pump state (`active_guide.rs`): the waiting prompts and the one on screen.
/// The decision ([`Pump::next`]) is made under the shell's lock; the HUD shows the pill
/// outside it, and [`Pump::shown`] then checks again, under the lock, that the prompt still
/// fits: a zone change that came in between must not leave the old zone's pill on screen.
#[derive(Debug, Default)]
pub struct Pump {
    pub queue: Queue,
    /// The prompt on screen (or covered for a moment) and its pill id.
    current: Option<(u64, Prompt)>,
}

impl Pump {
    pub fn current(&self) -> Option<&(u64, Prompt)> {
        self.current.as_ref()
    }

    /// Forgets the prompt on screen (the caller hides its pill).
    pub fn take_current(&mut self) -> Option<(u64, Prompt)> {
        self.current.take()
    }

    /// The player brought back the place's prompt ([`ActiveGuide::reopen`]): it goes first
    /// (replacing a waiting prompt about an older place) and shows as soon as the HUD is
    /// free; a prompt still held as current for it is forgotten, so it shows again.
    pub fn reopen(&mut self, now: u64, prompt: Prompt) {
        if self
            .current
            .as_ref()
            .is_some_and(|(_, p)| p.key == prompt.key)
        {
            self.current = None;
        }
        self.queue.push(now, prompt);
    }

    /// Closes the prompt `key` if it is the one on screen: its pill id, to hide.
    pub fn close(&mut self, key: &str) -> Option<u64> {
        self.queue.retain(|p| p.key != key);
        match &self.current {
            Some((id, p)) if p.key == key => {
                let id = *id;
                self.current = None;
                Some(id)
            }
            _ => None,
        }
    }

    /// The next step for the HUD. `on_screen`: the guide pill the HUD shows; `free`: a prompt
    /// may show now (the guide has its own window, so only the shell's "which character?"
    /// question holds it back). A prompt to show has its highlights refreshed (what is done
    /// may have changed since it was made).
    pub fn next(
        &mut self,
        guide: &ActiveGuide,
        on_screen: Option<u64>,
        free: bool,
        now: u64,
    ) -> Step {
        self.queue.retain(|p| guide.relevant(p));
        let relevant = self
            .current
            .as_ref()
            .is_some_and(|(_, p)| guide.relevant(p));
        if !relevant
            && self
                .current
                .as_ref()
                .is_some_and(|(id, _)| on_screen != Some(*id))
        {
            self.current = None;
        }
        let head_is_a_place = self.queue.head_is_a_place();
        let head = self.queue.peek(now).cloned();
        match step(
            self.current.as_ref(),
            relevant,
            head.as_ref(),
            head_is_a_place,
            on_screen,
            free,
        ) {
            Step::Close(id) => {
                self.current = None;
                Step::Close(id)
            }
            Step::Show(mut p) => {
                guide.refresh(&mut p);
                Step::Show(p)
            }
            other => other,
        }
    }

    /// The prompt on screen with its highlights recomputed (a tick in the Guide tab), when
    /// they changed: the shell updates the pill's content in place.
    pub fn refresh_current(&mut self, guide: &ActiveGuide) -> Option<(u64, Prompt)> {
        let (id, p) = self.current.as_mut()?;
        let before = p.highlights.clone();
        guide.refresh(p);
        (p.highlights != before).then(|| (*id, p.clone()))
    }

    /// The HUD showed `prompt` as pill `id`. `false` when the prompt no longer fits (the
    /// log moved on while the HUD drew it): the caller hides pill `id` at once and pumps
    /// again. Its cooldown starts here.
    pub fn shown(&mut self, guide: &mut ActiveGuide, id: u64, prompt: Prompt, now: u64) -> bool {
        if self.queue.peek(now).is_some_and(|p| p.key == prompt.key) {
            self.queue.pop(now);
        }
        if !guide.relevant(&prompt) {
            // Only forget it if it is the one we hold: a newer prompt another pump showed
            // meanwhile stays current, so the next pump brings it back.
            if self
                .current
                .as_ref()
                .is_some_and(|(_, p)| p.key == prompt.key)
            {
                self.current = None;
            }
            return false;
        }
        if self
            .current
            .as_ref()
            .is_none_or(|(_, p)| p.key != prompt.key)
        {
            guide.shown(&prompt, now);
        }
        self.current = Some((id, prompt));
        true
    }
}

/// What the shell's pump does with the prompt on screen (`active_guide.rs`).
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Nothing to show, or the prompt is already on screen.
    Idle,
    /// A prompt may not show yet (the shell said it is not `free`): look again soon.
    Wait,
    /// Close the pill `id` (its prompt is done); the HUD's hide brings the next one.
    Close(u64),
    /// Show this prompt (new, a replacement, or back after being covered).
    Show(Prompt),
}

/// The next step for the prompt on screen `current`, the queue's head and the HUD.
/// `on_screen`: the pill id the HUD shows; `free`: a prompt may show now; `relevant`: the
/// current prompt still asks for something.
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
            highlights: Vec::new(),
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
    fn a_held_back_prompt_comes_back_when_it_may_show() {
        let cur = (7, prompt("zone:a", true));
        // The character question is up: wait.
        assert_eq!(step(Some(&cur), true, None, false, None, false), Step::Wait);
        // It was answered (or the game started again): the same prompt shows again.
        assert_eq!(
            step(Some(&cur), true, None, false, None, true),
            Step::Show(cur.1.clone())
        );
        // Nothing current, nothing waiting.
        assert_eq!(step(None, false, None, false, None, true), Step::Idle);
    }
}
