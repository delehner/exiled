//! Build cost: every equipped item of a build priced in three tiers.
//!
//! - Uniques: poe2scout (no trade request), the same price in every tier.
//! - Normal, magic and rare items: the trade search built from the item's mods (the same
//!   stat matching as the price check), loosened or tightened per tier (see [`Tier`]). Each
//!   tier is one search plus one fetch; its price is robust to outliers
//!   ([`robust_price`]: price fixers dropped, then the 3rd cheapest of the 10 cheapest
//!   listings one fetch returns), and a price with too few listings, or far above what an
//!   item of its level and rarity sells for without a strong signal, is marked doubtful
//!   ([`Doubt`]) and left out of the totals.
//!
//! Policy (`docs/adr/0006`): this only runs when the player clicks "Price this build". The
//! searches go one at a time through the trade source's rate limiter: before each one we
//! wait until it fits (reporting the wait), and any refusal from the API (rate limit,
//! cooldown, login, HTTP error) stops the run instead of retrying. The run can be
//! cancelled between searches. Results are cached per (league, search) for
//! [`CACHE_TTL`], so pricing the same build again, or resuming a cancelled run, only
//! searches what is missing. With trade pricing off, only uniques are priced.
//!
//! Resume ([`PriceMode::Missing`]): given the last result of the same build and league,
//! a run reuses every tier that was priced or failed for good and only searches the tiers
//! left `pending` (stopped run) or `trade_disabled` (trade was off). The last result is
//! saved on disk by the app ([`saved`]), so this works after a restart too.

pub mod saved;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use item_parser::{Item, Rarity};
use serde::{Deserialize, Serialize};

use crate::filters::{RangeFilter, StatFilter, TradeFilters, TradeRarity};
use crate::trade::query;
use crate::{Error, Pricer, Quote, RareOptions, RareRequest, RareSearch, Snapshot};

/// How long a build cost search result is reused.
pub(crate) const CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const CACHE_CAP: usize = 512;
/// Listings per tier: one fetch returns at most 10.
const LISTINGS: u8 = 10;
/// A rate limit wait longer than this stops the run instead of waiting.
const MAX_WAIT: Duration = Duration::from_secs(300);
/// Waits are slept in steps of this, so a cancel is noticed quickly.
const WAIT_STEP: Duration = Duration::from_millis(250);

/// Budget keeps at most this many stats.
pub(crate) const BUDGET_MAX_STATS: usize = 3;
/// The robust price is the n-th cheapest valid listing (a low percentile of the 10 one fetch
/// returns): it never rests on one seller, and for two searches where one matches a subset
/// of the other's listings, the stricter never comes out cheaper.
pub const ROBUST_RANK: usize = 3;
/// The price above this many times the cheapest valid listing: the sample is too
/// scattered to trust ([`Doubt::Scattered`]).
pub const SCATTER: f64 = 10.0;
/// Fewer valid listings than this: the price is doubtful ([`Doubt::FewListings`]).
pub const MIN_LISTINGS: u32 = 3;
/// A price above [`sanity_cap`] needs at least this many valid listings to count.
pub const STRONG_LISTINGS: u32 = 8;
/// A listing below this share of the sample's median is a price fixer's (or a mistake),
/// dropped from the cheap end, at most half of the sample.
pub const FIXER_RATIO: f64 = 0.35;

/// Minimum per stat, as a fraction of the item's value, for each tier.
pub(crate) const BUDGET_MIN: f64 = 0.7;
pub(crate) const RECOMMENDED_MIN: f64 = 0.9;
pub(crate) const IDEAL_MIN: f64 = 1.1;

/// One equipped item of the build.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildSlot {
    /// PoB slot names, canonical first (e.g. `["Weapon 1", "Weapon 1 Swap"]`).
    pub slots: Vec<String>,
    pub item: Item,
}

/// Price tier of a slot.
///
/// For a trade search, starting from the item's matched stats (pseudo totals for
/// resistances, life, mana and attributes, then the other matched lines), every bound is
/// a minimum only (a better roll still fits the build) and:
///
/// - **Budget:** only the main mods: pseudo totals and explicit stats, at most
///   [`BUDGET_MAX_STATS`] of them, pseudo totals first; minimum 70% of the item's value.
///   Implicit, rune and enchant stats searched on their own are dropped, but the pseudo
///   totals still sum every line behind them, implicit and rune lines included.
/// - **Recommended:** every matched stat, minimum 90% of the item's value (the item as
///   PoB has it, with some room for rolls).
/// - **Ideal:** every matched stat, minimum 110% of the item's value.
///
/// Whole values round down for budget and recommended and up for ideal. Stats without a
/// value, or with a negative one (the "reduced" wording), are searched without bounds.
/// Weapons are searched by their exact base type in every tier. Uniques use one poe2scout
/// price for all three tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Budget,
    Recommended,
    Ideal,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Budget, Tier::Recommended, Tier::Ideal];
}

/// One value per tier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PerTier<T> {
    pub budget: T,
    pub recommended: T,
    pub ideal: T,
}

impl<T> PerTier<T> {
    pub fn from_fn(mut f: impl FnMut(Tier) -> T) -> Self {
        Self {
            budget: f(Tier::Budget),
            recommended: f(Tier::Recommended),
            ideal: f(Tier::Ideal),
        }
    }

    pub fn get(&self, tier: Tier) -> &T {
        match tier {
            Tier::Budget => &self.budget,
            Tier::Recommended => &self.recommended,
            Tier::Ideal => &self.ideal,
        }
    }

