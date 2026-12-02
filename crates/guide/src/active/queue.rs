//! The prompts waiting for the mini HUD: at most one is visible, a few wait.

use std::collections::VecDeque;

use super::{Body, Category, Prompt};

/// How many prompts may wait behind the visible one.
pub const MAX_WAITING: usize = 3;
/// A prompt about a place that waited this long (the HUD was busy with a price badge) is
/// dropped: the player has moved on. Reminders wait as long as they are relevant (the shell
/// drops the ones the log resolved, [`Queue::retain`]).
pub const STALE_SECS: u64 = 30;

/// Prompts in the order they came, with when they came.
#[derive(Debug, Default)]
pub struct Queue {
    items: VecDeque<(u64, Prompt)>,
}

fn about_the_place(p: &Prompt) -> bool {
    matches!(
        p.body,
        Body::Zone { .. } | Body::Town { .. } | Body::Map { .. } | Body::Content { .. }
    )
}

fn stale(p: &Prompt, at: u64, now: u64) -> bool {
    about_the_place(p) && now.saturating_sub(at) > STALE_SECS
}

impl Queue {
    /// Keeps only the prompts `keep` accepts (the ones still relevant).
    pub fn retain(&mut self, mut keep: impl FnMut(&Prompt) -> bool) {
        self.items.retain(|(_, p)| keep(p));
    }

    /// Whether the next prompt is about a place (it replaces a shown one).
    pub fn head_is_a_place(&self) -> bool {
        self.items.front().is_some_and(|(_, p)| about_the_place(p))
    }

    /// Adds a prompt. A prompt about where the player is replaces the waiting ones about
    /// an older place (they moved on) and goes first: the pill shows the zone the player is
    /// in, and reminders wait behind it. The same key replaces the older copy; beyond
    /// [`MAX_WAITING`] the oldest goes, reminders first.
    pub fn push(&mut self, now: u64, prompt: Prompt) {
        self.items.retain(|(_, p)| p.key != prompt.key);
        if about_the_place(&prompt) {
            self.items.retain(|(_, p)| !about_the_place(p));
            self.items.push_front((now, prompt));
        } else {
            self.items.push_back((now, prompt));
        }
        while self.items.len() > MAX_WAITING {
            let victim = self
                .items
                .iter()
                .position(|(_, p)| p.category == Category::Reminder)
                .unwrap_or(0);
            self.items.remove(victim);
        }
    }

    /// The next prompt to show, without taking it (stale ones are dropped first): it stays
    /// at the head until [`Queue::pop`] confirms the HUD showed it.
    pub fn peek(&mut self, now: u64) -> Option<&Prompt> {
        while self.items.front().is_some_and(|(at, p)| stale(p, *at, now)) {
            self.items.pop_front();
        }
        self.items.front().map(|(_, p)| p)
    }

    /// Takes the next prompt to show, skipping stale ones.
    pub fn pop(&mut self, now: u64) -> Option<Prompt> {
        while let Some((at, p)) = self.items.pop_front() {
            if !stale(&p, at, now) {
                return Some(p);
            }
        }
        None
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}
