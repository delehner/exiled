//! Usage and gameplay events waiting to be sent (`telemetry-events.json` in the app data
//! dir), the batch they travel in, and the random per-character ids (change
//! `usage-telemetry`). Events only enter the queue with the consent of their own type
//! ([`crate::Collector::track`]); turning telemetry off clears it at once.

use std::collections::VecDeque;

use domain::{EventRecord, TelemetryDataType};
use serde::{Deserialize, Serialize};

/// Payload schema of the events endpoint (`POST /v1/events`); the backend refuses others.
pub const SCHEMA_VERSION: u32 = 2;
/// Events kept while the backend can't be reached; past it the oldest go.
pub const MAX_QUEUED: usize = 1000;
/// Events per request (the backend refuses more).
pub const MAX_BATCH: usize = 100;
/// A batch goes out when this many events wait (or the oldest waited
/// [`crate::queue::SEND_AFTER`]).
pub const SEND_AT: usize = 50;
/// Events the "Ver dados enviados" view shows at most.
pub const AUDIT_LINES: usize = 50;
/// Characters kept in the local id registry.
pub const MAX_CHARACTERS: usize = 64;

/// What the app posts to `/v1/events`: events with the consent they were collected under.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventBatch {
    pub schema: u32,
    pub terms_version: u32,
    pub data_types: Vec<TelemetryDataType>,
    pub install_id: String,
    pub app_version: String,
    pub events: Vec<EventRecord>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventQueue {
    items: VecDeque<EventRecord>,
    /// The last events queued, for the player's own audit; sent or not, they are only
    /// here and never leave the machine twice.
    recent: VecDeque<EventRecord>,
}

impl EventQueue {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn push(&mut self, event: EventRecord) {
        if self.items.len() >= MAX_QUEUED {
            self.items.pop_front();
        }
        if self.recent.len() >= AUDIT_LINES {
            self.recent.pop_front();
        }
        self.recent.push_back(event.clone());
        self.items.push_back(event);
    }

    /// Takes up to [`MAX_BATCH`] events out of the queue, oldest first.
    pub fn take_batch(&mut self) -> Vec<EventRecord> {
        let n = self.items.len().min(MAX_BATCH);
        self.items.drain(..n).collect()
    }

    /// Puts a batch that could not be sent back at the front, oldest first.
    pub fn put_back(&mut self, events: Vec<EventRecord>) {
        for event in events.into_iter().rev() {
            if self.items.len() >= MAX_QUEUED {
                break;
            }
            self.items.push_front(event);
        }
    }

    /// The last events queued, oldest first (at most [`AUDIT_LINES`]).
    pub fn recent(&self) -> impl Iterator<Item = &EventRecord> {
        self.recent.iter()
    }

    /// Drops everything: the queue and the audit list.
    pub fn clear(&mut self) {
        self.items.clear();
        self.recent.clear();
    }

    /// Reads the file's JSON; an invalid file (or events that no longer pass the
    /// allowlist) starts over empty.
    pub fn from_json(json: &str) -> Self {
        let mut q: Self = serde_json::from_str(json).unwrap_or_default();
        q.items.retain(|e| e.validate().is_ok());
        q.recent.retain(|e| e.validate().is_ok());
        q
    }
}

/// A new random UUID (version 4, lowercase): 122 random bits from the OS.
pub fn new_uuid() -> Result<String, String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| format!("no randomness from the OS: {e}"))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

/// The random id of each character the log named, kept on this machine
/// (`telemetry-characters.json`) so one character keeps one id across sessions. The name
/// is only the local lookup key; it is never in an event, a batch or a log line. Dropped
/// with the deletion request.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Characters {
    entries: Vec<(String, String)>,
}