    pub fn get_mut(&mut self, tier: Tier) -> &mut T {
        match tier {
            Tier::Budget => &mut self.budget,
            Tier::Recommended => &mut self.recommended,
            Tier::Ideal => &mut self.ideal,
        }
    }
}

/// Knobs for one build price run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildCostOptions {
    /// Trade pricing is on in the settings. Off: only uniques are priced.
    pub trade_enabled: bool,
}

/// What a "Price this build" click prices.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceMode {
    /// Every slot again (finished searches still come from the 30-minute cache).
    #[default]
    All,
    /// Only the tiers the last result of the same build and league left `pending` or
    /// `trade_disabled`; the rest is kept as it was.
    Missing,
}

/// Progress of a build price run, for the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BuildProgress {
    /// The trade search for a slot is next (`done` of `total` searches finished).
    Searching {
        slot: String,
        tier: Tier,
        done: usize,
        total: usize,
    },
    /// Waiting for the rate limiter before the next search.
    Waiting {
        wait_secs: u64,
        done: usize,
        total: usize,
    },
}

/// Where a slot's price comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    Poe2scout,
    Trade,
    /// Not priced (unparsed item, unsupported rarity).
    None,
}

/// The price of one tier of one slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TierOutcome {
    Priced {
        /// In `unit` (divines above one divine, as in the price check).
        value: f64,
        unit: String,
        /// `value` in [`BuildCost::unit`]; `None` when it can't be converted.
        base: Option<f64>,
        /// Trade: valid listings the robust price is based on. poe2scout: daily volume.
        listings: Option<u32>,
        /// Trade search or poe2scout page.
        url: Option<String>,
        /// When the price was fetched (Unix seconds); `None` in results saved before
        /// timestamps were kept.
        #[serde(default)]
        at: Option<u64>,
        /// Trade: the cheapest valid listing, in `unit` (price fixers dropped); `None` for
        /// poe2scout and in results saved before it was kept.
        #[serde(default)]
        low: Option<f64>,
    },
    /// No price (no listings, no poe2scout entry, no matching mods...). `transient`: the
    /// failure may go away by itself (rates or a source missing for a moment), so
    /// "Price missing only" tries it again; definitive ones (no listings, no matching
    /// mods) are kept as done.
    Failed {
        reason: String,
        #[serde(default)]
        transient: bool,
    },
    /// A trade item while trade pricing is off.
    TradeDisabled,
    /// Not reached: the run was cancelled or stopped first.
    Pending,
}

/// One equipped item and its three prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotCost {
    pub slots: Vec<String>,
    /// Item name, else base type.
    pub name: String,
    pub rarity: Rarity,
    pub source: PriceSource,
    pub tiers: PerTier<TierOutcome>,
    /// Mod lines no trade stat matched; left out of every tier.
    #[serde(default)]
    pub skipped_mods: Vec<String>,
    /// Each tier's trusted price in [`BuildCost::unit`], as shown and summed: the tier's
    /// own search's price; `None` when the tier is not priced, its currency can't be
    /// converted, or the price is doubtful ([`SlotCost::doubt`]). Derived by
    /// [`BuildCost::settle`].
    #[serde(default)]
    pub price: PerTier<Option<f64>>,
    /// The item's level for the sanity bounds ([`sanity_cap`]): its level requirement or
    /// item level, the higher; `None` when unknown (results saved before it was kept).
    #[serde(default)]
    pub level: Option<u32>,
    /// Why a priced tier is doubtful (shown with "?", left out of `price` and the totals).
    /// Derived by [`BuildCost::settle`].
    #[serde(default)]
    pub doubt: PerTier<Option<Doubt>>,
}

/// Why a trade price is not trusted: shown with "?" and its value in the tip, never summed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doubt {
    /// Fewer than [`MIN_LISTINGS`] valid listings.
    FewListings,
    /// Above [`sanity_cap`] for the item's level and rarity, with fewer than
    /// [`STRONG_LISTINGS`] listings.
    AboveLevel,
    /// More than [`SCATTER`] times the cheapest valid listing: a lone dear listing over a
    /// few cheap ones.
    Scattered,
    /// Cheaper than a looser tier of the same slot: a stricter search matches a subset of
    /// the looser one's listings, so its sample is price fixers.
    BelowLooser,
}

/// Highest believable price, in divines, of a non-unique item of `level` (see
/// [`SlotCost::level`]) and `rarity` without a strong signal; `None` = no bound (endgame
/// items, unknown level, uniques).
pub fn sanity_cap(level: Option<u32>, rarity: Rarity) -> Option<f64> {
    let level = level?;
    match rarity {
        Rarity::Rare => match level {
            0..=20 => Some(2.0),
            21..=40 => Some(10.0),
            41..=60 => Some(50.0),
            _ => None,
        },
        Rarity::Magic => match level {
            0..=40 => Some(1.0),
            41..=60 => Some(10.0),
            _ => None,
        },
        Rarity::Normal => match level {
            0..=40 => Some(0.5),
            41..=60 => Some(5.0),
            _ => None,
        },
        _ => None,
    }
}

/// The level the sanity bounds use: the level requirement or the item level (above 1,
/// which is what an export without one gets), the higher.
pub(crate) fn sanity_level(item: &Item) -> Option<u32> {
    let req = item.requirements.level.filter(|l| *l > 0);
    let ilvl = item.item_level.filter(|l| *l > 1);
    match (req, ilvl) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// A robust trade price: see [`robust_price`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RobustPrice {
    pub value: f64,
    /// The cheapest valid listing.
    pub low: f64,
    /// Valid listings (after dropping the price fixers).
    pub used: u32,
    /// Listings dropped as price fixers.
    pub dropped: u32,
}

