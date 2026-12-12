//! Local learning: counts from this player's own checks and crafts, kept on this machine
//! (`telemetry-local.json` in the app data dir) whether telemetry is on or off. Nothing
//! here is sent. The crafting engine gets them as a `weights.json` ([`LocalStore::weights`],
//! origin `local`) or as plain counts for a Dirichlet posterior
//! ([`LocalStore::craft_counts`], `crafting::weights::ObservedWeights`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::record::{CraftObservation, ItemObservation};
use crate::weights::{CHECK_WEIGHT, WeightEntry, WeightsFile};

/// Mods kept per league; past it, new keys are not added (the file stays small).
pub const MAX_KEYS_PER_LEAGUE: usize = 5000;
/// Leagues kept; the one seen longest ago goes first.
pub const MAX_LEAGUES: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeagueCounts {
    /// Times each mod was seen on a checked item.
    pub checks: BTreeMap<String, u32>,
    /// Times each mod was seen being added by a detected craft.
    pub crafts: BTreeMap<String, u32>,
    /// Order of last use among leagues (higher = more recent).
    pub seen: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalStore {
    pub leagues: BTreeMap<String, LeagueCounts>,
    clock: u64,
}

fn bump(map: &mut BTreeMap<String, u32>, key: &str) {
    if let Some(n) = map.get_mut(key) {
        *n = n.saturating_add(1);
    } else if map.len() < MAX_KEYS_PER_LEAGUE {
        map.insert(key.to_owned(), 1);
    }
}

impl LocalStore {
    fn league(&mut self, league: &str) -> &mut LeagueCounts {
        self.clock += 1;
        if !self.leagues.contains_key(league) && self.leagues.len() >= MAX_LEAGUES {
            let oldest = self
                .leagues
                .iter()
                .min_by_key(|(_, c)| c.seen)
                .map(|(k, _)| k.clone());
            if let Some(oldest) = oldest {
                self.leagues.remove(&oldest);
            }
        }
        let clock = self.clock;
        let counts = self.leagues.entry(league.to_owned()).or_default();
        counts.seen = clock;
        counts
    }

    pub fn add_check(&mut self, league: &str, obs: &ItemObservation) {
        let counts = self.league(league);
        for m in &obs.mods {
            bump(&mut counts.checks, &m.key);
        }
    }

    pub fn add_craft(&mut self, league: &str, craft: &CraftObservation) {
        let counts = self.league(league);
        for m in &craft.added {
            bump(&mut counts.crafts, &m.key);
        }
    }

    /// Times each mod was seen being added by a craft, for a Dirichlet posterior.
    pub fn craft_counts(&self, league: &str) -> BTreeMap<String, u32> {
        self.leagues
            .get(league)
            .map(|c| c.crafts.clone())
            .unwrap_or_default()
    }

    /// The league's local weights (crafts count 1, sightings on checked items
    /// [`CHECK_WEIGHT`]); `None` when nothing was seen yet.
    pub fn weights(&self, league: &str) -> Option<WeightsFile> {
        let counts = self.leagues.get(league)?;
        let mut merged: BTreeMap<&str, (f64, u32)> = BTreeMap::new();
        for (k, &n) in &counts.crafts {
            let e = merged.entry(k).or_default();
            e.0 += f64::from(n);
            e.1 = e.1.saturating_add(n);
        }
        for (k, &n) in &counts.checks {
            let e = merged.entry(k).or_default();
            e.0 += CHECK_WEIGHT * f64::from(n);
            e.1 = e.1.saturating_add(n);
        }
        if merged.is_empty() {
            return None;
        }
        Some(WeightsFile {
            source: format!("local: this player's own checks and crafts ({league})"),
            weights: merged
                .into_iter()
                .map(|(k, (weight, samples))| WeightEntry {
                    mod_id: k.to_owned(),
                    weight,
                    samples,
                })
                .collect(),
        })
    }

    /// Reads the file's JSON; an invalid file starts over empty.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Candidate, Currency, ObsMod, ObsRarity};

    fn m(key: &str) -> ObsMod {
        ObsMod {
            key: key.into(),
            affix: None,
            tier: None,
            fractured: false,
        }
    }

    fn obs(keys: &[&str]) -> ItemObservation {
        ItemObservation {
            item_class: "Rings".into(),
            base: Some("Ruby Ring".into()),
            item_level: 75,
            rarity: ObsRarity::Rare,
            mods: keys.iter().map(|k| m(k)).collect(),
        }
    }

    #[test]
    fn counts_and_weights() {
        let mut s = LocalStore::default();
        assert_eq!(s.weights("Standard"), None);
        s.add_check("Standard", &obs(&["life", "cold"]));
        s.add_check("Standard", &obs(&["life"]));
        s.add_craft(
            "Standard",
            &CraftObservation {
                item_class: "Rings".into(),
                base: None,
                item_level: 75,
                before: ObsRarity::Rare,
                after: ObsRarity::Rare,
                candidates: vec![Candidate {
                    currency: Currency::Exalted,
                    weight: 1.0,
                }],
                added: vec![m("cold")],
                removed: vec![],
            },
        );
        assert_eq!(s.craft_counts("Standard").get("cold"), Some(&1));
        let w = s.weights("Standard").unwrap();
        let get = |k: &str| w.weights.iter().find(|e| e.mod_id == k).unwrap().clone();
        assert!((get("life").weight - 0.4).abs() < 1e-9);
        assert_eq!(get("life").samples, 2);
        assert!((get("cold").weight - 1.2).abs() < 1e-9);
        // Same shape as the server file: the engine reads both.
        let json = serde_json::to_string(&w).unwrap();
        assert_eq!(WeightsFile::from_json(&json).unwrap(), w);
        let back = LocalStore::from_json(&serde_json::to_string(&s).unwrap());
        assert_eq!(back, s);
        assert_eq!(LocalStore::from_json("nope"), LocalStore::default());
    }

    #[test]
    fn oldest_league_goes_first() {
        let mut s = LocalStore::default();
        for i in 0..MAX_LEAGUES + 1 {
            s.add_check(&format!("L{i}"), &obs(&["life"]));
        }
        assert_eq!(s.leagues.len(), MAX_LEAGUES);
        assert!(!s.leagues.contains_key("L0"));
    }
}
