//! Wealth over time: snapshots of what the player owns, for the Wealth chart.
//!
//! - **Gear:** the recommended total of the last build price (what the build's items are
//!   worth; no new search).
//! - **Currency:** counts the player types in (there is no allowed way to read the stash:
//!   no memory or screen reading, and GGG's account stash OAuth needs an approved app),
//!   valued at poe2scout's prices of the moment.
//!
//! Every value is kept in poe2scout's base currency with the divine price of the moment,
//! so the chart can show any unit later. The app stores the log (`wealth.json` in the app
//! config dir); this only builds, parses and caps it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::units::{MAIN_UNITS, OTHER_UNITS};
use crate::{BuildCost, Error, Pricer, Snapshot};

/// Format version of `wealth.json`. Newer files are not read.
pub const WEALTH_VERSION: u32 = 1;
/// Snapshots kept; the oldest go first.
pub const WEALTH_CAP: usize = 500;
/// Largest count accepted for one currency (a typo guard, not a game rule).
const MAX_COUNT: u64 = 10_000_000;

/// One point of the chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WealthSnapshot {
    /// Unix seconds; also the snapshot's id.
    pub at: u64,
    pub league: Option<String>,
    /// poe2scout base currency of `currency` and `gear`.
    pub unit: String,
    /// Base currency per Divine Orb at `at`.
    pub divine_price: Option<f64>,
    /// What the player typed: currency name → count.
    pub counts: BTreeMap<String, u64>,
    /// Value of `counts`.
    pub currency: f64,
    /// Currencies in `counts` without a price (left out of `currency`).
    #[serde(default)]
    pub unpriced: Vec<String>,
    /// Recommended total of the last build price; `None` without one (or in another unit).
    pub gear: Option<f64>,
    /// Slots without a price in `gear`.
    #[serde(default)]
    pub gear_missing: usize,
    /// When that build price ended (Unix seconds).
    #[serde(default)]
    pub gear_priced_at: Option<u64>,
}

impl WealthSnapshot {
    /// Currency plus gear.
    pub fn total(&self) -> f64 {
        self.currency + self.gear.unwrap_or(0.0)
    }
}

/// How much of one currency the player says they hold, and when they said so (typed in
/// Wealth, or taken from the stack the price check copied).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldCount {
    pub count: u64,
    /// Unix seconds.
    pub at: u64,
}

/// How a copied stack changes the held count: the stack replaces it, or is added to it (a
/// stash cell holds only part of the total).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackMode {
    #[default]
    Replace,
    Add,
}

/// What `wealth.json` holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WealthLog {
    pub version: u32,
    /// Oldest first.
    pub snapshots: Vec<WealthSnapshot>,
    /// The counts the player holds now, by currency name, each with the time it was last
    /// set. Missing in files from before the item view.
    #[serde(default)]
    pub held: BTreeMap<String, HeldCount>,
}

impl Default for WealthLog {
    fn default() -> Self {
        Self {
            version: WEALTH_VERSION,
            snapshots: Vec::new(),
            held: BTreeMap::new(),
        }
    }
}