/// The price of a listing sample (any order, one currency): listings below
/// [`FIXER_RATIO`] of the median dropped from the cheap end (at most half), then the
/// [`ROBUST_RANK`]-th cheapest of the rest (the most expensive when fewer). `None` when
/// nothing is left.
pub fn robust_price(samples: &[f64]) -> Option<RobustPrice> {
    let mut sorted: Vec<f64> = samples
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let len = sorted.len();
    let median = if len % 2 == 1 {
        sorted[len / 2]
    } else {
        (sorted[len / 2 - 1] + sorted[len / 2]) / 2.0
    };
    let dropped = sorted
        .iter()
        .take_while(|v| **v < median * FIXER_RATIO)
        .count()
        .min(len / 2);
    let valid = &sorted[dropped..];
    let value = valid[ROBUST_RANK.min(valid.len()) - 1];
    Some(RobustPrice {
        value,
        low: valid[0],
        used: u32::try_from(valid.len()).unwrap_or(u32::MAX),
        dropped: u32::try_from(dropped).unwrap_or(u32::MAX),
    })
}

/// Why a tier's price is doubtful, if it is: only trade prices are checked.
fn doubt_of(
    source: PriceSource,
    rarity: Rarity,
    level: Option<u32>,
    outcome: &TierOutcome,
    divine: Option<f64>,
) -> Option<Doubt> {
    let TierOutcome::Priced {
        value,
        base,
        listings,
        low,
        ..
    } = outcome
    else {
        return None;
    };
    if source != PriceSource::Trade {
        return None;
    }
    let n = listings.unwrap_or(0);
    if n < MIN_LISTINGS {
        return Some(Doubt::FewListings);
    }
    if low.is_some_and(|low| low > 0.0 && *value > SCATTER * low) {
        return Some(Doubt::Scattered);
    }
    if let (Some(cap), Some(divine), Some(base)) = (sanity_cap(level, rarity), divine, base)
        && base / divine > cap
        && n < STRONG_LISTINGS
    {
        return Some(Doubt::AboveLevel);
    }
    None
}

/// Sum of one tier over the slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct TierTotal {
    /// The tier's own sum, over the slots it has a trusted price for
    /// ([`SlotCost::price`]), in [`BuildCost::unit`]. Each tier is priced by its own
    /// searches; the view shows each with its own `missing`.
    pub value: f64,
    /// Slots left out of `value`: not priced, in a currency that can't be converted, or
    /// doubtful (`doubtful` of them).
    pub missing: usize,
    /// Slots left out of `value` because their price is doubtful ([`Doubt`]).
    #[serde(default)]
    pub doubtful: usize,
}

/// A build's price: per slot and in total.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildCost {
    pub league: Option<String>,
    /// poe2scout base currency (e.g. "Exalted Orb") of the totals and of every `base`;
    /// `None` when poe2scout is unavailable (then there is no total).
    pub unit: Option<String>,
    /// Base currency per Divine Orb, to show large totals in divines.
    pub divine_price: Option<f64>,
    pub slots: Vec<SlotCost>,
    pub totals: PerTier<TierTotal>,
    pub trade_enabled: bool,
    /// Trade searches sent in this run (cached results are not counted).
    pub searches: usize,
    /// Why the run ended early: `"cancelled"`, or the error that stopped it. Slots not
    /// reached are [`TierOutcome::Pending`].
    pub stopped: Option<String>,
    /// `stopped` as a code for the overlay's language: `cost_cancelled`, or a pricing
    /// error as `error.<code>`.
    #[serde(default)]
    pub stopped_text: Option<domain::Text>,
    /// When the run ended (Unix seconds); 0 in results saved before it was kept.
    #[serde(default)]
    pub priced_at: u64,
    /// Tier prices (one per slot and tier) kept from the last result by a
    /// [`PriceMode::Missing`] run.
    #[serde(default)]
    pub reused: usize,
    /// Slots with a trusted price in all three tiers. Derived by [`BuildCost::settle`].
    #[serde(default)]
    pub compared_slots: usize,
    /// The newest price in the result (Unix seconds); with
    /// [`BuildCost::oldest_price_at`], the time the prices span. Derived.
    #[serde(default)]
    pub newest_price_at: Option<u64>,
    /// The prices come from different runs: tiers kept from an earlier run, or prices
    /// [`CACHE_TTL`] or more apart. The view marks the comparison. Derived.
    #[serde(default)]
    pub mixed_runs: bool,
}

