//! Opt-in crafting telemetry for exiled (issue #68; Denilson's rule in CLAUDE.md and
//! `docs/architecture.md`, section 9). Pure Rust, no Tauri: the shell
//! (`src-tauri/src/telemetry.rs`) stores the files and runs the upload loop.
//!
//! - **Consent first.** Records are queued only while `domain::TelemetryConsent::allows`
//!   says so (off by default, the current terms accepted). Turning it off clears the
//!   queue ([`Collector::turn_off`]).
//! - **Nothing extra from the game.** Collection rides on the price checks the player
//!   already makes ([`Collector::on_check`] gets the parsed item of each F2): no clipboard
//!   read, game input or trade request of its own.
//! - **Parsed fields only** ([`record`]): class, base, item level, rarity, mod keys,
//!   affix, tier, fractured; never item names, mod values, account, character, clipboard
//!   text or `Client.txt` data.
//! - **Crafts** come from two checks of the same item in a row ([`craft`]).
//! - **Local learning always, server aggregates only with telemetry on** ([`local`],
//!   [`weights::origin_for`]).
//! - **Batched, retried, never blocking** ([`queue`], [`client`]): the shell sends from a
//!   background task; a failure puts the batch back and waits ([`queue::Backoff`]).

pub mod client;
pub mod craft;
pub mod local;
pub mod queue;
pub mod record;
#[cfg(test)]
mod test_server;
pub mod weights;

use domain::{TelemetryConsent, TelemetryDataType};
use item_parser::Item;

pub use client::{Client, Fetched, SendError};
pub use craft::{Change, Detector, Inference, Outcome, RuleInference};
pub use local::LocalStore;
pub use queue::{Backoff, Queue};
pub use record::{Batch, Record};
pub use weights::{WeightsFile, league_slug, origin_for};

/// Collection state: the craft detector (memory only), the local counts and the queue.
#[derive(Debug, Default)]
pub struct Collector {
    detector: Detector,
    pub local: LocalStore,
    pub queue: Queue,
}

impl Collector {
    pub fn new(local: LocalStore, queue: Queue) -> Self {
        Self {
            detector: Detector::default(),
            local,
            queue,
        }
    }

    /// A price check: learns locally from it and, with telemetry allowed, queues its
    /// records. Returns how many records were queued.
    pub fn on_check(
        &mut self,
        item: &Item,
        league: Option<&str>,
        consent: &TelemetryConsent,
    ) -> usize {
        let Some(league) = league.map(str::trim).filter(|l| !l.is_empty()) else {
            return 0;
        };
        let Some(checked) = craft::Checked::from_item(item) else {
            return 0;
        };
        let obs = checked.obs.clone();
        let craft = match self.detector.on_check(checked) {
            Outcome::Duplicate => return 0,
            Outcome::New(craft) => craft,
        };
        self.local.add_check(league, &obs);
        if let Some(c) = &craft {
            self.local.add_craft(league, c);
        }
        if !consent.allows(TelemetryDataType::CraftingOutcomes) || !record::valid_name(league) {
            return 0;
        }
        self.queue.push(league, Record::Check(obs));
        let mut queued = 1;
        if let Some(c) = craft {
            self.queue.push(league, Record::Craft(c));
            queued += 1;
        }
        queued
    }

    /// The next batch to send, taken out of the queue; `None` when the queue is empty or
    /// telemetry is not allowed now (then nothing leaves).
    pub fn next_batch(&mut self, consent: &TelemetryConsent, app_version: &str) -> Option<Batch> {
        if !consent.allows(TelemetryDataType::CraftingOutcomes) {
            return None;
        }
        let install_id = consent.install_id.clone()?;
        let (league, records) = self.queue.take_batch()?;
        Some(Batch {
            schema: record::SCHEMA_VERSION,
            terms_version: consent.accepted_version?,
            data_types: consent.data_types.clone(),
            install_id,
            app_version: app_version.to_owned(),
            league,
            records,
        })
    }

