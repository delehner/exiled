//! Telemetry consent and state (Denilson's rule, 2026-11-30; issue #68; CLAUDE.md).
//!
//! - **Opt-in, always off by default.** Turning it on requires accepting a terms screen:
//!   what is collected, why, where it is kept, how to turn it off and how to request
//!   deletion. Without acceptance nothing is sent.
//! - **New data types = new terms version and new consent.** Consent is for one
//!   [`TERMS_VERSION`] and one set of [`TelemetryDataType`]s; when either changes, the
//!   state becomes [`TelemetryState::NeedsConsent`] and nothing is sent until the player
//!   accepts again.
//! - **Server-side only.** Data goes to our backend, which aggregates; the app only
//!   downloads aggregates (e.g. crafting weights per league). Without telemetry the player
//!   uses only local data ([`WeightsOrigin::Uniform`] or [`WeightsOrigin::Local`]).
//! - **Per-type consent (terms v2, change `usage-telemetry`).** The terms screen has one
//!   toggle per [`TelemetryDataType`] (crafting, app usage, gameplay read from
//!   `Client.txt`), all off by default; a type is sent only when its own toggle was on.
//! - **Never sent, under any consent:** account, character names, chat, item text,
//!   clipboard text and player names. Gameplay (level, zones, time per act, deaths, passive
//!   nodes) may be sent only under the gameplay consent, as numbers and enums
//!   ([`events`]); a character is only ever a random per-character UUID kept locally.
//!   Collected records are built from parsed fields, never from raw text.
//!
//! This module only holds the state; sending, the terms text and the backend are #68 and
//! `usage-telemetry`.

pub mod events;

use serde::{Deserialize, Serialize};

/// Version of the telemetry terms the app ships. Bump it whenever the terms or the data
/// types change; every earlier consent then stops counting.
pub const TERMS_VERSION: u32 = 2;

/// Kinds of data telemetry may collect. Adding one is a new terms version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryDataType {
    /// Checked items (base, item level, rarity, mod ids/tiers) and crafts detected from a
    /// before/after check of the same item, for crafting probabilities.
    CraftingOutcomes,
    /// How the app is used: views, hotkeys, actions, settings, error codes. Enums and
    /// numbers only ([`events::TelemetryEvent`]).
    AppUsage,
    /// What the game log shows about the play session: level-ups, zones, time per act,
    /// deaths, passive nodes. Enums and numbers only; the character is a random UUID.
    Gameplay,
}

/// The data types [`TERMS_VERSION`] offers, one toggle each.
pub const OFFERED_DATA_TYPES: &[TelemetryDataType] = &[
    TelemetryDataType::CraftingOutcomes,
    TelemetryDataType::AppUsage,
    TelemetryDataType::Gameplay,
];

/// What the player accepted, as saved in the settings. `Default` is off with no consent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetryConsent {
    /// The player has telemetry on. Only meaningful with a current consent.
    pub enabled: bool,
    /// Terms version accepted; `None` = never accepted.
    pub accepted_version: Option<u32>,
    /// Data types the accepted terms covered.
    pub data_types: Vec<TelemetryDataType>,
    /// When the terms were accepted (RFC 3339, UTC), for the player's own record.
    pub accepted_at: Option<String>,
    /// Random, revocable installation id; created on acceptance, dropped on deletion.
    pub install_id: Option<String>,
}

/// Whether telemetry may send now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryState {
    /// Off (the default). Only local data is used.
    Off,
    /// The player had it on, but the terms or data types changed: nothing is sent until
    /// the new terms are accepted.
    NeedsConsent,
    /// On with a current consent: may send the accepted data types.
    On,
}

impl TelemetryConsent {
    /// Consent for the current terms, after the player accepted the terms screen with
    /// `chosen` toggled on. Only offered types count, each once; an empty choice is not
    /// consent (the screen does not allow accepting it).
    pub fn accept(accepted_at: String, install_id: String, chosen: &[TelemetryDataType]) -> Self {
        let data_types: Vec<_> = OFFERED_DATA_TYPES
            .iter()
            .copied()
            .filter(|t| chosen.contains(t))
            .collect();
        Self {
            enabled: !data_types.is_empty(),
            accepted_version: Some(TERMS_VERSION),
            data_types,
            accepted_at: Some(accepted_at),
            install_id: Some(install_id),
        }
    }

    /// The state against the terms this app ships.
    pub fn state(&self) -> TelemetryState {
        self.state_for(TERMS_VERSION)
    }

    /// The state against a given terms version (for tests and upgrades). A consent given
    /// under an older version asks again: the new data types were never accepted.
    pub fn state_for(&self, version: u32) -> TelemetryState {
        if !self.enabled {
            return TelemetryState::Off;
        }
        let known = self
            .data_types
            .iter()
            .all(|t| OFFERED_DATA_TYPES.contains(t));
        if self.accepted_version == Some(version) && known && !self.data_types.is_empty() {
            TelemetryState::On
        } else {
            TelemetryState::NeedsConsent
        }
    }

    /// May data of `kind` be sent now?
    pub fn allows(&self, kind: TelemetryDataType) -> bool {
        self.state() == TelemetryState::On && self.data_types.contains(&kind)
    }

    /// Turns telemetry off at once and clears the acceptance: turning it back on always
    /// shows the terms screen again (Denilson: to enable it, the player accepts the terms).
    /// The installation id stays, so the player can still request deletion of what was
    /// sent; [`TelemetryConsent::forget`] drops it.
    pub fn turn_off(&mut self) {
        *self = Self {
            install_id: self.install_id.take(),
            ..Self::default()
        };
    }

