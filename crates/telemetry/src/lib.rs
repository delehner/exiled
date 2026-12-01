//! Opt-in telemetry for exiled (issue #68; Denilson's rule in CLAUDE.md and
//! `docs/architecture.md`, section 9). Pure Rust, no Tauri: the shell
//! (`src-tauri/src/telemetry.rs`) stores the files and runs the upload loop.
//!
//! - **Consent first, per type.** Records and events are queued only while
//!   `domain::TelemetryConsent::allows` says so for their own data type (off by default,
//!   the current terms accepted, that type's toggle on). Turning it off clears the queues
//!   ([`Collector::turn_off`]).
//! - **Usage and gameplay events** ([`events`], [`gameplay`], [`usage`]): enums and numbers
//!   only (`domain::telemetry::events`), batched to `POST /v1/events`, sampled when
//!   frequent, with a local audit list of what was queued. A character is a random UUID
//!   kept locally, never its name.
//! - **Nothing extra from the game.** Collection rides on the price checks the player
//!   already makes ([`Collector::on_check`] gets the parsed item of each F2): no clipboard
//!   read, game input or trade request of its own.
//! - **Parsed fields only** ([`record`]): class, base, item level, rarity, mod keys,
//!   affix, tier, fractured; never item names, mod values, account, character names, chat,
//!   clipboard text or player names.
//! - **Crafts** come from two checks of the same item in a row ([`craft`]).
//! - **Local learning always, server aggregates only with telemetry on** ([`local`],
//!   [`weights::origin_for`]).
//! - **Batched, retried, never blocking** ([`queue`], [`client`]): the shell sends from a
//!   background task; a failure puts the batch back and waits ([`queue::Backoff`]).

pub mod client;
pub mod craft;
pub mod events;
pub mod gameplay;
pub mod local;
pub mod queue;
pub mod record;
#[cfg(test)]
mod test_server;
pub mod usage;
pub mod weights;

use domain::telemetry::events::TelemetryEvent;
use domain::{EventRecord, TelemetryConsent, TelemetryDataType};
use item_parser::Item;

pub use client::{Client, Fetched, SendError};
pub use craft::{Change, Detector, Inference, Outcome, RuleInference};
pub use events::{Characters, EventBatch, EventQueue};
pub use gameplay::{GameplayTracker, Observed};
pub use local::LocalStore;
pub use queue::{Backoff, Queue};
pub use record::{Batch, Record};
pub use usage::ViewClock;
pub use weights::{WeightsFile, league_slug, origin_for};

/// Collection state: the craft detector (memory only), the local counts and the queues.
#[derive(Debug, Default)]
pub struct Collector {
    detector: Detector,
    pub local: LocalStore,
    pub queue: Queue,
    /// Usage and gameplay events waiting to be sent, and the audit list.
    pub events: EventQueue,
    /// The random id of each character the log named (local only).
    pub characters: Characters,
    sampler: domain::telemetry::events::Sampler,
    gameplay: GameplayTracker,
    views: ViewClock,
}

impl Collector {
    pub fn new(local: LocalStore, queue: Queue) -> Self {
        Self {
            local,
            queue,
            ..Self::default()
        }
    }

    /// Loads the event queue and the character ids saved on disk.
    pub fn with_events(mut self, events: EventQueue, characters: Characters) -> Self {
        self.events = events;
        self.characters = characters;
        self
    }

    /// Queues one event when the player consented to its data type. `character` is the
    /// random id, only for gameplay events. Returns whether it was queued. With no consent
    /// nothing is kept, not even in the audit list.
    pub fn track(
        &mut self,
        now: u64,
        event: TelemetryEvent,
        character: Option<String>,
        consent: &TelemetryConsent,
    ) -> bool {
        if !consent.allows(event.data_type()) {
            return false;
        }
        let Some(weight) = self.sampler.weight(&event) else {
            return false;
        };
        let record = EventRecord {
            at: now,
            weight,
            character,
            event,
        };
        if record.validate().is_err() {
            return false;
        }
        self.events.push(record);
        true
    }

    /// The overlay opened `view`: the time in the previous view and the opening, as usage
    /// events. Nothing is tracked, not even the clock, without the usage consent.
    pub fn on_view(
        &mut self,
        now: u64,
        view: domain::telemetry::events::AppView,
        consent: &TelemetryConsent,
    ) -> usize {
        if !consent.allows(TelemetryDataType::AppUsage) {
            self.views.reset();
            return 0;
        }
        let events = self.views.opened(now, view);
        events
            .into_iter()
            .filter(|e| self.track(now, *e, None, consent))
            .count()
    }

    /// The overlay was hidden (`false`) or shown (`true`) again.
    pub fn on_visibility(&mut self, now: u64, visible: bool, consent: &TelemetryConsent) {
        if !consent.allows(TelemetryDataType::AppUsage) {
            self.views.reset();
            return;
        }
        if visible {
            self.views.shown(now);
        } else {
            for e in self.views.hidden(now) {
                self.track(now, e, None, consent);
            }
        }
    }