impl BuildCost {
    /// Derives what the view and the totals read from the tier outcomes: which prices are
    /// doubtful ([`SlotCost::doubt`]: too few listings, a scattered sample, above
    /// [`sanity_cap`] without a strong signal, or a stricter tier cheaper than a looser
    /// one), each slot's trusted [`SlotCost::price`] (each tier its own search's price,
    /// never lowered or raised to another tier's), each tier's own total with its own
    /// missing slots, and whether the prices come from different runs. Called at the end
    /// of every run and on every saved result read back, so an older file gets the same
    /// rules.
    pub fn settle(&mut self) {
        let divine = self.divine_price.filter(|d| d.is_finite() && *d > 0.0);
        for slot in &mut self.slots {
            let doubt = PerTier::from_fn(|t| {
                doubt_of(
                    slot.source,
                    slot.rarity,
                    slot.level,
                    slot.tiers.get(t),
                    divine,
                )
            });
            slot.doubt = doubt;
            slot.price = PerTier::from_fn(|t| match (slot.tiers.get(t), slot.doubt.get(t)) {
                (TierOutcome::Priced { base, .. }, None) => base.filter(|b| b.is_finite()),
                _ => None,
            });
            // From the loosest tier up: a stricter search matches a subset of a looser one's
            // listings, so its robust price can't be lower when both looked at the same
            // market; when it is, its sample is the price fixers the looser one dropped.
            // Only between robust prices (`low` kept: a median saved before is no floor)
            // fetched within one cache window of each other (a market that moved between
            // two runs is no evidence either).
            let mut floors: Vec<(f64, u64)> = Vec::new();
            for tier in Tier::ALL {
                let Some(own) = *slot.price.get(tier) else {
                    continue;
                };
                let robust_at = match slot.tiers.get(tier) {
                    TierOutcome::Priced {
                        low: Some(_),
                        at: Some(at),
                        ..
                    } => Some(*at),
                    _ => None,
                };
                let Some(at) = robust_at else {
                    continue;
                };
                let below = floors
                    .iter()
                    .any(|(f, f_at)| own < *f && f_at.abs_diff(at) < CACHE_TTL.as_secs());
                if below {
                    *slot.price.get_mut(tier) = None;
                    *slot.doubt.get_mut(tier) = Some(Doubt::BelowLooser);
                    continue;
                }
                floors.push((own, at));
            }
        }

        self.compared_slots = self
            .slots
            .iter()
            .filter(|s| Tier::ALL.iter().all(|t| s.price.get(*t).is_some()))
            .count();
        self.totals = PerTier::from_fn(|tier| {
            let mut total = TierTotal::default();
            for slot in &self.slots {
                match slot.price.get(tier) {
                    Some(v) => total.value += v,
                    None => {
                        total.missing += 1;
                        if slot.doubt.get(tier).is_some() {
                            total.doubtful += 1;
                        }
                    }
                }
            }
            total
        });

        let times = || {
            self.slots
                .iter()
                .flat_map(|s| Tier::ALL.map(|t| s.tiers.get(t)))
                .filter_map(|o| match o {
                    TierOutcome::Priced { at, .. } => *at,
                    _ => None,
                })
        };
        self.newest_price_at = times().max();
        let spread = times()
            .min()
            .zip(self.newest_price_at)
            .map_or(0, |(old, new)| new.saturating_sub(old));
        self.mixed_runs = self.reused > 0 || spread >= CACHE_TTL.as_secs();
    }

    /// Whether some tier is still to be priced: not reached (`pending`) or skipped because
    /// trade was off while it is on now. What "Price missing only" would search.
    pub fn has_missing(&self, trade_enabled: bool) -> bool {
        self.slots.iter().any(|s| {
            Tier::ALL
                .iter()
                .any(|t| is_missing(s.tiers.get(*t), trade_enabled))
        })
    }

    /// The oldest price in the result (Unix seconds), else when the run ended. Prices
    /// older than [`CACHE_TTL`] are stale: still shown, marked as such.
    pub fn oldest_price_at(&self) -> Option<u64> {
        self.slots
            .iter()
            .flat_map(|s| Tier::ALL.map(|t| s.tiers.get(t).clone()))
            .filter_map(|o| match o {
                TierOutcome::Priced { at, .. } => at,
                _ => None,
            })
            .min()
            .or(Some(self.priced_at).filter(|at| *at > 0))
    }

    /// Whether the result is older than the 30-minute cache rule at `now` (Unix seconds).
    pub fn is_stale(&self, now: u64) -> bool {
        self.oldest_price_at()
            .is_none_or(|at| now.saturating_sub(at) >= CACHE_TTL.as_secs())
    }
}

/// A tier "Price missing only" searches again.
fn is_missing(outcome: &TierOutcome, trade_enabled: bool) -> bool {
    match outcome {
        TierOutcome::Pending => true,
        TierOutcome::TradeDisabled => trade_enabled,
        TierOutcome::Failed { transient, .. } => *transient,
        TierOutcome::Priced { .. } => false,
    }
}

/// Now, in Unix seconds.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Build cost results per (league, listing count + search body).
/// The quote keeps the Unix time it was fetched at.
#[derive(Default)]
pub(crate) struct Cache(Mutex<HashMap<(String, String), Cached>>);

/// When a quote was stored (for the TTL), its Unix time (for the UI) and the quote.
type Cached = (Instant, u64, Quote);

impl Cache {
    fn get(&self, key: &(String, String)) -> Option<(u64, Quote)> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(key)
            .filter(|(at, _, _)| at.elapsed() < CACHE_TTL)
            .map(|(_, unix, q)| (*unix, q.clone()))
    }

    fn put(&self, key: (String, String), unix: u64, quote: Quote) {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.retain(|_, (at, _, _)| at.elapsed() < CACHE_TTL);
        if map.len() >= CACHE_CAP {
            map.clear();
        }
        map.insert(key, (Instant::now(), unix, quote));
    }
}

/// One trade search: the tiers of one slot that share it.
struct Job {
    slot: usize,
    tiers: Vec<Tier>,
    filters: TradeFilters,
    key: (String, String),
}

impl Pricer {
    /// Prices every slot of a build in three tiers. Call only on the player's explicit
    /// click: trade searches run one at a time through the rate limiter, waiting when it
    /// asks to (reported through `progress`), stopping on any refusal and when `cancel` is
    /// set. Never retries a request.
    pub async fn price_build(
        &self,
        slots: &[BuildSlot],
        options: BuildCostOptions,
        cancel: &AtomicBool,
        progress: &(dyn Fn(BuildProgress) + Send + Sync),
    ) -> BuildCost {
        self.price_build_resuming(slots, options, None, cancel, progress)
            .await
    }

