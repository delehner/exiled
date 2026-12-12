//! Wealth over time: snapshots of what the player owns, for the Wealth chart.
//!
//! - **Gear:** what the character's equipped items are worth: the sum of each captured
//!   slot's own price ([`Snapshot::gear_value`]), kept on the captured item: the trusted
//!   recommended price of the last "Price current gear" run that priced that item
//!   ([`run_prices`]), or the F2 price of the item put in the slot ("Use as my current
//!   item"). Never the build's target price (change `pricing-sanity`); no new search.
//! - **Currency:** counts the player types in (there is no allowed way to read the stash:
//!   no memory or screen reading, and GGG's account stash OAuth needs an approved app),
//!   valued at poe2scout's prices of the moment.
//!
//! Every value is kept in poe2scout's base currency with the divine price of the moment,
//! so the chart can show any unit later. The app stores the log (`wealth.json` in the app
//! config dir), one part per league: the selected league's part is the only one read or
//! written. This only builds, parses, migrates and caps it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::units::{MAIN_UNITS, OTHER_UNITS};
use crate::{BuildCost, Error, Pricer, Snapshot};

/// Format version of `wealth.json`. Newer files are not read.
pub const WEALTH_VERSION: u32 = 2;
/// Snapshots kept per league; the oldest go first.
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
    /// What the equipped items were worth ([`GearValue`]); `None` when unknown.
    pub gear: Option<f64>,
    /// Equipped slots without a price in `gear`.
    #[serde(default)]
    pub gear_missing: usize,
    /// When the captured gear's price run ended (Unix seconds), when it was used.
    #[serde(default)]
    pub gear_priced_at: Option<u64>,
    /// Where `gear` comes from. Snapshots without it took the build's target price as the
    /// gear (before change `pricing-sanity`): their gear is dropped when read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gear_source: Option<GearSource>,
    /// Each character's gear value at `at`: the league's profiles with a priced slot
    /// (change `character-profiles`). The "Personagem" view reads only its own character
    /// here; snapshots from before have none, and `gear` was the then-active character's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub characters: BTreeMap<String, f64>,
}

/// Where a snapshot's gear value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GearSource {
    /// The prices of the character's equipped (captured) items.
    Equipped,
}

/// One equipped slot of the active character: its canonical slot name and what the item in
/// it is worth (`domain::capture::CapturedItem::price`), when known.
#[derive(Debug, Clone, PartialEq)]
pub struct EquippedSlot {
    pub slot: String,
    pub price: Option<domain::Price>,
}

/// The trusted recommended price of each slot of a price run of the captured gear, as
/// `(slot, item name, rarity, price)` for `domain::capture::ProfileStore::set_run_prices`:
/// kept per slot and item, so changing one item never drops the other slots' prices.
pub fn run_prices(cost: &BuildCost) -> Vec<(String, String, item_parser::Rarity, domain::Price)> {
    let Some(unit) = cost.unit.clone() else {
        return Vec::new();
    };
    cost.slots
        .iter()
        .filter_map(|s| {
            let v = s.price.recommended?;
            let slot = s.slots.first()?.clone();
            Some((
                slot,
                s.name.clone(),
                s.rarity,
                domain::Price {
                    origin: match s.source {
                        crate::PriceSource::Poe2scout => domain::PriceOrigin::Poe2scout,
                        _ => domain::PriceOrigin::Trade,
                    },
                    league: cost.league.clone(),
                    value: v,
                    unit: unit.clone(),
                    low: None,
                    high: None,
                    base_value: Some(v),
                    listings: None,
                    url: None,
                },
            ))
        })
        .collect()
}

/// What the equipped items are worth now, in `unit`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GearValue {
    /// Sum of the priced slots; `None` when no equipped slot has a price (unknown).
    pub value: Option<f64>,
    pub unit: String,
    /// Equipped slots with a price, and without one.
    pub priced: usize,
    pub missing: usize,
}

/// One character of the league and its equipped slots (`EquippedSlot`).
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterSlots {
    pub name: String,
    pub slots: Vec<EquippedSlot>,
}

/// The gear of every character of a league: each one's value and their sum.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeagueGear {
    /// The sum of the characters' priced slots (`value` `None` when none has a price).
    pub total: GearValue,
    /// Each character's own value, by name.
    pub characters: BTreeMap<String, GearValue>,
}

/// Most characters a snapshot keeps a value of (as many as the profile store keeps).
const MAX_CHARACTERS: usize = 64;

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