    /// Explains crafts with `inference` from now on ([`Detector::set_inference`]).
    pub fn set_inference(&mut self, inference: Box<dyn craft::Inference>) {
        self.detector.set_inference(inference);
    }

    /// Telemetry turned off: unsent records are dropped at once and the last check is
    /// forgotten. Local counts stay (they never leave the machine).
    pub fn turn_off(&mut self) {
        self.queue.clear();
        self.detector.reset();
    }
}

/// A new random installation id: 128 bits from the OS, as 32 hex digits. Tied to nothing
/// else on the machine.
pub fn new_install_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("no randomness from the OS: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// `true` for an id made by [`new_install_id`] (the backend checks the same).
pub fn valid_install_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Now in RFC 3339, UTC, seconds (for `TelemetryConsent::accepted_at`).
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    rfc3339(secs)
}

fn rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 75\n--------\n+52 to maximum Life\n";
    const AFTER: &str = "Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 75\n--------\n+52 to maximum Life\n+31% to Cold Resistance\n";

    fn item(t: &str) -> Item {
        item_parser::parse(t).unwrap()
    }

    #[test]
    fn off_by_default_only_local_learning() {
        let mut c = Collector::default();
        let off = TelemetryConsent::default();
        assert_eq!(c.on_check(&item(BEFORE), Some("Standard"), &off), 0);
        assert_eq!(c.on_check(&item(AFTER), Some("Standard"), &off), 0);
        assert!(c.queue.is_empty());
        assert_eq!(c.next_batch(&off, "0.3.0"), None);
        // Learned here anyway.
        assert_eq!(
            c.local
                .craft_counts("Standard")
                .get("+#% to Cold Resistance"),
            Some(&1)
        );
    }

    #[test]
    fn enabled_without_accepting_the_terms_sends_nothing() {
        let mut c = Collector::default();
        let toggled = TelemetryConsent {
            enabled: true,
            install_id: Some("0123456789abcdef0123456789abcdef".into()),
            ..TelemetryConsent::default()
        };
        assert_eq!(c.on_check(&item(BEFORE), Some("Standard"), &toggled), 0);
        assert_eq!(c.next_batch(&toggled, "0.3.0"), None);
    }

    #[test]
    fn accepted_terms_queue_checks_and_crafts_then_turning_off_drops_them() {
        let mut c = Collector::default();
        let on = TelemetryConsent::accept(now_rfc3339(), new_install_id().unwrap());
        assert_eq!(c.on_check(&item(BEFORE), Some("Standard"), &on), 1);
        assert_eq!(c.on_check(&item(AFTER), Some("Standard"), &on), 2);
        // Same item again: nothing new.
        assert_eq!(c.on_check(&item(AFTER), Some("Standard"), &on), 0);
        // No league known yet: nothing.
        assert_eq!(c.on_check(&item(BEFORE), None, &on), 0);
        let batch = c.next_batch(&on, "0.3.0").unwrap();
        assert_eq!(batch.records.len(), 3);
        assert_eq!(batch.terms_version, domain::telemetry::TERMS_VERSION);
        assert!(matches!(batch.records[2], Record::Craft(_)));
        let json = serde_json::to_string(&batch).unwrap();
        assert!(!json.contains("Doom Loop"));
        c.queue.put_back(&batch.league, batch.records);
        c.turn_off();
        assert!(c.queue.is_empty());
    }

    #[test]
    fn install_ids_are_random_hex() {
        let a = new_install_id().unwrap();
        let b = new_install_id().unwrap();
        assert!(valid_install_id(&a));
        assert_ne!(a, b);
        assert!(!valid_install_id("ABC"));
    }

    #[test]
    fn rfc3339_dates() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_765_411_200), "2025-12-11T00:00:00Z");
        assert_eq!(rfc3339(951_782_400 + 3661), "2000-02-29T01:01:01Z");
    }
}
