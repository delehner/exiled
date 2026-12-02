//! The last build price of each build and league, as the app keeps it on disk
//! (`build-price.json` in the app config dir), so reopening the overlay shows the last
//! result instead of asking to price again, and "Price missing only" can resume a run
//! stopped before a restart.
//!
//! Pure data: the app reads and writes the file; this only parses, looks up and updates.
//! Entries are keyed by [`code_hash`] (the build code is never stored here) and league,
//! capped at [`SAVED_CAP`] (the oldest go first).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::BuildCost;

/// Format version of the file. A file of a newer version is not read (an older app after
/// a downgrade starts empty rather than misread it).
pub const SAVED_VERSION: u32 = 1;
/// Results kept: one per (build, league).
pub const SAVED_CAP: usize = 16;

/// One saved result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedBuildPrice {
    /// [`code_hash`] of the build code.
    pub code_hash: String,
    /// The result's league (`""` when it had none).
    pub league: String,
    pub cost: BuildCost,
}

/// What `build-price.json` holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedBuildPrices {
    pub version: u32,
    /// Oldest first.
    pub entries: Vec<SavedBuildPrice>,
}

impl Default for SavedBuildPrices {
    fn default() -> Self {
        Self {
            version: SAVED_VERSION,
            entries: Vec::new(),
        }
    }
}

/// Why a file was not (fully) read, for the log. Never quotes the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadNote {
    /// Not JSON, or not the expected shape: starts empty.
    Invalid,
    /// Written by a newer app: starts empty.
    NewerVersion(u32),
    /// This many entries did not parse and were dropped; the rest was kept.
    DroppedEntries(usize),
}

impl SavedBuildPrices {
    /// Parses the file. Never fails: an unreadable file starts empty and a bad entry is
    /// dropped on its own (with a note for the log). Files without `version` are version 1;
    /// fields added later (price timestamps) default, and the derived ones (shown prices,
    /// totals, mixed runs) are worked out again ([`BuildCost::settle`]).
    pub fn from_json(text: &str) -> (Self, Option<LoadNote>) {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return (Self::default(), Some(LoadNote::Invalid));
        };
        let version = map
            .get("version")
            .and_then(Value::as_u64)
            .map_or(1, |v| u32::try_from(v).unwrap_or(u32::MAX));
        if version > SAVED_VERSION {
            return (Self::default(), Some(LoadNote::NewerVersion(version)));
        }
        let Some(Value::Array(raw)) = map.get("entries") else {
            return (Self::default(), Some(LoadNote::Invalid));
        };
        let mut dropped = 0;
        let mut entries: Vec<SavedBuildPrice> = Vec::with_capacity(raw.len());
        for entry in raw {
            match serde_json::from_value::<SavedBuildPrice>(entry.clone()) {
                Ok(mut e) => {
                    // Derived fields follow today's rules, whatever the file has.
                    e.cost.settle();
                    entries.push(e);
                }
                Err(_) => dropped += 1,
            }
        }
        if entries.len() > SAVED_CAP {
            entries.drain(..entries.len() - SAVED_CAP);
        }
        let note = (dropped > 0).then_some(LoadNote::DroppedEntries(dropped));
        (
            Self {
                version: SAVED_VERSION,
                entries,
            },
            note,
        )
    }

    pub fn to_json(&self) -> String {
        // Plain data: serializing it cannot fail.
        serde_json::to_string(self).unwrap_or_else(|_| String::from("{}"))
    }

    /// The saved result of a build in `league`.
    pub fn get(&self, code_hash: &str, league: &str) -> Option<&BuildCost> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.code_hash == code_hash && e.league.eq_ignore_ascii_case(league))
            .map(|e| &e.cost)
    }

    /// The result the Build view shows and "Price missing only" resumes from, for the
    /// league prices are for now: `in_memory` (this session's last result) when it is of
    /// that league, else the saved one of that league. With the league not known yet
    /// (poe2scout has not answered, no league set), only `in_memory`: a saved result is
    /// never shown as current without knowing it is of the current league.
    pub fn current(
        &self,
        in_memory: Option<&BuildCost>,
        code_hash: Option<&str>,
        league: Option<&str>,
    ) -> Option<BuildCost> {
        let Some(league) = league else {
            return in_memory.cloned();
        };
        if let Some(cost) =
            in_memory.filter(|c| super::same_league(c.league.as_deref(), Some(league)))
        {
            return Some(cost.clone());
        }
        code_hash.and_then(|hash| self.get(hash, league)).cloned()
    }

    /// Saves `cost` as the latest result of the build in its league, replacing the one
    /// before; drops the oldest entries past [`SAVED_CAP`].
    pub fn put(&mut self, code_hash: &str, cost: BuildCost) {
        let league = cost.league.clone().unwrap_or_default();
        self.entries
            .retain(|e| !(e.code_hash == code_hash && e.league.eq_ignore_ascii_case(&league)));
        self.entries.push(SavedBuildPrice {
            code_hash: code_hash.to_string(),
            league,
            cost,
        });
        if self.entries.len() > SAVED_CAP {
            self.entries.drain(..self.entries.len() - SAVED_CAP);
        }
    }
}