/// One league's part of Wealth: its snapshots and the counts held in it. Prices and
/// stashes do not carry over between leagues, so nothing here is ever mixed with another
/// league's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LeagueWealth {
    /// Oldest first.
    pub snapshots: Vec<WealthSnapshot>,
    /// The counts the player holds now in this league, by currency name, each with the
    /// time it was last set.
    #[serde(default)]
    pub held: BTreeMap<String, HeldCount>,
}

impl LeagueWealth {
    /// Nothing in it.
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty() && self.held.is_empty()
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

    /// Puts back what `name` was before a [`LeagueWealth::set_held`] (undo).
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

    /// Undo of a [`LeagueWealth::set_held`]: puts `previous` back, but only when `name`
    /// still holds exactly `expected` (what the change set) and `previous` is within the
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

    /// Moves everything of `other` in, nothing lost: snapshots join in time order (one
    /// already here at the same second is kept), and a held count is the one set last.
    fn absorb(&mut self, other: LeagueWealth) {
        for snapshot in other.snapshots {
            if !self.snapshots.iter().any(|s| s.at == snapshot.at) {
                let at = self.snapshots.partition_point(|s| s.at < snapshot.at);
                self.snapshots.insert(at, snapshot);
            }
        }
        for (name, held) in other.held {
            match self.held.get(&name) {
                Some(mine) if mine.at >= held.at => {}
                _ => {
                    self.held.insert(name, held);
                }
            }
        }
        self.cap();
    }

    /// Parses one league's part leniently: a bad snapshot or held count is dropped on its
    /// own.
    fn from_value(snapshots: Option<&Value>, held: Option<&Value>) -> Self {
        let mut snapshots: Vec<WealthSnapshot> = match snapshots {
            Some(Value::Array(raw)) => raw
                .iter()
                .filter_map(|v| serde_json::from_value(v.clone()).ok())
                .collect(),
            _ => Vec::new(),
        };
        snapshots.sort_by_key(|s| s.at);
        snapshots.dedup_by_key(|s| s.at);
        // Gear from before `pricing-sanity` was the build's target price, not the gear
        // worn: dropped (shown as "—"), the currency kept.
        for s in &mut snapshots {
            if s.gear_source.is_none() {
                s.gear = None;
                s.gear_missing = 0;
                s.gear_priced_at = None;
            }
            // Each character's value: a name and a finite, non-negative value only.
            s.characters.retain(|name, v| {
                !name.trim().is_empty() && name.len() <= 64 && v.is_finite() && *v >= 0.0
            });
            while s.characters.len() > MAX_CHARACTERS {
                s.characters.pop_last();
            }
        }
        let held = match held {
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
        let mut out = Self { snapshots, held };
        out.cap();
        out
    }

    fn cap(&mut self) {
        if self.snapshots.len() > WEALTH_CAP {
            self.snapshots.drain(..self.snapshots.len() - WEALTH_CAP);
        }
    }
}

/// Longest league key kept in `wealth.json`, in bytes.
const LEAGUE_KEY_MAX: usize = 128;

/// The key a league is stored under: trimmed and cut to [`LEAGUE_KEY_MAX`] bytes (at a
/// character boundary). Every read and write goes through it, so a longer name (a
/// version 1 snapshot's, say) lands in the same part each time, never dropped.
fn league_key(league: &str) -> &str {
    let league = league.trim();
    if league.len() <= LEAGUE_KEY_MAX {
        return league;
    }
    let mut end = LEAGUE_KEY_MAX;
    while !league.is_char_boundary(end) {
        end -= 1;
    }
    league[..end].trim_end()
}

/// What `wealth.json` holds: one [`LeagueWealth`] per league (names compared without
/// letter case), so the view, the totals and every write only ever touch one league.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WealthLog {
    pub version: u32,
    /// League name → its snapshots and held counts.
    pub leagues: BTreeMap<String, LeagueWealth>,
    /// Entries of a version 1 file that name no league (held counts never did), kept
    /// until a league is selected and then moved into it by
    /// [`WealthLog::adopt_unassigned`]. Never shown on their own.
    #[serde(default, skip_serializing_if = "LeagueWealth::is_empty")]
    pub unassigned: LeagueWealth,
}

impl Default for WealthLog {
    fn default() -> Self {
        Self {
            version: WEALTH_VERSION,
            leagues: BTreeMap::new(),
            unassigned: LeagueWealth::default(),
        }
    }
}

