//! Records waiting to be sent (`telemetry-queue.json` in the app data dir), and when to
//! try again after a failure. Records only enter the queue while the player has telemetry
//! on with the current terms; turning it off clears it at once.

use std::collections::VecDeque;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::record::Record;

/// Records kept while the backend can't be reached; past it the oldest go.
pub const MAX_QUEUED: usize = 2000;
/// Records per request (the backend refuses more).
pub const MAX_BATCH: usize = 200;
/// A batch goes out when this many records wait...
pub const SEND_AT: usize = 100;
/// ...or the oldest one has waited this long.
pub const SEND_AFTER: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub league: String,
    pub record: Record,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    items: VecDeque<Pending>,
}

impl Queue {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The records waiting, oldest first (for the player's own audit view).
    pub fn pending(&self) -> impl Iterator<Item = &Pending> {
        self.items.iter()
    }

    pub fn push(&mut self, league: &str, record: Record) {
        if self.items.len() >= MAX_QUEUED {
            self.items.pop_front();
        }
        self.items.push_back(Pending {
            league: league.to_owned(),
            record,
        });
    }

    /// Takes up to [`MAX_BATCH`] records of the oldest record's league out of the queue.
    pub fn take_batch(&mut self) -> Option<(String, Vec<Record>)> {
        let league = self.items.front()?.league.clone();
        let mut taken = Vec::new();
        let mut rest = VecDeque::with_capacity(self.items.len());
        for p in self.items.drain(..) {
            if p.league == league && taken.len() < MAX_BATCH {
                taken.push(p.record);
            } else {
                rest.push_back(p);
            }
        }
        self.items = rest;
        Some((league, taken))
    }

    /// Puts a batch that could not be sent back at the front, oldest first.
    pub fn put_back(&mut self, league: &str, records: Vec<Record>) {
        for record in records.into_iter().rev() {
            if self.items.len() >= MAX_QUEUED {
                break;
            }
            self.items.push_front(Pending {
                league: league.to_owned(),
                record,
            });
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Reads the file's JSON; an invalid file starts over empty.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }
}

/// Wait before the next try: 1 minute, doubling per failure in a row, at most 1 hour, or
/// what the backend asked for (`Retry-After`), whichever is longer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Backoff {
    failures: u32,
}

impl Backoff {
    pub fn failed(&mut self, retry_after: Option<Duration>) -> Duration {
        self.failures = self.failures.saturating_add(1);
        let exp = Duration::from_secs(60u64.saturating_mul(1 << (self.failures - 1).min(6)))
            .min(Duration::from_secs(3600));
        retry_after.map_or(exp, |r| r.max(exp).min(Duration::from_secs(24 * 3600)))
    }

    pub fn succeeded(&mut self) {
        self.failures = 0;
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{ItemObservation, ObsRarity};

    fn rec(level: u32) -> Record {
        Record::Check(ItemObservation {
            item_class: "Rings".into(),
            base: None,
            item_level: level,
            rarity: ObsRarity::Magic,
            mods: vec![],
        })
    }

    #[test]
    fn batches_by_league_and_put_back() {
        let mut q = Queue::default();
        q.push("A", rec(1));
        q.push("B", rec(2));
        q.push("A", rec(3));
        let (league, batch) = q.take_batch().unwrap();
        assert_eq!(league, "A");
        assert_eq!(batch, vec![rec(1), rec(3)]);
        assert_eq!(q.len(), 1);
        q.put_back(&league, batch);
        assert_eq!(q.len(), 3);
        assert_eq!(q.take_batch().unwrap().1, vec![rec(1), rec(3)]);
        assert_eq!(q.take_batch().unwrap(), ("B".into(), vec![rec(2)]));
        assert_eq!(q.take_batch(), None);
    }

    #[test]
    fn capped_and_batch_sized() {
        let mut q = Queue::default();
        for i in 0..(MAX_QUEUED + 10) as u32 {
            q.push("A", rec(i));
        }
        assert_eq!(q.len(), MAX_QUEUED);
        assert_eq!(q.take_batch().unwrap().1.len(), MAX_BATCH);
        let back = Queue::from_json(&serde_json::to_string(&q).unwrap());
        assert_eq!(back, q);
        assert!(Queue::from_json("{bad").is_empty());
    }

    #[test]
    fn backoff_grows_and_resets() {
        let mut b = Backoff::default();
        assert_eq!(b.failed(None), Duration::from_secs(60));
        assert_eq!(b.failed(None), Duration::from_secs(120));
        for _ in 0..10 {
            b.failed(None);
        }
        assert_eq!(b.failed(None), Duration::from_secs(3600));
        assert_eq!(
            b.failed(Some(Duration::from_secs(7200))),
            Duration::from_secs(7200)
        );
        b.succeeded();
        assert_eq!(
            b.failed(Some(Duration::from_secs(5))),
            Duration::from_secs(60)
        );
    }
}