    /// The log watcher reported `obs`: the gameplay events it implies, queued with the
    /// gameplay consent only. Without it the tracker keeps nothing and no character id is
    /// made.
    pub fn on_log(&mut self, now: u64, obs: &Observed<'_>, consent: &TelemetryConsent) -> usize {
        if !consent.allows(TelemetryDataType::Gameplay) {
            self.gameplay.reset();
            return 0;
        }
        let out = self.gameplay.observe(now, obs, &mut self.characters);
        self.queue_gameplay(now, out, consent)
    }

    /// A death of the playing character (the parser does not report it yet).
    pub fn on_death(&mut self, consent: &TelemetryConsent) {
        if consent.allows(TelemetryDataType::Gameplay) {
            self.gameplay.record_death();
        }
    }

    /// A passive node was allocated.
    pub fn on_passive(&mut self, now: u64, node: u32, consent: &TelemetryConsent) -> bool {
        if !consent.allows(TelemetryDataType::Gameplay) {
            return false;
        }
        let Some((who, event)) = self.gameplay.passive_allocated(node) else {
            return false;
        };
        self.track(now, event, Some(who), consent)
    }

    fn queue_gameplay(
        &mut self,
        now: u64,
        out: Vec<gameplay::Emitted>,
        consent: &TelemetryConsent,
    ) -> usize {
        out.into_iter()
            .filter(|(who, e)| self.track(now, *e, Some(who.clone()), consent))
            .count()
    }

    /// The app is closing: reports the open view, the game session and the app's run.
    pub fn on_exit(&mut self, now: u64, session_secs: u32, consent: &TelemetryConsent) {
        for e in self.views.leave(now) {
            self.track(now, e, None, consent);
        }
        let out = self.gameplay.finish(now);
        self.queue_gameplay(now, out, consent);
        self.track(
            now,
            TelemetryEvent::AppStopped { session_secs },
            None,
            consent,
        );
    }