    /// [`Pricer::price_build`] that keeps what `previous` (the last result of the same
    /// build) already has: with a `previous` of the same league, every tier priced or
    /// failed for good is reused and only the missing ones are searched (see
    /// [`PriceMode::Missing`]). Uniques are always priced again (poe2scout, no trade
    /// request). A `previous` of another league is ignored.
    pub async fn price_build_resuming(
        &self,
        slots: &[BuildSlot],
        options: BuildCostOptions,
        previous: Option<&BuildCost>,
        cancel: &AtomicBool,
        progress: &(dyn Fn(BuildProgress) + Send + Sync),
    ) -> BuildCost {
        // A league set in Settings that the trade site no longer lists is never searched
        // (checked again on the trade site first: the cached list may predate the league).
        self.check_trade_league(false).await;
        let snapshot = self.rates().await;
        let rates = snapshot.as_deref();
        let league = self.league(rates);
        let previous = previous.filter(|p| same_league(p.league.as_deref(), league.as_deref()));
        let mut reused = 0;

        let mut out: Vec<SlotCost> = Vec::with_capacity(slots.len());
        let mut jobs: Vec<Job> = Vec::new();
        let mut stopped: Option<(String, domain::Text)> = None;

        for (index, slot) in slots.iter().enumerate() {
            let mut cost = SlotCost {
                slots: slot.slots.clone(),
                name: slot
                    .item
                    .name
                    .clone()
                    .unwrap_or_else(|| slot.item.base_type.clone()),
                rarity: slot.item.rarity,
                source: PriceSource::None,
                tiers: PerTier::from_fn(|_| TierOutcome::Pending),
                skipped_mods: Vec::new(),
                price: PerTier::default(),
                level: sanity_level(&slot.item),
                doubt: PerTier::default(),
            };
            match slot.item.rarity {
                Rarity::Unique => {
                    cost.source = PriceSource::Poe2scout;
                    let outcome = unique_outcome(rates, &slot.item);
                    cost.tiers = PerTier::from_fn(|_| outcome.clone());
                }
                Rarity::Normal | Rarity::Magic | Rarity::Rare => {
                    cost.source = PriceSource::Trade;
                    let kept = previous.and_then(|p| same_slot(p, &cost));
                    if !options.trade_enabled {
                        // Tiers priced before (trade was on then) stay; the rest is off.
                        cost.tiers = PerTier::from_fn(|t| match kept.map(|k| k.tiers.get(t)) {
                            Some(o) if !is_missing(o, true) => {
                                reused += 1;
                                rebased(rates, o)
                            }
                            _ => TierOutcome::TradeDisabled,
                        });
                        if let Some(k) = kept {
                            cost.skipped_mods = k.skipped_mods.clone();
                        }
                    } else if let Some(kept) = kept.filter(|kept| {
                        Tier::ALL
                            .iter()
                            .all(|t| !is_missing(kept.tiers.get(*t), true))
                    }) {
                        // Every tier is done: nothing to plan (planning may need the
                        // trade stat list).
                        cost.tiers = PerTier::from_fn(|t| rebased(rates, kept.tiers.get(t)));
                        cost.skipped_mods = kept.skipped_mods.clone();
                        reused += 3;
                    } else if stopped.is_none() && cancel.load(Ordering::SeqCst) {
                        stopped = Some(cancelled());
                    } else if stopped.is_none() {
                        match self.plan_slot(index, slot, league.as_deref()).await {
                            Ok((slot_jobs, skipped)) => {
                                cost.skipped_mods = skipped;
                                for job in slot_jobs {
                                    let done = kept.filter(|k| {
                                        job.tiers.iter().all(|t| !is_missing(k.tiers.get(*t), true))
                                    });
                                    match done {
                                        Some(k) => {
                                            for tier in &job.tiers {
                                                *cost.tiers.get_mut(*tier) =
                                                    rebased(rates, k.tiers.get(*tier));
                                                reused += 1;
                                            }
                                        }
                                        None => jobs.push(job),
                                    }
                                }
                            }
                            Err(e) if stops_the_run(&e) => stopped = Some(stop_by(&e)),
                            Err(e) => {
                                let failed = failed(&e);
                                cost.tiers = PerTier::from_fn(|_| failed.clone());
                            }
                        }
                    }
                }
                _ => {
                    cost.tiers = PerTier::from_fn(|_| TierOutcome::Failed {
                        reason: "not priced".into(),
                        transient: false,
                    });
                }
            }
            out.push(cost);
        }

        let total = jobs.len();
        let mut searches = 0;
        'jobs: for (done, job) in jobs.iter().enumerate() {
            if stopped.is_some() {
                break;
            }
            let Some(league) = league.as_deref() else {
                stopped = Some(stop_by(&Error::NoLeague));
                break;
            };
            let quote = match self.build_cache.get(&job.key) {
                Some(cached) => Ok(cached),
                None => {
                    loop {
                        if cancel.load(Ordering::SeqCst) {
                            stopped = Some(cancelled());
                            break 'jobs;
                        }
                        let wait = self.rare.ready_in();
                        if wait.is_zero() {
                            break;
                        }
                        if wait > MAX_WAIT {
                            stopped = Some(stop_by(&Error::RateLimited {
                                wait_secs: round_up(wait),
                            }));
                            break 'jobs;
                        }
                        progress(BuildProgress::Waiting {
                            wait_secs: round_up(wait),
                            done,
                            total,
                        });
                        tokio::time::sleep(wait.min(WAIT_STEP)).await;
                    }
                    progress(BuildProgress::Searching {
                        slot: out[job.slot].slots.first().cloned().unwrap_or_default(),
                        tier: job.tiers[0],
                        done,
                        total,
                    });
                    searches += 1;
                    let result = self
                        .rare
                        .quote(RareRequest {
                            search: RareSearch::Filters(&job.filters),
                            league,
                            rates,
                            options: RareOptions {
                                listings: LISTINGS,
                                ..RareOptions::default()
                            }
                            .clamped(),
                        })
                        .await;
                    let now = now_secs();
                    if let Ok(quote) = &result {
                        self.build_cache.put(job.key.clone(), now, quote.clone());
                    }
                    result.map(|q| (now, q))
                }
            };
            let outcome = match quote {
                Ok((at, quote)) => priced(rates, &quote, at),
                Err(e) if stops_the_run(&e) => {
                    stopped = Some(stop_by(&e));
                    break;
                }
                Err(e) => failed(&e),
            };
            for tier in &job.tiers {
                *out[job.slot].tiers.get_mut(*tier) = outcome.clone();
            }
        }
        let mut cost = BuildCost {
            league,
            unit: rates.map(|s| s.unit.clone()),
            divine_price: rates.and_then(|s| s.divine_price),
            slots: out,
            totals: PerTier::default(),
            trade_enabled: options.trade_enabled,
            searches,
            stopped_text: stopped.as_ref().map(|s| s.1.clone()),
            stopped: stopped.map(|s| s.0),
            priced_at: now_secs(),
            reused,
            compared_slots: 0,
            newest_price_at: None,
            mixed_runs: false,
        };
        cost.settle();
        cost
    }

    /// The trade searches of one slot (one per distinct tier search) and its skipped lines.
    async fn plan_slot(
        &self,
        index: usize,
        slot: &BuildSlot,
        league: Option<&str>,
    ) -> Result<(Vec<Job>, Vec<String>), Error> {
        let league = league.ok_or(Error::NoLeague)?;
        let canonical = slot.slots.first().map(String::as_str).unwrap_or_default();
        let mut item = slot.item.clone();
        if item.item_class.is_none() {
            item.item_class = item_class(canonical, &item.base_type).map(str::to_string);
        }
        let weapon = canonical.starts_with("Weapon");
        // A magic item's base line still carries its affixes ("Heavy Maul of the Bear"),
        // so it can't be searched by base type: without a category it would match any
        // item class.
        if weapon && item.rarity == Rarity::Magic && item.item_class.is_none() {
            return Err(Error::NotTradeable);
        }
        let search = self.rare.filters(&item, RareOptions::default()).await?;

        let mut jobs: Vec<Job> = Vec::new();
        for tier in Tier::ALL {
            let mut filters = tier_filters(&search.filters, tier);
            if weapon && item.rarity != Rarity::Magic && filters.base_type.is_none() {
                filters.base_type = Some(item.base_type.clone());
            }
            let body = query::body(&filters)?.to_string();
            let key = (league.to_string(), format!("{LISTINGS}:{body}"));
            match jobs.iter_mut().find(|j| j.key == key) {
                Some(job) => job.tiers.push(tier),
                None => jobs.push(Job {
                    slot: index,
                    tiers: vec![tier],
                    filters,
                    key,
                }),
            }
        }
        Ok((jobs, search.skipped))
    }
}