impl Characters {
    /// The id of `name` (made on first sight). Case does not matter.
    pub fn uuid_for(&mut self, name: &str) -> Result<String, String> {
        let key = name.trim().to_lowercase();
        if key.is_empty() {
            return Err("no character name".into());
        }
        if let Some((_, id)) = self.entries.iter().find(|(k, _)| *k == key) {
            return Ok(id.clone());
        }
        let id = new_uuid()?;
        if self.entries.len() >= MAX_CHARACTERS {
            self.entries.remove(0);
        }
        self.entries.push((key, id.clone()));
        Ok(id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn from_json(json: &str) -> Self {
        let mut c: Self = serde_json::from_str(json).unwrap_or_default();
        c.entries
            .retain(|(_, id)| domain::telemetry::events::valid_uuid(id));
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::telemetry::events::{AppView, TelemetryEvent, valid_uuid};

    fn ev(n: u32) -> EventRecord {
        EventRecord {
            at: u64::from(n),
            weight: 1,
            character: None,
            event: TelemetryEvent::ViewTime {
                view: AppView::Price,
                secs: n,
            },
        }
    }

    #[test]
    fn batches_cap_and_put_back() {
        let mut q = EventQueue::default();
        for i in 0..(MAX_QUEUED + 5) as u32 {
            q.push(ev(i));
        }
        assert_eq!(q.len(), MAX_QUEUED);
        let batch = q.take_batch();
        assert_eq!(batch.len(), MAX_BATCH);
        assert_eq!(batch[0].at, 5, "the oldest went when the cap was hit");
        q.put_back(batch.clone());
        assert_eq!(q.len(), MAX_QUEUED);
        assert_eq!(q.take_batch(), batch);
    }

    #[test]
    fn audit_list_keeps_the_last_events_and_clears_with_the_queue() {
        let mut q = EventQueue::default();
        for i in 1..=(AUDIT_LINES as u32 + 3) {
            q.push(ev(i));
        }
        let recent: Vec<_> = q.recent().collect();
        assert_eq!(recent.len(), AUDIT_LINES);
        assert_eq!(recent.last().unwrap().at, AUDIT_LINES as u64 + 3);
        // Sending takes events out of the queue, not out of the audit list.
        q.take_batch();
        assert_eq!(q.recent().count(), AUDIT_LINES);
        q.clear();
        assert_eq!(q.recent().count(), 0);
        assert!(q.is_empty());
    }

    #[test]
    fn a_file_with_text_events_is_not_trusted() {
        let mut q = EventQueue::default();
        q.push(ev(1));
        let ok = serde_json::to_string(&q).unwrap();
        assert_eq!(EventQueue::from_json(&ok).len(), 1);
        let bad = ok.replace("\"view\":\"price\"", "\"view\":\"C:\\\\Users\\\\x\"");
        assert!(EventQueue::from_json(&bad).is_empty());
        assert!(EventQueue::from_json("{nope").is_empty());
        // Out of range values fail the validation too.
        let range = ok.replace("\"secs\":1", "\"secs\":4000000000");
        assert!(EventQueue::from_json(&range).is_empty());
    }

    #[test]
    fn uuids_are_random_v4_and_stable_per_character() {
        let a = new_uuid().unwrap();
        assert!(valid_uuid(&a));
        assert_ne!(a, new_uuid().unwrap());
        let mut c = Characters::default();
        let id = c.uuid_for("Test_Char").unwrap();
        assert!(valid_uuid(&id));
        assert_eq!(c.uuid_for("  test_char ").unwrap(), id);
        assert_ne!(c.uuid_for("Other").unwrap(), id);
        assert!(c.uuid_for("  ").is_err());
        // Reading the file back keeps the ids.
        let again = Characters::from_json(&serde_json::to_string(&c).unwrap());
        assert_eq!(again, c);
        let mut again = again;
        assert_eq!(again.uuid_for("test_char").unwrap(), id);
    }

    #[test]
    fn the_registry_is_capped() {
        let mut c = Characters::default();
        for i in 0..(MAX_CHARACTERS + 5) {
            c.uuid_for(&format!("char{i}")).unwrap();
        }
        assert_eq!(c.len(), MAX_CHARACTERS);
    }
}