    /// The next batch of events to send, taken out of the queue; `None` when it is empty.
    /// Events whose data type is no longer allowed are dropped, not sent.
    pub fn next_event_batch(
        &mut self,
        consent: &TelemetryConsent,
        app_version: &str,
    ) -> Option<EventBatch> {
        if consent.state() != domain::TelemetryState::On {
            return None;
        }
        let install_id = consent.install_id.clone()?;
        let mut events = self.events.take_batch();
        events.retain(|e| consent.allows(e.event.data_type()));
        if events.is_empty() {
            return None;
        }
        Some(EventBatch {
            schema: events::SCHEMA_VERSION,
            terms_version: consent.accepted_version?,
            data_types: consent.data_types.clone(),
            install_id,
            app_version: app_version.to_owned(),
            events,
        })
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

    /// Telemetry turned off: unsent records and events are dropped at once, with the audit
    /// list, the last check and the open session. Local counts stay (they never leave the
    /// machine).
    pub fn turn_off(&mut self) {
        self.queue.clear();
        self.events.clear();
        self.detector.reset();
        self.gameplay.reset();
        self.views.reset();
    }

    /// After a deletion request: the character ids go too (they only tie events to this
    /// installation, which no longer exists on the server).
    pub fn forget(&mut self) {
        self.turn_off();
        self.characters.clear();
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
        let on = TelemetryConsent::accept(
            now_rfc3339(),
            new_install_id().unwrap(),
            domain::telemetry::OFFERED_DATA_TYPES,
        );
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

    use domain::telemetry::OFFERED_DATA_TYPES;
    use domain::telemetry::events::{
        AppView, CharacterClass, HotkeyAction, HubAction, TelemetryEvent,
    };

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn consent(types: &[TelemetryDataType]) -> TelemetryConsent {
        TelemetryConsent::accept("t".into(), ID.into(), types)
    }

    fn level_up() -> TelemetryEvent {
        TelemetryEvent::LevelUp {
            level: 5,
            class: CharacterClass::Monk,
        }
    }

    #[test]
    fn nothing_is_queued_without_the_specific_consent() {
        let mut c = Collector::default();
        let uuid = Some(new_uuid_for_test());
        let hub = TelemetryEvent::HubAction {
            action: HubAction::CheckPrice,
        };
        // Off, and enabled without accepting the terms: nothing, not even the audit list.
        let toggled = TelemetryConsent {
            enabled: true,
            ..TelemetryConsent::default()
        };
        for off in [TelemetryConsent::default(), toggled] {
            assert!(!c.track(1, hub, None, &off));
            assert!(!c.track(1, level_up(), uuid.clone(), &off));
            assert_eq!(c.on_view(1, AppView::Craft, &off), 0);
        }
        // Crafting only: neither usage nor gameplay.
        let craft_only = consent(&[TelemetryDataType::CraftingOutcomes]);
        assert!(!c.track(1, hub, None, &craft_only));
        assert!(!c.track(1, level_up(), uuid.clone(), &craft_only));
        // Usage only: gameplay still waits.
        let usage = consent(&[TelemetryDataType::AppUsage]);
        assert!(!c.track(1, level_up(), uuid.clone(), &usage));
        assert!(c.track(1, hub, None, &usage));
        // Gameplay only: usage waits.
        let play = consent(&[TelemetryDataType::Gameplay]);
        assert!(!c.track(1, hub, None, &play));
        assert!(c.track(1, level_up(), uuid, &play));
        assert_eq!(c.events.len(), 2);
    }

    fn new_uuid_for_test() -> String {
        events::new_uuid().unwrap()
    }

    #[test]
    fn terms_v1_consent_queues_no_events_until_accepted_again() {
        let mut c = Collector::default();
        let v1: TelemetryConsent = serde_json::from_str(&format!(
            r#"{{"enabled":true,"accepted_version":1,"data_types":["crafting_outcomes"],"accepted_at":"t","install_id":"{ID}"}}"#
        ))
        .unwrap();
        let hub = TelemetryEvent::HubAction {
            action: HubAction::CheckPrice,
        };
        assert!(!c.track(1, hub, None, &v1));
        assert_eq!(c.on_check(&item(BEFORE), Some("Standard"), &v1), 0);
        assert!(c.next_event_batch(&v1, "1.0.0").is_none());
        assert!(c.next_batch(&v1, "1.0.0").is_none());
        let v2 = consent(OFFERED_DATA_TYPES);
        assert!(c.track(1, hub, None, &v2));
    }

    #[test]
    fn events_batch_with_their_consent_and_never_the_character_name() {
        let mut c = Collector::default();
        let on = consent(OFFERED_DATA_TYPES);
        let obs = |level, area| Observed {
            character: Some("Secret_Name"),
            class: Some("Witch Hunter"),
            level: Some(level),
            area: Some(area),
            area_level: Some(10),
            switches: 1,
        };
        c.on_log(100, &obs(4, "Clearfell"), &on);
        assert_eq!(c.on_log(110, &obs(5, "Mud Burrow"), &on), 2);
        c.on_view(120, AppView::Craft, &on);
        c.track(
            125,
            TelemetryEvent::HotkeyUsed {
                action: HotkeyAction::PriceCheck,
            },
            None,
            &on,
        );
        c.on_exit(300, 280, &on);
        let batch = c.next_event_batch(&on, "1.0.0").unwrap();
        assert_eq!(batch.schema, 2);
        assert_eq!(batch.terms_version, domain::telemetry::TERMS_VERSION);
        assert_eq!(batch.data_types, OFFERED_DATA_TYPES);
        let json = serde_json::to_string(&batch).unwrap();
        for leaked in [
            "Secret_Name",
            "secret_name",
            "Mud Burrow",
            "Clearfell",
            "Witch Hunter",
        ] {
            assert!(!json.contains(leaked), "{leaked} in {json}");
        }
        assert!(json.contains(&c.characters.clone().uuid_for("Secret_Name").unwrap()));
        assert!(batch.events.iter().all(|e| e.validate().is_ok()));
        assert!(matches!(
            batch.events.last().unwrap().event,
            TelemetryEvent::AppStopped { session_secs: 280 }
        ));
        // The audit list keeps what was queued, also after sending.
        assert!(c.events.recent().count() >= 5);
    }

    #[test]
    fn a_revoked_type_is_dropped_from_a_queued_batch_and_off_clears_everything() {
        let mut c = Collector::default();
        let all = consent(OFFERED_DATA_TYPES);
        let uuid = Some(new_uuid_for_test());
        c.track(1, level_up(), uuid, &all);
        c.track(2, TelemetryEvent::FilterSaved, None, &all);
        let usage_only = consent(&[TelemetryDataType::AppUsage]);
        let batch = c.next_event_batch(&usage_only, "1.0.0").unwrap();
        assert_eq!(batch.events.len(), 1, "the gameplay event is not sent");
        assert!(matches!(batch.events[0].event, TelemetryEvent::FilterSaved));
        c.track(3, TelemetryEvent::FilterSaved, None, &all);
        c.turn_off();
        assert!(c.events.is_empty());
        assert_eq!(c.events.recent().count(), 0);
        assert!(c.next_event_batch(&all, "1.0.0").is_none());
    }

    #[test]
    fn forgetting_drops_the_character_ids() {
        let mut c = Collector::default();
        c.characters.uuid_for("A").unwrap();
        c.forget();
        assert!(c.characters.is_empty());
    }

    #[test]
    fn high_frequency_events_are_sampled_with_a_weight() {
        let mut c = Collector::default();
        let on = consent(&[TelemetryDataType::AppUsage]);
        let hk = TelemetryEvent::HotkeyUsed {
            action: HotkeyAction::PriceCheck,
        };
        let kept = (0..200).filter(|i| c.track(*i, hk, None, &on)).count();
        // 50 free, then every tenth of the other 150.
        assert_eq!(kept, 65);
        let weights: u32 = c.events.recent().map(|e| u32::from(e.weight)).sum();
        assert!(weights > 0);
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