impl WealthLog {
    /// Parses the file; never fails. Invalid or newer files start empty (`false` = the
    /// file was not usable, for the log); a bad snapshot is dropped on its own.
    ///
    /// A version 1 file (one list for every league) is migrated: each snapshot goes to
    /// the league recorded on it; snapshots without one, and the held counts (which
    /// never named a league), wait in `unassigned` for the selected league.
    pub fn from_json(text: &str) -> (Self, bool) {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return (Self::default(), false);
        };
        let version = map.get("version").and_then(Value::as_u64).unwrap_or(1);
        if version > u64::from(WEALTH_VERSION) {
            return (Self::default(), false);
        }
        let mut log = Self::default();
        if version < 2 {
            if !matches!(map.get("snapshots"), Some(Value::Array(_))) {
                return (Self::default(), false);
            }
            let old = LeagueWealth::from_value(map.get("snapshots"), map.get("held"));
            log.unassigned.held = old.held;
            for snapshot in old.snapshots {
                match snapshot.league.as_deref().map(str::trim) {
                    Some(league) if !league.is_empty() => {
                        let league = league.to_string();
                        log.league_mut(&league).push(snapshot);
                    }
                    _ => log.unassigned.push(snapshot),
                }
            }
            return (log, true);
        }
        let Some(Value::Object(leagues)) = map.get("leagues") else {
            return (Self::default(), false);
        };
        for (league, part) in leagues {
            if league_key(league).is_empty() {
                continue;
            }
            let part = LeagueWealth::from_value(part.get("snapshots"), part.get("held"));
            log.league_mut(league).absorb(part);
        }
        if let Some(part) = map.get("unassigned") {
            log.unassigned = LeagueWealth::from_value(part.get("snapshots"), part.get("held"));
        }
        (log, true)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| String::from("{}"))
    }

    /// The key `league` is stored under (letter case ignored), when it has entries.
    fn key_of(&self, league: &str) -> Option<&String> {
        let league = league_key(league);
        self.leagues.keys().find(|k| k.eq_ignore_ascii_case(league))
    }

    /// One league's part; `None` when it has nothing yet.
    pub fn league(&self, league: &str) -> Option<&LeagueWealth> {
        self.key_of(league).and_then(|k| self.leagues.get(k))
    }

    /// One league's part, created empty when missing.
    pub fn league_mut(&mut self, league: &str) -> &mut LeagueWealth {
        let key = self
            .key_of(league)
            .cloned()
            .unwrap_or_else(|| league_key(league).to_string());
        self.leagues.entry(key).or_default()
    }

    /// What `league` shows: its part, with the entries still waiting for a league as
    /// they will be once moved in (a read that changes nothing).
    pub fn view_of(&self, league: &str) -> LeagueWealth {
        let mut part = self.league(league).cloned().unwrap_or_default();
        if !self.unassigned.is_empty() {
            part.absorb(self.adopted(league));
        }
        part
    }

    /// The entries waiting for a league, as `league`'s.
    fn adopted(&self, league: &str) -> LeagueWealth {
        let mut part = self.unassigned.clone();
        for snapshot in &mut part.snapshots {
            snapshot.league = Some(league.trim().to_string());
        }
        part
    }

    /// Moves the entries of a version 1 file that named no league into `league` (the one
    /// selected when they are first read), nothing lost; whether anything moved.
    pub fn adopt_unassigned(&mut self, league: &str) -> bool {
        if self.unassigned.is_empty() || league.trim().is_empty() {
            return false;
        }
        let part = self.adopted(league);
        self.unassigned = LeagueWealth::default();
        self.league_mut(league).absorb(part);
        true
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

    /// What the `equipped` slots are worth: the sum of each slot's own price (the item's
    /// last gear price run, else its F2 price; only of this league); a slot without one is
    /// missing. Never the build's target price.
    pub fn gear_value(&self, equipped: &[EquippedSlot]) -> GearValue {
        let mut out = GearValue {
            value: None,
            unit: self.unit.clone(),
            priced: 0,
            missing: 0,
        };
        for slot in equipped {
            let price = slot.price.as_ref().and_then(|p| {
                if !crate::build_cost::same_league(p.league.as_deref(), Some(&self.league)) {
                    return None;
                }
                let base = self.currency_value(&p.unit).map(|r| p.value * r)?;
                base.is_finite().then_some(base)
            });
            match price {
                Some(v) => {
                    out.value = Some(out.value.unwrap_or(0.0) + v);
                    out.priced += 1;
                }
                None => out.missing += 1,
            }
        }
        out
    }

    /// What each character of the league wears is worth ([`Snapshot::gear_value`] per
    /// character), and the sum: the league's gear. A name given twice counts once.
    pub fn league_gear(&self, characters: &[CharacterSlots]) -> LeagueGear {
        let mut total = GearValue {
            value: None,
            unit: self.unit.clone(),
            priced: 0,
            missing: 0,
        };
        let mut each = BTreeMap::new();
        for c in characters {
            if each.contains_key(&c.name) {
                continue;
            }
            let value = self.gear_value(&c.slots);
            if let Some(v) = value.value {
                total.value = Some(total.value.unwrap_or(0.0) + v);
            }
            total.priced += value.priced;
            total.missing += value.missing;
            each.insert(c.name.clone(), value);
        }
        LeagueGear {
            total,
            characters: each,
        }
    }

    /// A snapshot of `counts` and the league's gear `gear` (see [`Snapshot::league_gear`]:
    /// the sum as `gear`, each character's value in `characters`), at `at`.
    pub fn wealth_snapshot(
        &self,
        counts: BTreeMap<String, u64>,
        gear: Option<&LeagueGear>,
        at: u64,
    ) -> WealthSnapshot {
        let (currency, unpriced) = self.value_currency(&counts);
        let characters = gear
            .filter(|g| g.total.unit == self.unit)
            .map(|g| {
                g.characters
                    .iter()
                    .filter_map(|(name, v)| Some((name.clone(), v.value?)))
                    .take(MAX_CHARACTERS)
                    .collect()
            })
            .unwrap_or_default();
        let gear = gear
            .map(|g| &g.total)
            .filter(|g| g.unit == self.unit && g.value.is_some());
        WealthSnapshot {
            at,
            league: Some(self.league.clone()),
            unit: self.unit.clone(),
            divine_price: self.divine_price,
            counts,
            currency,
            unpriced,
            gear: gear.and_then(|g| g.value),
            gear_missing: gear.map_or(0, |g| g.missing),
            gear_priced_at: None,
            gear_source: gear.map(|_| GearSource::Equipped),
            characters,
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
    /// stale; no trade request) and the value of the league's `characters`' equipped slots
    /// ([`Snapshot::league_gear`]).
    pub async fn wealth_snapshot(
        &self,
        counts: BTreeMap<String, u64>,
        characters: &[CharacterSlots],
    ) -> Result<WealthSnapshot, Error> {
        let counts = clean_counts(counts)?;
        let snap = self.rates().await.ok_or_else(|| {
            Error::ScoutUnavailable("no currency prices to value the snapshot with".into())
        })?;
        let gear = snap.league_gear(characters);
        Ok(snap.wealth_snapshot(counts, Some(&gear), crate::now_secs()))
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

    /// A captured gear price run: Helmet 300, Gloves 100 (trusted recommended prices),
    /// Boots priced only by a doubtful 900 div listing (no trusted price). Its tier totals
    /// are set absurdly high on purpose: Wealth must never read them.
    fn gear(unit: &str) -> BuildCost {
        let slot = |name: &str, recommended: Option<f64>| crate::SlotCost {
            slots: vec![name.to_string()],
            name: name.to_string(),
            rarity: item_parser::Rarity::Rare,
            source: crate::PriceSource::Trade,
            tiers: PerTier::from_fn(|_| crate::TierOutcome::Pending),
            skipped_mods: Vec::new(),
            price: PerTier {
                budget: None,
                recommended,
                ideal: None,
            },
            level: Some(15),
            doubt: PerTier::default(),
        };
        BuildCost {
            league: Some("Standard".into()),
            unit: Some(unit.into()),
            divine_price: Some(200.0),
            slots: vec![
                slot("Helmet", Some(300.0)),
                slot("Gloves", Some(100.0)),
                slot("Boots", None),
            ],
            totals: PerTier {
                recommended: TierTotal {
                    value: 236_350.0,
                    missing: 3,
                    doubtful: 0,
                },
                ..PerTier::default()
            },
            trade_enabled: true,
            searches: 0,
            stopped: None,
            stopped_text: None,
            priced_at: 42,
            reused: 0,
            compared_slots: 0,
            newest_price_at: None,
            mixed_runs: false,
        }
    }

    /// An F2 price: value, unit and league.
    type Checked<'a> = (f64, &'a str, &'a str);

    fn equipped(slots: &[(&str, Option<Checked<'_>>)]) -> Vec<EquippedSlot> {
        slots
            .iter()
            .map(|(slot, checked)| EquippedSlot {
                slot: slot.to_string(),
                price: checked.map(|(value, unit, league)| domain::Price {
                    origin: domain::PriceOrigin::Trade,
                    league: Some(league.to_string()),
                    value,
                    unit: unit.to_string(),
                    low: None,
                    high: None,
                    base_value: None,
                    listings: Some(10),
                    url: None,
                }),
            })
            .collect()
    }

    fn counts(items: &[(&str, u64)]) -> BTreeMap<String, u64> {
        items.iter().map(|(n, c)| (n.to_string(), *c)).collect()
    }

    /// The equipped slots with the run's prices put on them as the app does
    /// (`run_prices`), and the F2 prices given.
    fn worn(cost: &BuildCost, slots: &[(&str, Option<Checked<'_>>)]) -> Vec<EquippedSlot> {
        let run = run_prices(cost);
        equipped(slots)
            .into_iter()
            .map(|mut e| {
                if let Some((_, _, _, p)) = run.iter().find(|(s, ..)| *s == e.slot) {
                    e.price = Some(p.clone());
                }
                e
            })
            .collect()
    }

    #[test]
    fn values_currency_and_gear() {
        let worn_now = worn(
            &gear("Exalted Orb"),
            &[
                ("Helmet", None),
                ("Gloves", None),
                ("Boots", Some((1.0, "Divine Orb", "Standard"))),
                ("Amulet", None),
            ],
        );
        let value = snap().league_gear(&[CharacterSlots {
            name: "Ana".into(),
            slots: worn_now.clone(),
        }]);
        let s = snap().wealth_snapshot(
            counts(&[
                ("Divine Orb", 2),
                ("Chaos Orb", 10),
                ("Exalted Orb", 5),
                ("Odd Orb", 3),
            ]),
            Some(&value),
            100,
        );
        assert_eq!(s.currency, 400.0 + 80.0 + 5.0);
        assert_eq!(s.unpriced, ["Odd Orb"]);
        // Helmet and Gloves from the gear's price run, Boots from its F2 price (1 div),
        // the Amulet has none: never the run's tier total.
        assert_eq!(s.gear, Some(300.0 + 100.0 + 200.0));
        assert_eq!(s.gear_missing, 1);
        assert_eq!(s.gear_source, Some(GearSource::Equipped));
        assert_eq!(s.total(), 485.0 + 600.0);
        assert_eq!(s.characters, BTreeMap::from([("Ana".to_string(), 600.0)]));

        // A run in another league: its prices are not used.
        let mut other_league = gear("Exalted Orb");
        other_league.league = Some("Hardcore".into());
        let g = snap().gear_value(&worn(&other_league, &[("Helmet", None)]));
        assert_eq!(g.value, None, "never another league's gear");
        other_league.league = Some("STANDARD".into());
        let g = snap().gear_value(&worn(&other_league, &[("Helmet", None)]));
        assert_eq!(g.value, Some(300.0), "league letter case does not matter");
        // A run in a unit without a rate: not used.
        let g = snap().gear_value(&worn(&gear("Odd Orb"), &[("Helmet", None)]));
        assert_eq!(g.value, None, "never mixes units");

        // An F2 price of another league is not used.
        let g = snap().gear_value(&equipped(&[(
            "Boots",
            Some((1.0, "Divine Orb", "Hardcore")),
        )]));
        assert_eq!((g.value, g.missing), (None, 1));
    }

    #[test]
    fn wealth_gear_is_the_sum_of_the_equipped_slots() {
        // Property-style: for many random mixes of run prices, F2 prices and unpriced
        // slots, the gear value is exactly the sum of the priced equipped slots.
        let mut seed = 0x9e37_79b9_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let names = [
            "Helmet",
            "Body Armour",
            "Gloves",
            "Boots",
            "Amulet",
            "Ring 1",
            "Belt",
        ];
        for _ in 0..200 {
            let mut cost = gear("Exalted Orb");
            let template = cost.slots[0].clone();
            cost.slots.clear();
            let mut slots = Vec::new();
            let mut want = 0.0;
            let mut priced = 0;
            for name in names {
                let run = (next() % 3 == 0).then(|| (next() % 5_000) as f64);
                let check = (next() % 2 == 0).then(|| (next() % 50) as f64 / 10.0);
                let mut c = template.clone();
                c.slots = vec![name.to_string()];
                c.price.recommended = run;
                cost.slots.push(c);
                slots.push((name, check.map(|v| (v, "Divine Orb", "Standard"))));
                if let Some(v) = run.or(check.map(|d| d * 200.0)) {
                    want += v;
                    priced += 1;
                }
            }
            let g = snap().gear_value(&worn(&cost, &slots));
            assert_eq!(g.priced, priced);
            assert_eq!(g.missing, names.len() - priced);
            if priced == 0 {
                assert_eq!(g.value, None, "unknown, never 0");
            } else {
                assert!((g.value.unwrap() - want).abs() < 1e-6);
            }
            // The build's (absurd) tier total never leaks in.
            assert!(g.value.unwrap_or(0.0) < cost.totals.recommended.value);
        }
    }

    #[test]
    fn old_snapshots_drop_the_build_price_as_gear() {
        // test20: a snapshot whose gear was the build's 1182 div target price.
        let text = r#"{"version":2,"leagues":{"Standard":{"snapshots":[{"at":5,"league":"Standard","unit":"Exalted Orb","divine_price":416.6,"counts":{"Chaos Orb":1},"currency":33.3,"gear":492346.0,"gear_missing":3,"gear_priced_at":4}]}}}"#;
        let (log, ok) = WealthLog::from_json(text);
        assert!(ok);
        let s = &log.league("Standard").unwrap().snapshots[0];
        assert_eq!((s.gear, s.gear_missing, s.gear_priced_at), (None, 0, None));
        assert_eq!(s.total(), 33.3);
        // A snapshot of the equipped gear is kept as is.
        let mut kept = s.clone();
        kept.gear = Some(10.0);
        kept.gear_source = Some(GearSource::Equipped);
        let mut file = WealthLog::default();
        file.league_mut("Standard").push(kept.clone());
        let (back, _) = WealthLog::from_json(&file.to_json());
        assert_eq!(back.league("Standard").unwrap().snapshots[0], kept);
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
        let mut file = WealthLog::default();
        let log = file.league_mut("Standard");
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
        let (back, ok) = WealthLog::from_json(&file.to_json());
        assert!(ok);
        assert_eq!(back, file);
    }

    #[test]
    fn undo_only_when_the_count_is_the_one_that_was_set() {
        let mut log = LeagueWealth::default();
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
        let mut log = LeagueWealth::default();
        let held = |c| Some(HeldCount { count: c, at: 1 });
        assert_eq!(LeagueWealth::stacked(held(10), 7, StackMode::Replace), 7);
        assert_eq!(LeagueWealth::stacked(held(10), 7, StackMode::Add), 17);
        assert_eq!(LeagueWealth::stacked(None, 7, StackMode::Add), 7);
        assert_eq!(
            LeagueWealth::stacked(held(MAX_COUNT), 7, StackMode::Add),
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
        log.league_mut("Standard").set_held("Chaos Orb", 12, 300);
        let (back, ok) = WealthLog::from_json(&log.to_json());
        assert!(ok);
        assert_eq!(back.view_of("standard").last_counts()["Chaos Orb"], 12);
        // A file from before the item view has no `held`.
        let (old, ok) = WealthLog::from_json(r#"{"version":1,"snapshots":[]}"#);
        assert!(ok && old.unassigned.is_empty() && old.leagues.is_empty());
    }

    fn in_league(league: &str, at: u64, divines: u64) -> WealthSnapshot {
        let mut s = snap().wealth_snapshot(counts(&[("Divine Orb", divines)]), None, at);
        s.league = Some(league.to_string());
        s
    }

    #[test]
    fn leagues_never_mix() {
        let mut log = WealthLog::default();
        log.league_mut("Old League")
            .push(in_league("Old League", 10, 1));
        log.league_mut("Conquerors of Wraeclast")
            .push(in_league("Conquerors of Wraeclast", 10, 2));
        log.league_mut("Conquerors of Wraeclast")
            .set_held("Chaos Orb", 50, 11);
        log.league_mut("old league")
            .push(in_league("Old League", 20, 3));

        let runes = log.view_of("OLD LEAGUE");
        assert_eq!(
            runes.snapshots.iter().map(|s| s.at).collect::<Vec<_>>(),
            [10, 20]
        );
        assert!(
            runes.held.is_empty(),
            "another league's held count never shows"
        );
        assert_eq!(runes.last_counts(), counts(&[("Divine Orb", 3)]));
        let rites = log.view_of("Conquerors of Wraeclast");
        assert_eq!(
            rites.snapshots.len(),
            1,
            "same second in another league is kept"
        );
        assert_eq!(
            rites.last_counts(),
            counts(&[("Divine Orb", 2), ("Chaos Orb", 50)])
        );
        assert!(log.view_of("Standard").is_empty());
        assert_eq!(log.leagues.len(), 2, "letter case does not split a league");

        assert!(log.league_mut("Conquerors of Wraeclast").remove(10));
        assert_eq!(log.view_of("Old League").snapshots.len(), 2);

        for t in 100..(100 + WEALTH_CAP as u64 + 5) {
            log.league_mut("Old League")
                .push(in_league("Old League", t, 1));
        }
        log.league_mut("Conquerors of Wraeclast")
            .push(in_league("Conquerors of Wraeclast", 1, 1));
        assert_eq!(log.view_of("Old League").snapshots.len(), WEALTH_CAP);
        assert_eq!(
            log.view_of("Conquerors of Wraeclast").snapshots.len(),
            1,
            "cap per league"
        );
    }

    #[test]
    fn a_league_name_over_the_key_limit_survives_the_migration() {
        let long = format!("{}é tail", "L".repeat(127));
        let v1 = format!(
            r#"{{"version":1,"snapshots":[{{"at":5,"league":"{long}","unit":"Exalted Orb","divine_price":null,"counts":{{}},"currency":1.0,"gear":null}}]}}"#
        );
        let (log, ok) = WealthLog::from_json(&v1);
        assert!(ok);
        assert_eq!(log.leagues.len(), 1);
        let key = log.leagues.keys().next().unwrap().clone();
        assert!(
            key.len() <= LEAGUE_KEY_MAX && long.starts_with(&key),
            "{key}"
        );
        // Same part by the full name and after saving: never dropped on the next read.
        assert_eq!(log.league(&long).unwrap().snapshots.len(), 1);
        let (again, ok) = WealthLog::from_json(&log.to_json());
        assert!(ok);
        assert_eq!(again, log);
        assert_eq!(again.view_of(&long).snapshots.len(), 1);
    }

    #[test]
    fn version_1_file_is_migrated_without_losing_anything() {
        let v1 = r#"{"version":1,"snapshots":[
            {"at":5,"league":"Old League","unit":"Exalted Orb","divine_price":null,"counts":{"Divine Orb":1},"currency":1.0,"gear":null},
            {"at":6,"league":"Conquerors of Wraeclast","unit":"Exalted Orb","divine_price":null,"counts":{"Divine Orb":2},"currency":2.0,"gear":null},
            {"at":7,"league":"conquerors of wraeclast","unit":"Exalted Orb","divine_price":null,"counts":{},"currency":3.0,"gear":null},
            {"at":8,"league":null,"unit":"Exalted Orb","divine_price":null,"counts":{"Chaos Orb":4},"currency":4.0,"gear":null},
            {"at":9,"league":"  ","unit":"Exalted Orb","divine_price":null,"counts":{},"currency":5.0,"gear":null}
        ],"held":{"Exalted Orb":{"count":30,"at":9}}}"#;
        let (mut log, ok) = WealthLog::from_json(v1);
        assert!(ok);
        assert_eq!(log.leagues.len(), 2);
        assert_eq!(log.league("Old League").unwrap().snapshots.len(), 1);
        assert_eq!(
            log.league("Conquerors of Wraeclast")
                .unwrap()
                .snapshots
                .len(),
            2
        );
        // No league recorded: waits for the selected league, shown as its own meanwhile.
        assert_eq!(log.unassigned.snapshots.len(), 2);
        assert_eq!(log.unassigned.held["Exalted Orb"].count, 30);
        let view = log.view_of("Conquerors of Wraeclast");
        assert_eq!(
            view.snapshots.iter().map(|s| s.at).collect::<Vec<_>>(),
            [6, 7, 8, 9]
        );
        assert_eq!(view.held["Exalted Orb"].count, 30);
        assert!(!log.unassigned.is_empty(), "a read moves nothing");

        // Nothing is lost when the file is saved before a league is known.
        let (again, ok) = WealthLog::from_json(&log.to_json());
        assert!(ok);
        assert_eq!(again, log);

        assert!(log.adopt_unassigned("conquerors of wraeclast"));
        assert!(!log.adopt_unassigned("Old League"), "only once");
        assert!(log.unassigned.is_empty());
        let rites = log.league("Conquerors of Wraeclast").unwrap();
        assert_eq!(
            rites.snapshots.iter().map(|s| s.at).collect::<Vec<_>>(),
            [6, 7, 8, 9]
        );
        assert!(rites.snapshots.iter().all(|s| s.league.is_some()));
        assert_eq!(rites.held["Exalted Orb"].count, 30);
        assert_eq!(log.league("Old League").unwrap().snapshots.len(), 1);
        assert!(log.league("Old League").unwrap().held.is_empty());

        let (back, ok) = WealthLog::from_json(&log.to_json());
        assert!(ok);
        assert_eq!(back, log);
        assert_eq!(back.version, WEALTH_VERSION);
    }

    #[test]
    fn adopting_keeps_the_newer_held_count() {
        let mut log = WealthLog::default();
        log.unassigned.set_held("Chaos Orb", 5, 100);
        log.unassigned.set_held("Divine Orb", 1, 100);
        log.league_mut("Standard").set_held("Chaos Orb", 9, 200);
        log.league_mut("Standard").set_held("Divine Orb", 2, 50);
        assert!(!log.adopt_unassigned(" "), "no league, nothing moves");
        assert!(log.adopt_unassigned("Standard"));
        let held = &log.league("Standard").unwrap().held;
        assert_eq!(held["Chaos Orb"].count, 9);
        assert_eq!(held["Divine Orb"].count, 1);
    }

    #[test]
    fn bad_and_newer_files_start_empty_bad_snapshots_are_dropped() {
        for text in [
            "",
            "{}",
            "[1]",
            r#"{"version":3,"leagues":{}}"#,
            r#"{"version":2,"snapshots":[]}"#,
            r#"{"version":2,"leagues":[]}"#,
        ] {
            let (log, ok) = WealthLog::from_json(text);
            assert!(!ok && log == WealthLog::default(), "{text}");
        }
        let (log, ok) = WealthLog::from_json(
            r#"{"snapshots":[
                {"at":5,"league":null,"unit":"Exalted Orb","divine_price":null,"counts":{},"currency":1.0,"gear":null},
                {"at":"x"}
            ]}"#,
        );
        assert!(ok);
        assert_eq!(log.unassigned.snapshots.len(), 1);
        assert!(log.unassigned.snapshots[0].unpriced.is_empty());
    }

    /// The league's gear is every character's equipped value summed; each character keeps
    /// its own value, so the "Personagem" view reads only its own (change
    /// `character-profiles`).
    #[test]
    fn league_gear_sums_each_character_and_keeps_each_apart() {
        let ana = CharacterSlots {
            name: "Ana".into(),
            slots: equipped(&[
                ("Boots", Some((1.0, "Divine Orb", "Standard"))),
                ("Helmet", None),
            ]),
        };
        let bia = CharacterSlots {
            name: "Bia".into(),
            slots: equipped(&[("Gloves", Some((50.0, "Exalted Orb", "Standard")))]),
        };
        let bare = CharacterSlots {
            name: "Caio".into(),
            slots: equipped(&[("Amulet", None)]),
        };
        // A second "Ana" (never expected) counts once.
        let again = CharacterSlots {
            name: "Ana".into(),
            slots: equipped(&[("Ring", Some((9.0, "Divine Orb", "Standard")))]),
        };
        let gear = snap().league_gear(&[ana, bia, bare, again]);
        assert_eq!(gear.total.value, Some(200.0 + 50.0));
        assert_eq!((gear.total.priced, gear.total.missing), (2, 2));
        assert_eq!(gear.characters["Ana"].value, Some(200.0));
        assert_eq!(gear.characters["Bia"].value, Some(50.0));
        assert_eq!(gear.characters["Caio"].value, None);

        let s = snap().wealth_snapshot(counts(&[("Exalted Orb", 5)]), Some(&gear), 7);
        assert_eq!(s.gear, Some(250.0));
        assert_eq!(s.total(), 255.0);
        // Only characters with a price; never another's value under a name.
        assert_eq!(
            s.characters,
            BTreeMap::from([("Ana".to_string(), 200.0), ("Bia".to_string(), 50.0)])
        );

        // No character of the league: no gear, no character values.
        let none = snap().league_gear(&[]);
        assert_eq!(none.total.value, None);
        let s = snap().wealth_snapshot(counts(&[("Exalted Orb", 5)]), Some(&none), 8);
        assert_eq!((s.gear, s.characters.len()), (None, 0));
    }

    /// Character values are read back only when sane; an old snapshot has none.
    #[test]
    fn character_values_survive_the_file_and_bad_ones_are_dropped() {
        let text = r#"{"version":2,"leagues":{"Standard":{"snapshots":[
            {"at":1,"league":"Standard","unit":"Exalted Orb","divine_price":200,"counts":{},
             "currency":0,"gear":10,"gear_source":"equipped"},
            {"at":2,"league":"Standard","unit":"Exalted Orb","divine_price":200,"counts":{},
             "currency":0,"gear":10,"gear_source":"equipped",
             "characters":{"Ana":10,"":3,"Bia":-1}}
        ]}}}"#;
        let (log, ok) = WealthLog::from_json(text);
        assert!(ok);
        let part = log.view_of("Standard");
        assert!(part.snapshots[0].characters.is_empty());
        assert_eq!(
            part.snapshots[1].characters,
            BTreeMap::from([("Ana".to_string(), 10.0)])
        );
        let again = WealthLog::from_json(&log.to_json()).0;
        assert_eq!(again.view_of("Standard").snapshots[1].characters.len(), 1);
    }
}