/// The trade filters of one tier, from the item's default search (see [`Tier`]).
pub(crate) fn tier_filters(default: &TradeFilters, tier: Tier) -> TradeFilters {
    let mut filters = default.clone();
    filters.item_level.enabled = false;
    filters.quality.enabled = false;
    filters.corrupted.enabled = false;

    let factor = match tier {
        Tier::Budget => BUDGET_MIN,
        Tier::Recommended => RECOMMENDED_MIN,
        Tier::Ideal => IDEAL_MIN,
    };
    for stat in &mut filters.stats {
        stat.max = None;
        stat.min = stat
            .value
            .filter(|v| *v > 0.0)
            .map(|v| scaled(v, factor, tier == Tier::Ideal));
    }

    if tier == Tier::Budget {
        keep_main_stats(&mut filters);
    }
    filters
}

/// Budget's stat choice: the first [`BUDGET_MAX_STATS`] enabled pseudo totals and
/// explicit stats (pseudo totals come first in the default search); an item with only
/// implicits or runes keeps its first stat.
fn keep_main_stats(filters: &mut TradeFilters) {
    let main = |id: &str| id.starts_with("pseudo.") || id.starts_with("explicit.");
    // Pseudo totals come first in the default search, so "first N main" keeps them.
    let keep: Vec<usize> = filters
        .stats
        .iter()
        .enumerate()
        .filter(|(_, s)| s.enabled && main(&s.id))
        .map(|(i, _)| i)
        .take(BUDGET_MAX_STATS)
        .collect();
    // An item with only implicits or runes keeps its first stat.
    let keep = if keep.is_empty() {
        filters
            .stats
            .iter()
            .position(|s| s.enabled)
            .into_iter()
            .collect()
    } else {
        keep
    };
    for (i, stat) in filters.stats.iter_mut().enumerate() {
        stat.enabled = keep.contains(&i);
    }
}

/// Lowest share of the finished build's values a levelling item is searched with.
pub const PROGRESSION_MIN_FRACTION: f64 = 0.2;

/// Share of the finished item's values to look for at `level` on the way to a build of
/// `build_level`: the share of the levels done, between [`PROGRESSION_MIN_FRACTION`] and
/// the budget tier's [`BUDGET_MIN`] (at the build's level the progression item is the
/// budget tier).
pub fn progression_fraction(level: u32, build_level: u32) -> f64 {
    let share = f64::from(level) / f64::from(build_level.max(1));
    share.clamp(PROGRESSION_MIN_FRACTION, BUDGET_MIN)
}