    /// After the player asked for deletion: off, and the installation id is forgotten.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

/// Where crafting probabilities come from; shown next to every craft estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightsOrigin {
    /// Uniform within each mod group (plan, section 7). Local.
    #[default]
    Uniform,
    /// Weights shipped with the crafting dataset in `data/` (e.g. extracted spawn
    /// weights, `docs/research/crafting-data.md`). Local.
    Data,
    /// Learned on this machine from the player's own checks and crafts. Local.
    Local,
    /// Aggregates downloaded from our backend (telemetry of players who opted in).
    Server,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &[TelemetryDataType] = OFFERED_DATA_TYPES;

    fn accepted(types: &[TelemetryDataType]) -> TelemetryConsent {
        TelemetryConsent::accept("t".into(), "abc".into(), types)
    }

    #[test]
    fn off_by_default() {
        let consent = TelemetryConsent::default();
        assert_eq!(consent.state(), TelemetryState::Off);
        for t in ALL {
            assert!(!consent.allows(*t));
        }
    }

    #[test]
    fn enabled_without_acceptance_sends_nothing() {
        let consent = TelemetryConsent {
            enabled: true,
            ..TelemetryConsent::default()
        };
        assert_eq!(consent.state(), TelemetryState::NeedsConsent);
        for t in ALL {
            assert!(!consent.allows(*t));
        }
    }

    #[test]
    fn each_type_is_allowed_only_by_its_own_toggle() {
        let usage_only = accepted(&[TelemetryDataType::AppUsage]);
        assert_eq!(usage_only.state(), TelemetryState::On);
        assert!(usage_only.allows(TelemetryDataType::AppUsage));
        assert!(!usage_only.allows(TelemetryDataType::Gameplay));
        assert!(!usage_only.allows(TelemetryDataType::CraftingOutcomes));
        let all = accepted(ALL);
        assert!(ALL.iter().all(|t| all.allows(*t)));
    }

    #[test]
    fn accept_all_turns_on_every_offered_type_with_the_terms_version() {
        // The consent screen's "Accept all" (change one-click-consent): every offered type.
        let all = accepted(OFFERED_DATA_TYPES);
        assert_eq!(all.state(), TelemetryState::On);
        assert_eq!(all.accepted_version, Some(TERMS_VERSION));
        assert_eq!(all.data_types, OFFERED_DATA_TYPES);
    }

    #[test]
    fn not_now_then_one_type_in_settings_allows_only_that_type() {
        // "Not now" under changed terms clears the old acceptance (v1, crafting) ...
        let mut consent: TelemetryConsent = serde_json::from_str(
            r#"{"enabled":true,"accepted_version":1,"data_types":["crafting_outcomes"],
                "accepted_at":"2026-12-11T00:00:00Z","install_id":"0123456789abcdef0123456789abcdef"}"#,
        )
        .unwrap();
        consent.turn_off();
        assert_eq!(consent.state(), TelemetryState::Off);
        assert!(ALL.iter().all(|t| !consent.allows(*t)));
        // ... and turning on only Gameplay later in Settings › Privacy records that consent,
        // with the same installation id, and allows nothing else.
        let id = consent.install_id.clone().unwrap();
        let later =
            TelemetryConsent::accept("t2".into(), id.clone(), &[TelemetryDataType::Gameplay]);
        assert_eq!(later.state(), TelemetryState::On);
        assert_eq!(later.accepted_version, Some(TERMS_VERSION));
        assert_eq!(later.install_id.as_deref(), Some(id.as_str()));
        assert!(later.allows(TelemetryDataType::Gameplay));
        assert!(!later.allows(TelemetryDataType::AppUsage));
        assert!(!later.allows(TelemetryDataType::CraftingOutcomes));
    }

    #[test]
    fn accepting_nothing_is_not_consent() {
        let consent = accepted(&[]);
        assert_eq!(consent.state(), TelemetryState::Off);
        assert!(!consent.allows(TelemetryDataType::AppUsage));
    }

    #[test]
    fn terms_v1_consent_asks_again() {
        // What a v1 install saved: crafting only, accepted under version 1.
        let v1: TelemetryConsent = serde_json::from_str(
            r#"{"enabled":true,"accepted_version":1,"data_types":["crafting_outcomes"],
                "accepted_at":"2026-12-11T00:00:00Z","install_id":"0123456789abcdef0123456789abcdef"}"#,
        )
        .unwrap();
        assert_eq!(v1.state(), TelemetryState::NeedsConsent);
        for t in ALL {
            assert!(!v1.allows(*t), "{t:?} must wait for the v2 acceptance");
        }
    }

    #[test]
    fn new_terms_version_needs_new_consent() {
        let consent = accepted(ALL);
        assert_eq!(
            consent.state_for(TERMS_VERSION + 1),
            TelemetryState::NeedsConsent
        );
        let none = TelemetryConsent {
            data_types: Vec::new(),
            ..consent
        };
        assert_eq!(none.state(), TelemetryState::NeedsConsent);
    }

    #[test]
    fn turning_off_and_forgetting() {
        let mut consent = accepted(ALL);
        consent.turn_off();
        assert_eq!(consent.state(), TelemetryState::Off);
        assert_eq!(consent.accepted_version, None);
        assert_eq!(consent.install_id.as_deref(), Some("abc"));
        // Turning the toggle back on without the terms screen sends nothing.
        consent.enabled = true;
        assert_eq!(consent.state(), TelemetryState::NeedsConsent);
        consent.forget();
        assert_eq!(consent, TelemetryConsent::default());
    }

    #[test]
    fn missing_fields_in_settings_mean_off() {
        let consent: TelemetryConsent = serde_json::from_str("{}").unwrap();
        assert_eq!(consent.state(), TelemetryState::Off);
    }
}