impl WealthLog {
    /// Parses the file; never fails. Invalid or newer files start empty (`false` = the
    /// file was not usable, for the log); a bad snapshot is dropped on its own.
    pub fn from_json(text: &str) -> (Self, bool) {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return (Self::default(), false);
        };
        let version = map.get("version").and_then(Value::as_u64).unwrap_or(1);
        if version > u64::from(WEALTH_VERSION) {
            return (Self::default(), false);
        }
        let Some(Value::Array(raw)) = map.get("snapshots") else {
            return (Self::default(), false);
        };
        let mut snapshots: Vec<WealthSnapshot> = raw
            .iter()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect();
        snapshots.sort_by_key(|s| s.at);
        let held = match map.get("held") {
            Some(Value::Object(raw)) => raw
                .iter()
                .filter_map(|(name, v)| {
                    let held: HeldCount = serde_json::from_value(v.clone()).ok()?;
                    (!name.is_empty() && name.len() <= 64 && held.count <= MAX_COUNT)
                        .then(|| (name.clone(), held))
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        let mut log = Self {
            version: WEALTH_VERSION,
            snapshots,
            held,
        };
        log.cap();
        (log, true)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| String::from("{}"))
    }

    /// Adds a snapshot in time order (one taken in the same second replaces the other).
    pub fn push(&mut self, snapshot: WealthSnapshot) {
        self.snapshots.retain(|s| s.at != snapshot.at);
        let at = self.snapshots.partition_point(|s| s.at < snapshot.at);
        self.snapshots.insert(at, snapshot);
        self.cap();
    }

    /// Removes the snapshot taken at `at`; whether there was one.
    pub fn remove(&mut self, at: u64) -> bool {
        let before = self.snapshots.len();
        self.snapshots.retain(|s| s.at != at);
        self.snapshots.len() != before
    }

    /// The counts to prefill the form with: the latest snapshot's, then what was set
    /// since (typed or taken from a copied stack), which wins.
    pub fn last_counts(&self) -> BTreeMap<String, u64> {
        let mut counts = self
            .snapshots
            .last()
            .map(|s| s.counts.clone())
            .unwrap_or_default();
        for (name, held) in &self.held {
            counts.insert(name.clone(), held.count);
        }
        counts.retain(|_, c| *c > 0);
        counts
    }

    /// The count after a copied `stack` of `name`: replaces the held one, or adds to it
    /// (`held` is the count before). Capped like a typed count.
    pub fn stacked(held: Option<HeldCount>, stack: u64, mode: StackMode) -> u64 {
        match mode {
            StackMode::Replace => stack,
            StackMode::Add => held.map_or(0, |h| h.count).saturating_add(stack),
        }
        .min(MAX_COUNT)
    }

    /// Sets the held count of `name` at `at`; returns what it was.
    pub fn set_held(&mut self, name: &str, count: u64, at: u64) -> Option<HeldCount> {
        self.held.insert(name.to_string(), HeldCount { count, at })
    }

    /// Puts back what `name` was before a [`WealthLog::set_held`] (undo).
    pub fn restore_held(&mut self, name: &str, previous: Option<HeldCount>) {
        match previous {
            Some(held) => {
                self.held.insert(name.to_string(), held);
            }
            None => {
                self.held.remove(name);
            }
        }
    }

    /// Undo of a [`WealthLog::set_held`]: puts `previous` back, but only when `name` still
    /// holds exactly `expected` (what the change set) and `previous` is within the
    /// per-currency limit. Refused otherwise, so an undo never overwrites a count the
    /// player has set since.
    pub fn undo_held(
        &mut self,
        name: &str,
        expected: HeldCount,
        previous: Option<HeldCount>,
    ) -> Result<(), &'static str> {
        if self.held.get(name) != Some(&expected) {
            return Err("the count changed since; nothing was undone");
        }
        if previous.is_some_and(|p| p.count > MAX_COUNT) {
            return Err("the count to restore is out of range");
        }
        self.restore_held(name, previous);
        Ok(())
    }

    /// Records the counts of a snapshot as held: those that changed get the snapshot's
    /// time, and a currency that dropped out of the counts is held at zero.
    pub fn hold_snapshot_counts(&mut self, counts: &BTreeMap<String, u64>, at: u64) {
        for (name, count) in counts {
            if self.held.get(name).map(|h| h.count) != Some(*count) {
                self.held
                    .insert(name.clone(), HeldCount { count: *count, at });
            }
        }
        for (name, held) in self.held.iter_mut() {
            if !counts.contains_key(name) && held.count > 0 {
                *held = HeldCount { count: 0, at };
            }
        }
    }

    fn cap(&mut self) {
        if self.snapshots.len() > WEALTH_CAP {
            self.snapshots.drain(..self.snapshots.len() - WEALTH_CAP);
        }
    }
}

/// The currencies the form offers: the overlay's units.
pub fn wealth_currencies() -> impl Iterator<Item = &'static str> {
    MAIN_UNITS.iter().chain(OTHER_UNITS).copied()
}

impl Snapshot {
    /// `counts` valued in `self.unit`, and the names without a price.
    pub fn value_currency(&self, counts: &BTreeMap<String, u64>) -> (f64, Vec<String>) {
        let mut total = 0.0;
        let mut unpriced = Vec::new();
        for (name, count) in counts.iter().filter(|(_, c)| **c > 0) {
            match self.currency_value(name) {
                // Counts are capped far below 2^53: exact as f64.
                Some(v) => total += v * *count as f64,
                None => unpriced.push(name.clone()),
            }
        }
        (total, unpriced)
    }

    /// A snapshot of `counts` and the gear value of `gear` (the last build price), at `at`.
    pub fn wealth_snapshot(
        &self,
        counts: BTreeMap<String, u64>,
        gear: Option<&BuildCost>,
        at: u64,
    ) -> WealthSnapshot {
        let (currency, unpriced) = self.value_currency(&counts);
        // Same unit and same league only: never another league's gear in this snapshot.
        let gear = gear.filter(|c| {
            c.unit.as_deref() == Some(self.unit.as_str())
                && crate::build_cost::same_league(c.league.as_deref(), Some(&self.league))
        });
        WealthSnapshot {
            at,
            league: Some(self.league.clone()),
            unit: self.unit.clone(),
            divine_price: self.divine_price,
            counts,
            currency,
            unpriced,
            gear: gear.map(|c| c.totals.recommended.value),
            gear_missing: gear.map_or(0, |c| c.totals.recommended.missing),
            gear_priced_at: gear.map(|c| c.priced_at).filter(|t| *t > 0),
        }
    }
}

