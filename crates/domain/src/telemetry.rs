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
//! - **Never sent:** item names, account, character, clipboard text, `Client.txt` data.
//!   Collected records are built from parsed fields (base, item level, rarity, mod ids and
//!   tiers), never from raw text.
//!
//! This module only holds the state; sending, the terms text and the backend are #68.

use serde::{Deserialize, Serialize};

/// Version of the telemetry terms the app ships. Bump it whenever the terms or the data
/// types change; every earlier consent then stops counting.
pub const TERMS_VERSION: u32 = 1;

/// Kinds of data telemetry may collect. Adding one is a new terms version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelemetryDataType {
    /// Checked items (base, item level, rarity, mod ids/tiers) and crafts detected from a
    /// before/after check of the same item, for crafting probabilities.
    CraftingOutcomes,
}

/// The data types covered by [`TERMS_VERSION`].
pub const CURRENT_DATA_TYPES: &[TelemetryDataType] = &[TelemetryDataType::CraftingOutcomes];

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
    /// Consent for the current terms, after the player accepted the terms screen.
    pub fn accept(accepted_at: String, install_id: String) -> Self {
        Self {
            enabled: true,
            accepted_version: Some(TERMS_VERSION),
            data_types: CURRENT_DATA_TYPES.to_vec(),
            accepted_at: Some(accepted_at),
            install_id: Some(install_id),
        }
    }

    /// The state against the terms this app ships.
    pub fn state(&self) -> TelemetryState {
        self.state_for(TERMS_VERSION, CURRENT_DATA_TYPES)
    }

    /// The state against a given terms version and data types (for tests and upgrades).
    pub fn state_for(&self, version: u32, data_types: &[TelemetryDataType]) -> TelemetryState {
        if !self.enabled {
            return TelemetryState::Off;
        }
        let covers_all = data_types.iter().all(|t| self.data_types.contains(t));
        if self.accepted_version == Some(version) && covers_all {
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

    #[test]
    fn off_by_default() {
        let consent = TelemetryConsent::default();
        assert_eq!(consent.state(), TelemetryState::Off);
        assert!(!consent.allows(TelemetryDataType::CraftingOutcomes));
    }

    #[test]
    fn enabled_without_acceptance_sends_nothing() {
        let consent = TelemetryConsent {
            enabled: true,
            ..TelemetryConsent::default()
        };
        assert_eq!(consent.state(), TelemetryState::NeedsConsent);
        assert!(!consent.allows(TelemetryDataType::CraftingOutcomes));
    }

    #[test]
    fn accepted_current_terms_turn_it_on() {
        let consent = TelemetryConsent::accept("2026-12-11T00:00:00Z".into(), "abc".into());
        assert_eq!(consent.state(), TelemetryState::On);
        assert!(consent.allows(TelemetryDataType::CraftingOutcomes));
    }

    #[test]
    fn new_terms_version_or_data_type_needs_new_consent() {
        let consent = TelemetryConsent::accept("t".into(), "abc".into());
        assert_eq!(
            consent.state_for(TERMS_VERSION + 1, CURRENT_DATA_TYPES),
            TelemetryState::NeedsConsent
        );
        let narrower = TelemetryConsent {
            data_types: Vec::new(),
            ..consent
        };
        assert_eq!(
            narrower.state_for(TERMS_VERSION, CURRENT_DATA_TYPES),
            TelemetryState::NeedsConsent
        );
    }

    #[test]
    fn turning_off_and_forgetting() {
        let mut consent = TelemetryConsent::accept("t".into(), "abc".into());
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
