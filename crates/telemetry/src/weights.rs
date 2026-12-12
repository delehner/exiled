//! Mod weights as the crafting engine reads them (`weights.json`), from the server
//! aggregates or from this machine's own checks and crafts.
//!
//! [`WeightsFile`] has the exact shape of `crafting::weights::WeightsFile` (#70: `source`
//! and `weights`, each entry `mod`, `weight`, `samples`, unknown fields refused), so the
//! shell can hand the JSON to `crafting::weights::FileWeights::from_json` with the
//! origin set. Mod ids are the telemetry mod keys ([`crate::record::ObsMod::key`]); the
//! crafting data importer keys its mods the same way, or maps them.
//!
//! Which weights the engine uses ([`origin_for`]): the server aggregates only while the
//! player has telemetry on with the current terms; otherwise only local data (the weights
//! learned here, or uniform when there are none yet). Denilson's rule: without
//! telemetry, only local data.

use serde::{Deserialize, Serialize};

use domain::{TelemetryState, WeightsOrigin};

/// How much one sighting on a checked item counts next to one mod seen being added by a
/// craft. Checked items lean towards the good ones (players check what looks worth it),
/// crafts do not; the backend uses the same factor.
pub const CHECK_WEIGHT: f64 = 0.2;

/// Largest `weights.json` the app accepts (the download is cut there).
pub const MAX_WEIGHTS_BYTES: usize = 4 * 1024 * 1024;

/// `weights.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeightsFile {
    /// How the weights were obtained, e.g. "exiled telemetry, Standard, 2026-12-12".
    pub source: String,
    pub weights: Vec<WeightEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeightEntry {
    #[serde(rename = "mod")]
    pub mod_id: String,
    pub weight: f64,
    /// Observations behind the weight.
    pub samples: u32,
}

impl WeightsFile {
    /// Parses and checks a downloaded file: finite weights `>= 0`, no mod twice.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut seen = std::collections::HashSet::new();
        for e in &file.weights {
            if !e.weight.is_finite() || e.weight < 0.0 {
                return Err(format!("weight of `{}` must be a number >= 0", e.mod_id));
            }
            if !seen.insert(e.mod_id.as_str()) {
                return Err(format!("`{}` listed twice", e.mod_id));
            }
        }
        Ok(file)
    }
}

/// The league's path segment in the aggregates URL: lowercase letters and digits, other
/// characters collapsed to one `-` (e.g. "Conquerors of Wraeclast" → `conquerors-of-wraeclast`). The
/// backend uses the same rule.
pub fn league_slug(league: &str) -> String {
    let mut out = String::new();
    for c in league.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Where the crafting weights come from now. Server aggregates only with telemetry on
/// (current terms) and a downloaded file; else local weights when this machine has
/// learned any; else uniform.
pub fn origin_for(state: TelemetryState, has_server: bool, has_local: bool) -> WeightsOrigin {
    match (state, has_server, has_local) {
        (TelemetryState::On, true, _) => WeightsOrigin::Server,
        (_, _, true) => WeightsOrigin::Local,
        _ => WeightsOrigin::Uniform,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug() {
        assert_eq!(
            league_slug("Conquerors of Wraeclast"),
            "conquerors-of-wraeclast"
        );
        assert_eq!(
            league_slug("Hardcore Conquerors of Wraeclast"),
            "hardcore-conquerors-of-wraeclast"
        );
        assert_eq!(league_slug(" SSF  (Standard) "), "ssf-standard");
        assert_eq!(league_slug("---"), "");
    }

    #[test]
    fn crafting_engine_shape() {
        let json = r#"{"source":"exiled telemetry","weights":[{"mod":"+# to maximum Life","weight":12.4,"samples":80}]}"#;
        let file = WeightsFile::from_json(json).unwrap();
        assert_eq!(file.weights[0].mod_id, "+# to maximum Life");
        assert_eq!(serde_json::to_string(&file).unwrap(), json);
        assert!(WeightsFile::from_json(r#"{"source":"x","weights":[],"extra":1}"#).is_err());
        assert!(
            WeightsFile::from_json(
                r#"{"source":"x","weights":[{"mod":"a","weight":-1,"samples":1}]}"#
            )
            .is_err()
        );
        assert!(
            WeightsFile::from_json(
                r#"{"source":"x","weights":[{"mod":"a","weight":1,"samples":1},{"mod":"a","weight":2,"samples":1}]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn server_weights_only_with_telemetry_on() {
        use TelemetryState::*;
        assert_eq!(origin_for(On, true, true), WeightsOrigin::Server);
        assert_eq!(origin_for(Off, true, true), WeightsOrigin::Local);
        assert_eq!(
            origin_for(NeedsConsent, true, false),
            WeightsOrigin::Uniform
        );
        assert_eq!(origin_for(On, false, false), WeightsOrigin::Uniform);
    }
}