/// Counts as typed: names trimmed, zero counts dropped; refused when a count is too large
/// or a name is blank.
pub fn clean_counts(counts: BTreeMap<String, u64>) -> Result<BTreeMap<String, u64>, Error> {
    let mut out = BTreeMap::new();
    for (name, count) in counts {
        let name = name.trim().to_string();
        if count == 0 {
            continue;
        }
        if name.is_empty() {
            return Err(Error::Unit("a currency name is missing".into()));
        }
        if name.len() > 64 {
            return Err(Error::Unit(
                "a currency name is too long (at most 64 characters)".into(),
            ));
        }
        if count > MAX_COUNT {
            return Err(Error::Unit(format!(
                "{name}: at most {MAX_COUNT} per currency"
            )));
        }
        *out.entry(name).or_insert(0) += count;
    }
    Ok(out)
}

impl Pricer {
    /// A wealth snapshot now: `counts` at poe2scout's current prices (refreshed when
    /// stale; no trade request) and the gear value of `gear`.
    pub async fn wealth_snapshot(
        &self,
        counts: BTreeMap<String, u64>,
        gear: Option<&BuildCost>,
    ) -> Result<WealthSnapshot, Error> {
        let counts = clean_counts(counts)?;
        let snap = self.rates().await.ok_or_else(|| {
            Error::ScoutUnavailable("no currency prices to value the snapshot with".into())
        })?;
        Ok(snap.wealth_snapshot(counts, gear, crate::now_secs()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{Entry, PerTier, TierTotal};

    fn snap() -> Snapshot {
        let entry = |price| Entry {
            price,
            low: None,
            high: None,
            volume: None,
        };
        Snapshot {
            league: "Standard".into(),
            unit: "Exalted Orb".into(),
            divine_price: Some(200.0),
            currency: HashMap::from([("Chaos Orb".to_string(), entry(8.0))]),
            uniques: HashMap::new(),
            icons: HashMap::new(),
        }
    }

    fn gear(unit: &str) -> BuildCost {
        BuildCost {
            league: Some("Standard".into()),
            unit: Some(unit.into()),
            divine_price: Some(200.0),
            slots: Vec::new(),
            totals: PerTier {
                recommended: TierTotal {
                    value: 1_000.0,
                    missing: 2,
                },
                ..PerTier::default()
            },
            trade_enabled: true,
            searches: 0,
            stopped: None,
            stopped_text: None,
            priced_at: 42,
            reused: 0,
        }
    }

    fn counts(items: &[(&str, u64)]) -> BTreeMap<String, u64> {
        items.iter().map(|(n, c)| (n.to_string(), *c)).collect()
    }

    #[test]
    fn values_currency_and_gear() {
        let s = snap().wealth_snapshot(
            counts(&[
                ("Divine Orb", 2),
                ("Chaos Orb", 10),
                ("Exalted Orb", 5),
                ("Odd Orb", 3),
            ]),
            Some(&gear("Exalted Orb")),
            100,
        );
        assert_eq!(s.currency, 400.0 + 80.0 + 5.0);
        assert_eq!(s.unpriced, ["Odd Orb"]);
        assert_eq!(s.gear, Some(1_000.0));
        assert_eq!(s.gear_missing, 2);
        assert_eq!(s.gear_priced_at, Some(42));
        assert_eq!(s.total(), 1_485.0);

        let other_unit = snap().wealth_snapshot(BTreeMap::new(), Some(&gear("Chaos Orb")), 100);
        assert_eq!(other_unit.gear, None, "never mixes units");

        let mut other_league = gear("Exalted Orb");
        other_league.league = Some("Hardcore".into());
        let s = snap().wealth_snapshot(BTreeMap::new(), Some(&other_league), 100);
        assert_eq!(s.gear, None, "never another league's gear");
        other_league.league = Some("STANDARD".into());
        let s = snap().wealth_snapshot(BTreeMap::new(), Some(&other_league), 100);
        assert_eq!(s.gear, Some(1_000.0), "league letter case does not matter");
    }

    #[test]
    fn counts_are_cleaned_and_bounded() {
        let c = clean_counts(counts(&[(" Divine Orb ", 2), ("Chaos Orb", 0)])).unwrap();
        assert_eq!(c, counts(&[("Divine Orb", 2)]));
        assert!(clean_counts(counts(&[("Divine Orb", MAX_COUNT + 1)])).is_err());
        assert!(clean_counts(counts(&[(" ", 1)])).is_err());
        let long = "x".repeat(65);
        let err = clean_counts(counts(&[(long.as_str(), 1)])).unwrap_err();
        assert!(err.to_string().contains("too long"), "{err}");
    }

    #[test]
    fn log_keeps_time_order_caps_and_round_trips() {
        let mut log = WealthLog::default();
        let at = |t| snap().wealth_snapshot(counts(&[("Divine Orb", t)]), None, t);
        log.push(at(20));
        log.push(at(10));
        log.push(at(20));
        assert_eq!(
            log.snapshots.iter().map(|s| s.at).collect::<Vec<_>>(),
            [10, 20]
        );
        assert_eq!(log.last_counts(), counts(&[("Divine Orb", 20)]));
        assert!(log.remove(10));
        assert!(!log.remove(10));
        for t in 100..(100 + WEALTH_CAP as u64 + 5) {
            log.push(at(t));
        }
        assert_eq!(log.snapshots.len(), WEALTH_CAP);
        assert_eq!(log.snapshots[0].at, 105);
        let (back, ok) = WealthLog::from_json(&log.to_json());
        assert!(ok);
        assert_eq!(back, log);
    }

    #[test]
    fn undo_only_when_the_count_is_the_one_that_was_set() {
        let mut log = WealthLog::default();
        log.set_held("Exalted Orb", 7, 100);
        let before = Some(HeldCount { count: 7, at: 100 });
        let now = HeldCount { count: 9, at: 200 };
        assert_eq!(log.set_held("Exalted Orb", 9, 200), before);

        // The player typed another count meanwhile: refused, nothing changes.
        log.set_held("Exalted Orb", 12, 300);
        assert!(log.undo_held("Exalted Orb", now, before).is_err());
        assert_eq!(log.held["Exalted Orb"].count, 12);
        // Another currency, or none, never matches.
        assert!(log.undo_held("Divine Orb", now, before).is_err());

        log.set_held("Exalted Orb", 9, 200);
        let too_big = Some(HeldCount {
            count: MAX_COUNT + 1,
            at: 1,
        });
        assert!(log.undo_held("Exalted Orb", now, too_big).is_err());
        assert_eq!(log.held["Exalted Orb"], now);
        assert!(log.undo_held("Exalted Orb", now, before).is_ok());
        assert_eq!(log.held["Exalted Orb"].count, 7);
    }

    #[test]
    fn stack_replaces_or_adds_and_undo_restores() {
        let mut log = WealthLog::default();
        let held = |c| Some(HeldCount { count: c, at: 1 });
        assert_eq!(WealthLog::stacked(held(10), 7, StackMode::Replace), 7);
        assert_eq!(WealthLog::stacked(held(10), 7, StackMode::Add), 17);
        assert_eq!(WealthLog::stacked(None, 7, StackMode::Add), 7);
        assert_eq!(
            WealthLog::stacked(held(MAX_COUNT), 7, StackMode::Add),
            MAX_COUNT
        );
        assert_eq!(log.set_held("Exalted Orb", 7, 100), None);
        let before = log.set_held("Exalted Orb", 9, 200);
        assert_eq!(before, Some(HeldCount { count: 7, at: 100 }));
        log.restore_held("Exalted Orb", before);
        assert_eq!(log.held["Exalted Orb"].count, 7);
        log.restore_held("Exalted Orb", None);
        assert!(log.held.is_empty());
    }

    #[test]
    fn held_counts_survive_the_file_and_win_the_prefill() {
        let mut log = WealthLog::default();
        log.set_held("Chaos Orb", 12, 300);
        let (back, ok) = WealthLog::from_json(&log.to_json());
        assert!(ok);
        assert_eq!(back.last_counts()["Chaos Orb"], 12);
        // A file from before the item view has no `held`.
        let (old, ok) = WealthLog::from_json(r#"{"version":1,"snapshots":[]}"#);
        assert!(ok && old.held.is_empty());
    }

    #[test]
    fn bad_and_newer_files_start_empty_bad_snapshots_are_dropped() {
        for text in ["", "{}", "[1]", r#"{"version":2,"snapshots":[]}"#] {
            let (log, ok) = WealthLog::from_json(text);
            assert!(!ok && log.snapshots.is_empty(), "{text}");
        }
        let (log, ok) = WealthLog::from_json(
            r#"{"snapshots":[
                {"at":5,"league":null,"unit":"Exalted Orb","divine_price":null,"counts":{},"currency":1.0,"gear":null},
                {"at":"x"}
            ]}"#,
        );
        assert!(ok);
        assert_eq!(log.snapshots.len(), 1);
        assert!(log.snapshots[0].unpriced.is_empty());
    }
}