/// A stable hash of a build code (FNV-1a, 64 bits, hex), so results are found again
/// across restarts and app versions without storing the code twice. Surrounding
/// whitespace is ignored, as on import.
pub fn code_hash(code: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in code.trim().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PerTier, PriceSource, SlotCost, TierOutcome, TierTotal};

    fn cost(league: &str, at: u64) -> BuildCost {
        let mut cost = BuildCost {
            league: Some(league.into()),
            unit: Some("Exalted Orb".into()),
            divine_price: Some(200.0),
            slots: vec![SlotCost {
                slots: vec!["Helmet".into()],
                name: "Helm".into(),
                rarity: item_parser::Rarity::Rare,
                source: PriceSource::Trade,
                tiers: PerTier {
                    budget: TierOutcome::Priced {
                        value: 3.0,
                        unit: "Exalted Orb".into(),
                        base: Some(3.0),
                        listings: Some(10),
                        url: None,
                        at: Some(at),
                        low: None,
                    },
                    recommended: TierOutcome::Pending,
                    ideal: TierOutcome::Failed {
                        reason: "No listings".into(),
                        transient: false,
                    },
                },
                skipped_mods: Vec::new(),
                price: PerTier::default(),
                level: None,
                doubt: PerTier::default(),
            }],
            totals: PerTier {
                budget: TierTotal {
                    value: 3.0,
                    missing: 0,
                    doubtful: 0,
                },
                ..PerTier::default()
            },
            trade_enabled: true,
            searches: 1,
            stopped: Some("rate limited".into()),
            stopped_text: None,
            priced_at: at,
            reused: 0,
            compared_slots: 0,
            newest_price_at: None,
            mixed_runs: false,
        };
        cost.settle();
        cost
    }

    #[test]
    fn round_trip_and_lookup_per_league() {
        let mut saved = SavedBuildPrices::default();
        saved.put("a", cost("Standard", 10));
        saved.put("a", cost("Rise of the Abyssal", 20));
        saved.put("b", cost("Standard", 30));
        let (back, note) = SavedBuildPrices::from_json(&saved.to_json());
        assert_eq!(note, None);
        assert_eq!(back, saved);
        assert_eq!(back.get("a", "standard").unwrap().priced_at, 10);
        assert_eq!(back.get("a", "Rise of the Abyssal").unwrap().priced_at, 20);
        assert_eq!(back.get("a", "Hardcore"), None);
        assert_eq!(back.get("c", "Standard"), None);
    }

    #[test]
    fn put_replaces_the_same_build_and_league_and_caps() {
        let mut saved = SavedBuildPrices::default();
        saved.put("a", cost("Standard", 1));
        saved.put("a", cost("Standard", 2));
        assert_eq!(saved.entries.len(), 1);
        assert_eq!(saved.get("a", "Standard").unwrap().priced_at, 2);
        for i in 0..(SAVED_CAP as u64 + 4) {
            saved.put(&format!("h{i}"), cost("Standard", i));
        }
        assert_eq!(saved.entries.len(), SAVED_CAP);
        assert_eq!(saved.get("a", "Standard"), None, "the oldest went first");
    }

    #[test]
    fn invalid_files_start_empty() {
        for text in ["", "not json", "[]", r#"{"version":1}"#, r#"{"entries":3}"#] {
            let (saved, note) = SavedBuildPrices::from_json(text);
            assert!(saved.entries.is_empty(), "{text}");
            assert_eq!(note, Some(LoadNote::Invalid), "{text}");
        }
    }

    #[test]
    fn a_newer_version_is_not_read() {
        let (saved, note) = SavedBuildPrices::from_json(r#"{"version":99,"entries":[]}"#);
        assert!(saved.entries.is_empty());
        assert_eq!(note, Some(LoadNote::NewerVersion(99)));
    }

    #[test]
    fn migrates_files_without_version_or_timestamps_and_drops_bad_entries() {
        // As written before `version`, `at`, `priced_at` and `reused` existed.
        let text = r#"{"entries":[
            {"code_hash":"a","league":"Standard","cost":{
                "league":"Standard","unit":"Exalted Orb","divine_price":null,
                "slots":[{"slots":["Ring 1"],"name":"Ring","rarity":"rare","source":"trade",
                  "tiers":{
                    "budget":{"status":"priced","value":1.0,"unit":"Exalted Orb","base":1.0,"listings":10,"url":null},
                    "recommended":{"status":"pending"},
                    "ideal":{"status":"trade_disabled"}}}],
                "totals":{"budget":{"value":1.0,"missing":0},"recommended":{"value":0.0,"missing":1},"ideal":{"value":0.0,"missing":1}},
                "trade_enabled":true,"searches":1,"stopped":"cancelled"}},
            {"code_hash":"b","league":"Standard","cost":{"slots":"broken"}}
        ]}"#;
        let (saved, note) = SavedBuildPrices::from_json(text);
        assert_eq!(note, Some(LoadNote::DroppedEntries(1)));
        assert_eq!(saved.version, SAVED_VERSION);
        let cost = saved.get("a", "Standard").unwrap();
        assert_eq!(cost.priced_at, 0);
        assert_eq!(cost.reused, 0);
        assert!(matches!(
            cost.slots[0].tiers.budget,
            TierOutcome::Priced { at: None, .. }
        ));
        assert!(cost.slots[0].skipped_mods.is_empty());
        assert!(cost.has_missing(true));
        assert_eq!(cost.oldest_price_at(), None);
        assert!(cost.is_stale(1), "no timestamp: stale");
    }

    #[test]
    fn the_current_result_is_always_of_the_current_league() {
        let mut saved = SavedBuildPrices::default();
        saved.put("a", cost("Standard", 10));
        saved.put("a", cost("Rise of the Abyssal", 20));
        // League not known yet: nothing saved is shown as current.
        assert_eq!(saved.current(None, Some("a"), None), None);
        let session = cost("Standard", 30);
        assert_eq!(
            saved.current(Some(&session), Some("a"), None),
            Some(session.clone())
        );
        // Known league: this session's result when it matches (any letter case)...
        assert_eq!(
            saved.current(Some(&session), Some("a"), Some("STANDARD")),
            Some(session.clone())
        );
        // ...else the saved one of that league, never another league's.
        assert_eq!(
            saved
                .current(Some(&session), Some("a"), Some("Rise of the Abyssal"))
                .unwrap()
                .priced_at,
            20
        );
        assert_eq!(
            saved.current(Some(&session), Some("a"), Some("Hardcore")),
            None
        );
        assert_eq!(saved.current(None, None, Some("Standard")), None);
    }

    #[test]
    fn staleness_follows_the_cache_rule() {
        let c = cost("Standard", 1_000);
        assert_eq!(c.oldest_price_at(), Some(1_000));
        assert!(!c.is_stale(1_000 + 29 * 60));
        assert!(c.is_stale(1_000 + 30 * 60));
    }

    #[test]
    fn code_hash_is_stable_and_trims() {
        assert_eq!(code_hash(""), "cbf29ce484222325");
        assert_eq!(code_hash("abc"), code_hash("  abc\n"));
        assert_ne!(code_hash("abc"), code_hash("abd"));
        // FNV-1a 64 of "a" (reference value).
        assert_eq!(code_hash("a"), "af63dc4c8601ec8c");
    }
}