/// One stat the gear progression searches: the stat key (a pseudo total's text such as
/// "+# total maximum Life", else the line's template) and its minimum. The guide's
/// selection (`upgrades::progression`, the same list its "Now" text shows) is passed in,
/// so the search and the text never disagree.
pub type ProgressionStat = (String, Option<f64>);

/// The gear progression's trade search for a slot (`docs/architecture.md`, "Build
/// guide"): exactly `wanted` (in its order, at most [`BUDGET_MAX_STATS`], with its
/// minimums), any base of the item class (no base type, so cheap bases match), rare or
/// magic, and at most `level` as the character level requirement. Without `wanted`, the
/// budget tier's stats at `fraction` of the finished item's values.
pub(crate) fn progression_filters(
    default: &TradeFilters,
    level: u32,
    fraction: f64,
    wanted: &[ProgressionStat],
) -> TradeFilters {
    let mut filters = default.clone();
    filters.item_level.enabled = false;
    filters.quality.enabled = false;
    filters.corrupted.enabled = false;
    for stat in &mut filters.stats {
        stat.max = None;
        stat.min = stat
            .value
            .filter(|v| *v > 0.0)
            .map(|v| scaled(v, fraction, false));
    }
    // Never a search with no stat: when none of the wanted stats matches a filter, the
    // budget tier's choice.
    if wanted.is_empty() || !select_wanted(&mut filters, wanted) {
        keep_main_stats(&mut filters);
    }
    filters.rarity = TradeRarity::Nonunique;
    // Any base the character can wear; the base type stays only when there is no
    // category (it would match every item class) or no stat to search by.
    if filters.category.is_some() && filters.stats.iter().any(|s| s.enabled) {
        filters.base_type = None;
    }
    filters.required_level = RangeFilter {
        enabled: true,
        min: None,
        max: Some(f64::from(level)),
    };
    filters
}

/// Enables the filters that match `wanted` (by key, in its order, first
/// [`BUDGET_MAX_STATS`]) with its minimums, moves them to the front, and disables the rest.
/// `false` (filters untouched) when none matches.
fn select_wanted(filters: &mut TradeFilters, wanted: &[ProgressionStat]) -> bool {
    let mut chosen: Vec<StatFilter> = Vec::new();
    for (key, min) in wanted.iter().take(BUDGET_MAX_STATS) {
        let want = stat_key(key);
        let Some(pos) = filters
            .stats
            .iter()
            .position(|s| s.label.split(" / ").any(|part| stat_key(part) == want))
        else {
            continue;
        };
        let mut stat = filters.stats.remove(pos);
        stat.enabled = true;
        stat.min = *min;
        stat.max = None;
        chosen.push(stat);
    }
    if chosen.is_empty() {
        return false;
    }
    for stat in &mut filters.stats {
        stat.enabled = false;
    }
    chosen.append(&mut filters.stats);
    filters.stats = chosen;
    true
}

/// A stat text as a comparable key: numbers as `#`, lower case, no leading `+`.
fn stat_key(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.trim().trim_start_matches('+').chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            while chars
                .peek()
                .is_some_and(|n| n.is_ascii_digit() || *n == '.')
            {
                chars.next();
            }
            out.push('#');
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out.replace("+#", "#")
}

impl Pricer {
    /// Prices what to wear in a slot at `level` on the way to the build's item
    /// ([`progression_filters`]). Only on the player's click ("Price it" in the guide):
    /// one search and one fetch through the trade rate limiter and cache, like
    /// [`Pricer::search_rare`]. A unique goal is searched as a rare with the unique's main
    /// stats.
    pub async fn price_progression(
        &self,
        slot: &str,
        item: &Item,
        level: u32,
        fraction: f64,
        wanted: &[ProgressionStat],
        options: RareOptions,
    ) -> Result<Quote, Error> {
        let mut item = item.clone();
        if item.item_class.is_none() {
            item.item_class = item_class(slot, &item.base_type).map(str::to_string);
        }
        if item.rarity == Rarity::Unique {
            item.rarity = Rarity::Rare;
        }
        if slot.starts_with("Weapon") && item.rarity == Rarity::Magic && item.item_class.is_none() {
            return Err(Error::NotTradeable);
        }
        let search = self.rare.filters(&item, RareOptions::default()).await?;
        let filters = progression_filters(&search.filters, level, fraction, wanted);
        self.search_rare(&filters, options).await
    }
}

/// `value × factor`, rounded outwards from the item (down, or up when `up`): whole numbers
/// for whole values, else two decimals.
fn scaled(value: f64, factor: f64, up: bool) -> f64 {
    let v = value * factor;
    let round = |x: f64| if up { x.ceil() } else { x.floor() };
    if value.fract() == 0.0 {
        round(v)
    } else {
        round(v * 100.0) / 100.0
    }
}

/// `Item Class:` for a PoB item, which has none: from the slot, and for weapons and
/// off-hands from the base type's last word. `None` when unknown (the search then has no
/// category; weapons are searched by base type anyway).
pub(crate) fn item_class(slot: &str, base_type: &str) -> Option<&'static str> {
    let base = base_type.to_ascii_lowercase();
    if base.contains("life flask") {
        return Some("Life Flasks");
    }
    if base.contains("mana flask") {
        return Some("Mana Flasks");
    }
    let by_slot = match slot {
        "Helmet" => Some("Helmets"),
        "Body Armour" => Some("Body Armours"),
        "Gloves" => Some("Gloves"),
        "Boots" => Some("Boots"),
        "Amulet" => Some("Amulets"),
        "Belt" => Some("Belts"),
        "Flask 1" => Some("Life Flasks"),
        "Flask 2" => Some("Mana Flasks"),
        s if s.starts_with("Ring") => Some("Rings"),
        s if s.starts_with("Charm") => Some("Charms"),
        _ => None,
    };
    if by_slot.is_some() || !slot.starts_with("Weapon") {
        return by_slot;
    }
    // Longer names first where one ends with another: "crossbow" before "bow",
    // "quarterstaff" before "staff", "greathammer" before "hammer", "greatclub" before
    // "club".
    const WEAPONS: &[(&str, &str)] = &[
        ("crossbow", "Crossbows"),
        ("quarterstaff", "Quarterstaves"),
        ("greathammer", "Two Hand Maces"),
        ("greatclub", "Two Hand Maces"),
        ("maul", "Two Hand Maces"),
        ("hammer", "One Hand Maces"),
        ("club", "One Hand Maces"),
        ("mace", "One Hand Maces"),
        ("pick", "One Hand Maces"),
        ("star", "One Hand Maces"),
        ("bow", "Bows"),
        ("staff", "Staves"),
        ("wand", "Wands"),
        ("sceptre", "Sceptres"),
        ("spear", "Spears"),
        ("flail", "Flails"),
        ("talisman", "Talismans"),
        ("claw", "Claws"),
        ("dagger", "Daggers"),
        ("quiver", "Quivers"),
        ("focus", "Foci"),
        ("buckler", "Bucklers"),
        // "Shields" searches `armour.shield`, the one category of 1.0's Tower Shields,
        // Crest Shields and Targes too.
        ("shield", "Shields"),
        ("targe", "Shields"),
    ];
    WEAPONS
        .iter()
        .find(|(suffix, _)| base.ends_with(suffix))
        .map(|(_, class)| *class)
}

/// API refusals and transport failures stop the run: the next search would hit the same
/// wall, and retrying is not ours to do.
fn stops_the_run(e: &Error) -> bool {
    matches!(
        e,
        Error::RateLimited { .. }
            | Error::Cooldown { .. }
            | Error::LoginRequired
            | Error::Refused(_)
            | Error::TradeUnavailable(_)
            | Error::TradeUnknownLeague(_)
            | Error::NoLeague
    )
}

/// A failed tier: transient when the cause can go away without the item changing
/// (outages and rates that could not convert the listings); the run-stopping refusals
/// never get here (their tiers stay pending).
fn failed(e: &Error) -> TierOutcome {
    TierOutcome::Failed {
        reason: e.to_string(),
        transient: matches!(
            e,
            Error::ScoutUnavailable(_) | Error::TradeUnavailable(_) | Error::NoConvertibleListings
        ),
    }
}

fn unique_outcome(rates: Option<&Snapshot>, item: &Item) -> TierOutcome {
    let Some(snap) = rates else {
        return TierOutcome::Failed {
            reason: "poe2scout is unavailable".into(),
            transient: true,
        };
    };
    match snap.quote(item) {
        Some(quote) => priced(rates, &quote, now_secs()),
        None => TierOutcome::Failed {
            reason: "No price data for this item yet".into(),
            transient: false,
        },
    }
}

/// A tier's outcome from a quote: a trade quote's robust price over its listings
/// ([`robust_price`]), else the quote's own value (poe2scout).
fn priced(rates: Option<&Snapshot>, quote: &Quote, at: u64) -> TierOutcome {
    let (value, listings, low) = match robust_price(&quote.samples) {
        Some(r) => (r.value, Some(r.used), Some(r.low)),
        None => (quote.value, quote.volume, None),
    };
    TierOutcome::Priced {
        value,
        unit: quote.unit.clone(),
        base: rates.and_then(|s| s.currency_value(&quote.unit).map(|r| value * r)),
        listings,
        url: quote.source_url.clone(),
        at: Some(at),
        low,
    }
}

/// Leagues compared as poe2scout and the trade site do: ignoring letter case.
pub(crate) fn same_league(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (None, None) => true,
        _ => false,
    }
}

/// The same slot in an earlier result: same PoB slots, name and rarity.
fn same_slot<'a>(previous: &'a BuildCost, slot: &SlotCost) -> Option<&'a SlotCost> {
    previous
        .slots
        .iter()
        .find(|p| p.slots == slot.slots && p.name == slot.name && p.rarity == slot.rarity)
}

/// A kept outcome with its base value converted at today's rates (the listing price in
/// its own currency stays as it was); the old base value when the rates are missing.
fn rebased(rates: Option<&Snapshot>, outcome: &TierOutcome) -> TierOutcome {
    match outcome {
        TierOutcome::Priced {
            value,
            unit,
            base,
            listings,
            url,
            at,
            low,
        } => TierOutcome::Priced {
            value: *value,
            unit: unit.clone(),
            base: rates
                .and_then(|s| s.currency_value(unit).map(|r| value * r))
                .or(*base),
            listings: *listings,
            url: url.clone(),
            at: *at,
            low: *low,
        },
        other => other.clone(),
    }
}

fn round_up(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
}

#[cfg(test)]
mod tests;

/// Why a run ended early, in English (kept in `stopped`) and as a code.
fn stop_by(e: &Error) -> (String, domain::Text) {
    let code = e.code();
    let params: Vec<(&str, String)> = code.params.iter().map(|(k, v)| (*k, v.clone())).collect();
    (
        e.to_string(),
        domain::Text::new(&format!("error.{}", code.code), &params),
    )
}

fn cancelled() -> (String, domain::Text) {
    ("cancelled".into(), domain::Text::new("cost_cancelled", &[]))
}
