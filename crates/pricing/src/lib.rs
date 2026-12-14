//! Price lookups for parsed items.
//!
//! - Currency and uniques: aggregated prices from poe2scout, cached in memory and refreshed
//!   at most once per `Config::refresh`.
//! - Normal, magic and rare items: an optional [`RarePriceSource`] (the PoE 2 trade API in
//!   `trade`, off by default in the app). The rest of the crate only sees the trait, so the
//!   trade code stays isolated and can be dropped without touching anything else.
//! - Build cost: every equipped item of a build in three tiers (`build_cost`), searched
//!   one by one through the same rare source and rate limiter, only on the player's click.

mod build_cost;
mod filters;
mod leagues;
mod ninja;
mod page;
mod scout;
#[cfg(test)]
mod test_server;
mod trade;
mod units;
mod wealth;
// Conversions to the shared domain types (ADR 0009).
mod to_domain;

pub use build_cost::saved::{SavedBuildPrice, SavedBuildPrices, code_hash};
pub use build_cost::{
    BuildCost, BuildCostOptions, BuildProgress, BuildSlot, Doubt, MIN_LISTINGS,
    PROGRESSION_MIN_FRACTION, PerTier, PriceMode, PriceSource, ProgressionStat, ROBUST_RANK,
    RobustPrice, SCATTER, STRONG_LISTINGS, SlotCost, Tier, TierOutcome, TierTotal, now_secs,
    progression_fraction, robust_price, sanity_cap,
};
pub use filters::{GroupFilter, RangeFilter, StatFilter, ToggleFilter, TradeFilters, TradeRarity};
pub use page::{ListedMod, ListingsPage, SellerStatus, TradeListing};
pub use units::{CurrencyRates, PriceLists, UnitPrefs, UnitView};
pub use wealth::{
    CharacterSlots, EquippedSlot, GearSource, GearValue, HeldCount, LeagueGear, LeagueWealth,
    StackMode, WealthLog, WealthSnapshot, run_prices, wealth_currencies,
};

use std::collections::HashMap;

/// English `Item Class:` values and the trade category each one searches (e.g. "Bows" →
/// "weapon.bow"). Also read by `cargo xtask item-text` to map localized category names.
pub fn trade_categories() -> &'static [(&'static str, &'static str)] {
    trade::CATEGORIES
}
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use item_parser::{Item, Rarity};
use serde::Serialize;

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error(
        "no league is selected, and there is not just one current league (two leagues running, or the league list unavailable); select the league in Settings"
    )]
    NoLeague,
    #[error(
        "poe2scout has no prices for the league \"{0}\" yet, which is normal in the first hours of a league; try again later or check the league in Settings"
    )]
    LeagueNotFound(String),
    #[error(
        "poe2scout is unavailable right now ({0}); currency and unique prices come back when it answers again"
    )]
    ScoutUnavailable(String),
    #[error("the trade site is unavailable right now ({0}); try again in a few minutes")]
    TradeUnavailable(String),
    #[error("the trade site does not know the league \"{0}\" (yet); check the league in Settings")]
    TradeUnknownLeague(String),
    #[error("this item is not priced by the trade search")]
    NotTradeable,
    #[error("none of the item's mods match a trade stat")]
    NoMatchingMods { skipped: Vec<String> },
    #[error("no listings found on trade for this item")]
    NoListings,
    #[error("trade listings use currencies that can't be converted")]
    NoConvertibleListings,
    #[error("trade rate limit reached; try again in {wait_secs}s")]
    RateLimited { wait_secs: u64 },
    #[error("trade API unavailable after a failed request; try again in {wait_secs}s")]
    Cooldown { wait_secs: u64 },
    #[error("the trade API asks for a login; exiled never logs in, so rare prices are unavailable")]
    LoginRequired,
    #[error("the trade API refused the request (HTTP {0})")]
    Refused(u16),
    #[error("the trade API rejected the search: {0}")]
    Rejected(String),
    #[error("invalid search filters: {0}")]
    InvalidFilters(String),
    /// A budget or amount that can't be converted between currencies.
    #[error("{0}")]
    Unit(String),
}

/// An [`Error`] as a stable code plus its values, for the UI to show in the player's
/// language (`src/lib/i18n`, keys `error.<code>`); the English `Display` stays for logs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorCode {
    pub code: &'static str,
    pub params: std::collections::BTreeMap<&'static str, String>,
}

impl Error {
    pub fn code(&self) -> ErrorCode {
        let (code, params): (&'static str, Vec<(&'static str, String)>) = match self {
            Self::NoLeague => ("no_league", vec![]),
            Self::LeagueNotFound(l) => ("league_not_found", vec![("league", l.clone())]),
            Self::ScoutUnavailable(d) => ("scout_unavailable", vec![("detail", d.clone())]),
            Self::TradeUnavailable(d) => ("trade_unavailable", vec![("detail", d.clone())]),
            Self::TradeUnknownLeague(l) => ("trade_unknown_league", vec![("league", l.clone())]),
            Self::NotTradeable => ("not_tradeable", vec![]),
            Self::NoMatchingMods { .. } => ("no_matching_mods", vec![]),
            Self::NoListings => ("no_listings", vec![]),
            Self::NoConvertibleListings => ("no_convertible_listings", vec![]),
            Self::RateLimited { wait_secs } => {
                ("rate_limited", vec![("wait", wait_secs.to_string())])
            }
            Self::Cooldown { wait_secs } => ("cooldown", vec![("wait", wait_secs.to_string())]),
            Self::LoginRequired => ("login_required", vec![]),
            Self::Refused(status) => ("refused", vec![("status", status.to_string())]),
            Self::Rejected(d) => ("rejected", vec![("detail", d.clone())]),
            Self::InvalidFilters(d) => ("invalid_filters", vec![("detail", d.clone())]),
            Self::Unit(d) => ("unit", vec![("detail", d.clone())]),
        };
        ErrorCode {
            code,
            params: params.into_iter().collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `None` = the source's current challenge league. Changed at runtime with
    /// [`Pricer::set_league`].
    pub league: Option<String>,
    pub scout_url: String,
    /// Origin of the PoE 2 trade API (`/api/trade2/...`) and site (`/trade2/...`).
    pub trade_url: String,
    pub user_agent: String,
    pub refresh: Duration,
    /// With no league set, how often poe2scout's league list is checked for a new
    /// current league (one small request), so a league start is picked up without
    /// waiting for `refresh` or a restart.
    pub league_check: Duration,
    /// How long a trade search result is reused for the same league and query.
    pub trade_cache_ttl: Duration,
    /// poe.ninja, for exchange-traded stackables.
    pub ninja_url: String,
    /// How long a failed poe.ninja download is left alone before the next check retries.
    pub ninja_retry: Duration,
    /// How long downloaded poe.ninja prices are reused (one request per category after it).
    pub ninja_refresh: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            league: None,
            scout_url: "https://api.poe2scout.com".into(),
            trade_url: "https://www.pathofexile.com".into(),
            user_agent: concat!(
                "exiled/",
                env!("CARGO_PKG_VERSION"),
                " (+https://exiledoverlay.com)"
            )
            .into(),
            refresh: Duration::from_secs(60 * 60),
            league_check: Duration::from_secs(10 * 60),
            trade_cache_ttl: Duration::from_secs(5 * 60),
            ninja_url: "https://poe.ninja".into(),
            ninja_retry: Duration::from_secs(60),
            ninja_refresh: Duration::from_secs(30 * 60),
        }
    }
}

/// A price answer shown to the player.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quote {
    pub source: String,
    pub source_url: Option<String>,
    pub league: String,
    /// Price of one unit, in `unit`.
    pub value: f64,
    pub unit: String,
    /// poe2scout: lowest/highest daily price over the last week. Trade: cheapest/most
    /// expensive of the listings the quote is based on. In `unit`.
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// poe2scout: trade volume for the last day. Trade: number of listings used.
    pub volume: Option<u32>,
    /// Mod lines left out of the trade search because no trade stat matched them.
    /// Always empty for poe2scout and for searches with edited filters.
    pub skipped_mods: Vec<String>,
    /// Trade: the filters the search used, for the player to edit and search again.
    /// `None` for poe2scout.
    pub filters: Option<TradeFilters>,
    /// Icon of the item on GGG's CDN (trade `item.icon`, poe2scout `IconUrl`), when the
    /// source names one. The app fetches it through the icon cache, never directly.
    pub icon: Option<String>,
    /// Unix time the price was fetched: a `poe.ninja` quote from its price cache, a trade
    /// quote answered again from `Pricer::price_rare`'s item results.
    pub fetched_at: Option<u64>,
    /// A stackable shown from poe2scout as an estimate because poe.ninja could not be reached.
    pub ninja_unreachable: bool,
    /// poe.ninja quotes: the exchange pair the price comes from, `"exalted"` (the item's
    /// own Exalted Orb pair) or `"divine"` (the overview's divine price at the divine rate);
    /// `None` for the Divine and Exalted Orbs, priced by the rate itself.
    pub ninja_pair: Option<String>,
    /// Trade quotes: the prices of the listings the quote is based on, cheapest first, in
    /// `unit` (empty for other sources). The build cost takes its robust price from them
    /// (`build_cost::robust_price`); never sent to the view.
    #[serde(skip)]
    pub samples: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Entry {
    pub price: f64,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub volume: Option<u32>,
}

/// All aggregated prices of one league at one point in time.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub league: String,
    /// Name of the base currency prices are expressed in (e.g. "Exalted Orb").
    pub unit: String,
    /// Base currency per Divine Orb.
    pub divine_price: Option<f64>,
    pub(crate) currency: HashMap<String, Entry>,
    pub(crate) uniques: HashMap<String, Entry>,
    /// Icon URL on GGG's CDN, by name (currency, unique, base unit), as poe2scout links them.
    pub(crate) icons: HashMap<String, String>,
}

impl Snapshot {
    /// Looks an item up. Values above one divine are converted to divines.
    pub fn quote(&self, item: &Item) -> Option<Quote> {
        let entry = match item.rarity {
            Rarity::Currency => self.currency.get(&item.base_type),
            Rarity::Unique => self.uniques.get(item.name.as_deref()?),
            Rarity::Gem => self.currency.get(&item.base_type),
            _ => None,
        }?;

        let (scale, unit) = self.display_scale(entry.price, &item.base_type);

        Some(Quote {
            source: "poe2scout".into(),
            source_url: Some("https://poe2scout.com".into()),
            league: self.league.clone(),
            value: entry.price / scale,
            unit,
            low: entry.low.map(|v| v / scale),
            high: entry.high.map(|v| v / scale),
            volume: entry.volume,
            skipped_mods: Vec::new(),
            filters: None,
            icon: self
                .icon(&item.base_type)
                .or_else(|| item.name.as_deref().and_then(|n| self.icon(n)))
                .map(str::to_string),
            fetched_at: None,
            ninja_unreachable: false,
            ninja_pair: None,
            samples: Vec::new(),
        })
    }

    /// Icon URL of a currency or unique (or the base unit), when poe2scout links one.
    pub fn icon(&self, name: &str) -> Option<&str> {
        self.icons.get(name).map(String::as_str)
    }

    /// Price of one unit of a currency (by full name, e.g. "Regal Orb") in `self.unit`.
    pub fn currency_value(&self, name: &str) -> Option<f64> {
        if name == self.unit {
            return Some(1.0);
        }
        if name == "Divine Orb"
            && let Some(div) = self.divine_price.filter(|d| *d > 0.0)
        {
            return Some(div);
        }
        self.currency
            .get(name)
            .map(|e| e.price)
            .filter(|p| *p > 0.0)
    }

    /// Divisor and unit to show `price` (in `self.unit`) with: divines above one divine.
    pub(crate) fn display_scale(&self, price: f64, item_base: &str) -> (f64, String) {
        match self.divine_price {
            Some(div) if div > 0.0 && price >= div && item_base != "Divine Orb" => {
                (div, "Divine Orb".to_string())
            }
            _ => (1.0, self.unit.clone()),
        }
    }
}

/// Boxed future, so [`RarePriceSource`] stays usable as a trait object.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Knobs for one rare price check, set by the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RareOptions {
    /// Each mod value is searched within ±this percent (clamped to 1..=50).
    pub range_pct: u8,
    /// How many of the cheapest listings the quote uses (clamped to 1..=10: the trade
    /// fetch endpoint returns at most 10 listings per call, and we make one call).
    pub listings: u8,
}

impl Default for RareOptions {
    fn default() -> Self {
        Self {
            range_pct: 10,
            listings: 10,
        }
    }
}

impl RareOptions {
    pub fn clamped(self) -> Self {
        Self {
            range_pct: self.range_pct.clamp(1, 50),
            listings: self.listings.clamp(1, 10),
        }
    }
}

/// What a rare lookup searches for.
#[derive(Clone, Copy)]
pub enum RareSearch<'a> {
    /// The item's default search (hotkey price check).
    Item(&'a Item),
    /// Filters the player edited (the "Search again" button).
    Filters(&'a TradeFilters),
    /// A base with the item's fractured mod (crafting): base type, fractured stat, item
    /// level, not corrupted.
    FracturedBase(&'a Item),
    /// The finished item of a craft target, its broadened groups as trade `count` groups
    /// (crafting's "Buy" price).
    Craft(&'a domain::CraftTarget),
}

/// One rare price lookup handed to a [`RarePriceSource`].
pub struct RareRequest<'a> {
    pub search: RareSearch<'a>,
    pub league: &'a str,
    /// Aggregated prices used to convert listing currencies, when available.
    pub rates: Option<&'a Snapshot>,
    pub options: RareOptions,
}

/// The default search for an item, as editable filters, and the lines it leaves out.
/// Sent to the UI with a check that got no price, for the "Edit search" panel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemSearch {
    pub filters: TradeFilters,
    /// Mod lines left out of the search because no trade stat matched them.
    #[serde(rename = "skipped_mods")]
    pub skipped: Vec<String>,
}

/// A price source for items without an aggregated price (normal, magic, rare).
///
/// Implementations make at most one search and one listing fetch per call and never retry.
pub trait RarePriceSource: Send + Sync {
    fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>>;

    /// Loads static data (e.g. the stat list) ahead of the first check.
    fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>>;

    /// The leagues the trade site searches in (its own ids), for the league list. One
    /// request; [`Error::NotTradeable`] for a source without a trade site.
    fn leagues(&self) -> BoxFuture<'_, Result<Vec<String>, Error>> {
        Box::pin(async { Err(Error::NotTradeable) })
    }

    /// Icon URLs of the trade site's static data, by name. Loaded once per session; empty
    /// for a source without a trade site.
    fn static_icons(&self) -> BoxFuture<'_, Result<Arc<HashMap<String, String>>, Error>> {
        Box::pin(async { Ok(Arc::new(HashMap::new())) })
    }

    /// The default search for an item without searching (may load static data such as the
    /// stat list). Used by the build cost to derive its tiers.
    fn filters<'a>(
        &'a self,
        _item: &'a Item,
        _options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        Box::pin(async { Err(Error::NotTradeable) })
    }

    /// [`RarePriceSource::filters`] for the player to edit (the "Filters" button): the
    /// search can always be edited (R-F2-005), so an item whose mods all fail to match still
    /// gets one (its base and category, no stat). Never used to price.
    fn editable_filters<'a>(
        &'a self,
        item: &'a Item,
        options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        self.filters(item, options)
    }

    /// Same as [`RarePriceSource::editable_filters`], but only from data already loaded: never a
    /// request and never a wait. `None` when it can't be built (no stat list loaded) or the
    /// source has no editable search. For the "Edit search" panel
    /// when a check found no price (e.g. no listings).
    fn editable_search(&self, _item: &Item, _options: RareOptions) -> Option<ItemSearch> {
        None
    }

    /// The first page of listings (ten at most) of a search; one search and one fetch at
    /// most, none when the same search was just priced.
    fn listings<'a>(&'a self, _req: RareRequest<'a>) -> BoxFuture<'a, Result<ListingsPage, Error>> {
        Box::pin(async { Err(Error::NotTradeable) })
    }

    /// The next ten listings of a search listed before: one fetch. `None` when the search
    /// is no longer remembered.
    fn more_listings<'a>(
        &'a self,
        _search_id: &'a str,
    ) -> BoxFuture<'a, Result<Option<ListingsPage>, Error>> {
        Box::pin(async { Ok(None) })
    }

    /// The whisper text of a listing of a search listed before.
    fn whisper(&self, _search_id: &str, _listing_id: &str) -> Option<String> {
        None
    }

    /// The trade site page of a search listed before.
    fn trade_page_url(&self, _search_id: &str) -> Option<String> {
        None
    }

    /// Splits a magic item's name line with the base list already in memory (never a
    /// request): see [`item_parser::resolve_magic_base`]. `false` when nothing changed.
    fn resolve_base(&self, _item: &mut Item) -> bool {
        false
    }

    /// How long until one more search and fetch would pass the source's rate limiter;
    /// zero when they would pass now.
    fn ready_in(&self) -> Duration {
        Duration::ZERO
    }
}

/// The only place "Open on trade site" may send the browser.
const TRADE_PAGE_PREFIX: &str = "https://www.pathofexile.com/trade2/";

/// Whether `url` is a page of the official PoE 2 trade site.
pub fn is_trade_page_url(url: &str) -> bool {
    url.starts_with(TRADE_PAGE_PREFIX)
}

/// With no snapshot yet, a failed poe2scout download is not retried by rare checks for
/// this long, so a dead aggregator doesn't stall every trade lookup.
const SCOUT_RETRY: Duration = Duration::from_secs(60);

/// A league of the picker (the trade site's leagues, merged with poe.ninja's and
/// poe2scout's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeagueInfo {
    pub name: String,
    /// The league prices are of while the League setting is blank: true for one league,
    /// whenever any is listed (see `leagues::default_league`).
    pub current: bool,
}

pub struct Pricer {
    config: Config,
    scout: scout::Client,
    rare: Box<dyn RarePriceSource>,
    /// The poe2scout snapshot. Locked only to read or swap it, never across a request.
    cache: std::sync::Mutex<Option<(Instant, Arc<Snapshot>)>>,
    /// One poe2scout refresh at a time (the full download takes seconds), so concurrent
    /// lookups don't download it twice. Held across the requests; `cache` is not.
    refresh_lock: tokio::sync::Mutex<()>,
    /// Bumped on every league change: a download started before it is never stored.
    generation: std::sync::atomic::AtomicU64,
    scout_failed_at: std::sync::Mutex<Option<Instant>>,
    /// The league set by the player; `None` = poe2scout's current league.
    league: std::sync::RwLock<Option<String>>,
    /// When poe2scout's league list is next checked for a new current league; `None` =
    /// at the next lookup.
    league_next_check: std::sync::Mutex<Option<Instant>>,
    /// With no league set: poe2scout's current league as last seen, even when its prices
    /// could not be downloaded yet. Prices of another league are not served then, and
    /// trade searches it.
    detected: std::sync::Mutex<Option<String>>,
    /// The error of the last poe2scout download that left no prices, repeated by
    /// [`Pricer::price`] within `SCOUT_RETRY`.
    last_scout_error: std::sync::Mutex<Option<Error>>,
    /// Build cost results per (league, search body), kept longer than the trade cache so a
    /// cancelled or interrupted build price resumes where it stopped.
    build_cache: build_cost::Cache,
    ninja: ninja::Client,
    pins: std::sync::RwLock<HashMap<(String, String), PricePin>>,
    /// The league list (see [`Pricer::refresh_leagues`]).
    leagues: std::sync::Mutex<LeagueState>,
    /// One league list fetch at a time.
    leagues_lock: tokio::sync::Mutex<()>,
    /// What each item's price check found (`item_key`), with when: a quote for
    /// [`ITEM_PRICED_TTL`], no listings or an error for [`ITEM_FAILED_TTL`]. The same item
    /// pressed again within that is answered from here, with the quote's age; after it, a
    /// press searches again (B3 of the 1.0.2 QA: F2 over the equipped gear ran into the
    /// trade rate limit).
    item_results: std::sync::Mutex<HashMap<u64, (Instant, ItemResult)>>,
    /// Item price checks wait for the trade rate limit one at a time, in press order.
    trade_queue: tokio::sync::Mutex<()>,
    /// Told how many seconds a price check waits for the trade rate limit (0 = done).
    trade_wait_hook: std::sync::Mutex<Option<TradeWaitHook>>,
    /// The league the player had set until the trade site stopped listing it (it ended);
    /// the setting went back to the current league. Cleared by the next league change.
    ended: std::sync::Mutex<Option<String>>,
}

/// The league list as last fetched.
#[derive(Default)]
struct LeagueState {
    /// The trade site's last good list (kept while trade is on).
    trade: Option<Arc<Vec<String>>>,
    /// The last merged list a source gave.
    merged: Vec<leagues::Listed>,
    refreshed_at: Option<Instant>,
    /// The list saved to disk, for when no source answers.
    saved: Vec<String>,
}

/// Longest an item price check waits for the trade rate limit before it says so as an
/// error (the limiter's longest window is a minute).
const TRADE_QUEUE_MAX: Duration = Duration::from_secs(60);
/// How long an item's quote answers the same item again (B3; coordinator, 2026-12-14).
const ITEM_PRICED_TTL: Duration = Duration::from_secs(10 * 60);
/// How long an item's "no listings" or error answers the same item again.
const ITEM_FAILED_TTL: Duration = Duration::from_secs(2 * 60);
/// Most item results kept (the stale ones dropped past it, then all).
const ITEM_RESULTS_CAP: usize = 512;

type TradeWaitHook = Arc<dyn Fn(u64) + Send + Sync>;

/// What a price check of one item found, kept for its TTL.
#[derive(Debug, Clone)]
enum ItemResult {
    Quote(Box<Quote>),
    /// No listings, or an error.
    Failed(Error),
}

impl ItemResult {
    /// A rate limit is not kept: the queue waits it out (`Pricer::queued`).
    fn of(result: &Result<Quote, Error>) -> Option<Self> {
        match result {
            Ok(q) => Some(Self::Quote(Box::new(q.clone()))),
            Err(Error::RateLimited { .. } | Error::Cooldown { .. }) => None,
            Err(e) => Some(Self::Failed(e.clone())),
        }
    }

    fn ttl(&self) -> Duration {
        match self {
            Self::Quote(_) => ITEM_PRICED_TTL,
            Self::Failed(_) => ITEM_FAILED_TTL,
        }
    }
}

/// The key of one item's price check: its text (the parsed item, serialized), the options
/// and the league.
fn item_key(text: &str, options: RareOptions, league: Option<&str>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    options.range_pct.hash(&mut h);
    options.listings.hash(&mut h);
    league.map(str::to_lowercase).hash(&mut h);
    h.finish()
}

/// The picker's view of a merged list.
fn infos(list: Vec<leagues::Listed>) -> Vec<LeagueInfo> {
    let default = leagues::default_league(&list).map(str::to_owned);
    list.into_iter()
        .map(|l| LeagueInfo {
            current: default.as_deref() == Some(l.name.as_str()),
            name: l.name,
        })
        .collect()
}

/// Most prices the player can keep typed in.
pub const MAX_PINS: usize = 500;

/// The units a typed price can be in.
pub const PIN_UNITS: [&str; 2] = ["Exalted Orb", "Divine Orb"];

/// A price the player typed for an item in one league: wins over every source.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct PricePin {
    pub league: String,
    pub name: String,
    pub value: f64,
    pub unit: String,
}

impl Pricer {
    /// poe2scout plus the trade API as the rare source. Creating it makes no request;
    /// the trade API is only called by [`Pricer::price_rare`].
    pub fn new(config: Config) -> Self {
        let rare = Box::new(trade::TradeSource::new(
            &config.trade_url,
            &config.user_agent,
            config.trade_cache_ttl,
        ));
        Self::with_rare_source(config, rare)
    }

    pub fn with_rare_source(config: Config, rare: Box<dyn RarePriceSource>) -> Self {
        let scout = scout::Client::new(&config.scout_url, &config.user_agent);
        let league = normalize_league(config.league.clone());
        let config_prices = config.ninja_url.clone();
        let config_agent = config.user_agent.clone();
        let config_retry = config.ninja_retry;
        let config_refresh = config.ninja_refresh;
        Self {
            config,
            scout,
            rare,
            cache: std::sync::Mutex::new(None),
            refresh_lock: tokio::sync::Mutex::new(()),
            generation: std::sync::atomic::AtomicU64::new(0),
            scout_failed_at: std::sync::Mutex::new(None),
            league: std::sync::RwLock::new(league),
            league_next_check: std::sync::Mutex::new(None),
            detected: std::sync::Mutex::new(None),
            last_scout_error: std::sync::Mutex::new(None),
            build_cache: build_cost::Cache::default(),
            ninja: ninja::Client::new(&config_prices, &config_agent, config_refresh, config_retry),
            pins: std::sync::RwLock::new(HashMap::new()),
            leagues: std::sync::Mutex::new(LeagueState::default()),
            leagues_lock: tokio::sync::Mutex::new(()),
            item_results: std::sync::Mutex::new(HashMap::new()),
            trade_queue: tokio::sync::Mutex::new(()),
            trade_wait_hook: std::sync::Mutex::new(None),
            ended: std::sync::Mutex::new(None),
        }
    }

    /// `hook` is told, while a price check waits for the trade rate limit, how many seconds
    /// are left (`0` when the wait is over), so the overlay says "waiting" instead of failing.
    pub fn on_trade_wait(&self, hook: impl Fn(u64) + Send + Sync + 'static) {
        *lock(&self.trade_wait_hook) = Some(Arc::new(hook));
    }

    fn tell_wait(&self, secs: u64) {
        let hook = lock(&self.trade_wait_hook).clone();
        if let Some(hook) = hook {
            hook(secs);
        }
    }

    /// `run` (one search and one fetch, or none from a cache), queued behind the trade rate
    /// limit: while the limiter (fed by the trade site's `X-Rate-Limit-*` headers and the
    /// backoff after a failure) says to wait, this waits its turn and says so, up to
    /// [`TRADE_QUEUE_MAX`]; nothing is sent while waiting, and `run` runs once (one search
    /// and one fetch at most, never a retry). One check at a time, in press order.
    async fn queued<'a>(
        &'a self,
        run: BoxFuture<'a, Result<Quote, Error>>,
    ) -> Result<Quote, Error> {
        // The caller holds its turn (`trade_queue`).
        let started = Instant::now();
        let mut waited = false;
        loop {
            let wait = self.rare.ready_in();
            if wait.is_zero() || started.elapsed() + wait > TRADE_QUEUE_MAX {
                break;
            }
            let secs = wait.as_secs_f64().ceil() as u64;
            log::info!("trade: waiting {secs}s for the rate limit");
            self.tell_wait(secs);
            waited = true;
            tokio::time::sleep(wait).await;
        }
        if waited {
            self.tell_wait(0);
        }
        run.await
    }

    /// Sets the league to price in (`None` or blank = poe2scout's current league). Takes
    /// effect on the next lookup, without a restart: prices of another league are never
    /// served after the change. Makes no request. Returns whether the league changed.
    pub fn set_league(&self, league: Option<String>) -> bool {
        let league = normalize_league(league);
        let mut current = self
            .league
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == league {
            return false;
        }
        *current = league;
        drop(current);
        self.league_changed();
        true
    }

    /// What a league change resets: the next lookup uses only the new league.
    fn league_changed(&self) {
        *lock(&self.ended) = None;
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // A new league deserves a fresh try, even right after a poe2scout failure.
        *lock(&self.scout_failed_at) = None;
        *lock(&self.league_next_check) = None;
        *lock(&self.detected) = None;
    }

    /// The league the player had set until the trade site stopped listing it: the setting
    /// is back to the current league (see [`Pricer::refresh_leagues`]). For the notice in
    /// Settings ("X ended; using Y"); cleared by the next league change. No request.
    pub fn ended_league(&self) -> Option<String> {
        lock(&self.ended).clone()
    }

    /// When the trade site's last list does not have the league set in Settings, that
    /// league ended (or never ran): the setting goes back to the current league, so no
    /// search is ever sent for it again (the trade site answers "Invalid query" to one).
    /// Returns the ended league. Without a list from the trade site (trade off, or it did
    /// not answer yet) nothing changes. No request.
    fn retire_ended_league(&self) -> Option<String> {
        let set = self.league_setting()?;
        if !self.trade_lacks(&set) {
            return None;
        }
        // Compared and cleared under the lock: a league the player sets meanwhile stays.
        let mut current = self
            .league
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.as_deref() != Some(set.as_str()) {
            return None;
        }
        *current = None;
        drop(current);
        self.league_changed();
        log::info!("league {set} is not on the trade site's list: back to the current league");
        *lock(&self.ended) = Some(set.clone());
        Some(set)
    }

    /// The trade site's last list is known, has leagues, and lacks `league`. A private
    /// league (`(PL…)`, never in the picker's list) is never taken as ended.
    fn trade_lacks(&self, league: &str) -> bool {
        if leagues::is_excluded(league) {
            return false;
        }
        lock(&self.leagues).trade.as_ref().is_some_and(|list| {
            !list.is_empty() && !list.iter().any(|l| l.eq_ignore_ascii_case(league))
        })
    }

    /// Test helper: the trade site's league list as if it had been fetched.
    #[cfg(test)]
    pub(crate) fn seed_trade_leagues(&self, names: &[&str]) {
        lock(&self.leagues).trade = Some(Arc::new(names.iter().map(|n| (*n).to_owned()).collect()));
    }

    /// The trade site's league list before a search in a league set in Settings: fetched
    /// once when there is none yet (one request under its own policy), then
    /// [`Pricer::retire_ended_league`]. The automatic league comes from running leagues
    /// only, so it needs no check.
    ///
    /// A list fetched before the league was set may predate it (a league that just
    /// started), so a league missing from it is only taken as ended after a fresh fetch;
    /// when that fails nothing changes. `fetch_missing`: fetch a list when there is none
    /// (only where a trade search follows).
    async fn check_trade_league(&self, fetch_missing: bool) {
        let Some(set) = self.league_setting() else {
            return;
        };
        let known = lock(&self.leagues).trade.is_some();
        if (known && !self.trade_lacks(&set)) || (!known && !fetch_missing) {
            return;
        }
        match self.rare.leagues().await {
            Ok(list) => lock(&self.leagues).trade = Some(Arc::new(list)),
            Err(_) => return,
        }
        self.retire_ended_league();
    }

    /// A search the trade site refused: when the league it was for is not on the trade
    /// site's list (fetched again, one request), that is the reason ("Invalid query" is
    /// all the site says), told as [`Error::TradeUnknownLeague`], and a league set in
    /// Settings goes back to the current one.
    async fn explain_refusal(&self, e: Error, league: &str) -> Error {
        if !matches!(&e, Error::Rejected(_) | Error::TradeUnknownLeague(_)) {
            return e;
        }
        match self.rare.leagues().await {
            Ok(list) => {
                let listed = list.iter().any(|l| l.eq_ignore_ascii_case(league));
                lock(&self.leagues).trade = Some(Arc::new(list));
                if listed {
                    return e;
                }
                self.retire_ended_league();
                Error::TradeUnknownLeague(league.to_owned())
            }
            Err(_) => e,
        }
    }

    /// The league set by the player, if any.
    pub fn league_setting(&self) -> Option<String> {
        self.league
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The league prices are for now: the one set, else poe2scout's current league as last
    /// seen; `None` before poe2scout answered once. Makes no request.
    pub fn current_league(&self) -> Option<String> {
        self.target_league()
    }

    /// Seeds the league list with the one saved to disk (the last list a source gave), so
    /// an offline start still has it. Used only while no source answers; makes no request.
    pub fn seed_leagues(&self, names: Vec<String>) {
        lock(&self.leagues).saved = names;
    }

    /// The league list as last fetched (else as saved), running leagues first; no request.
    /// `current` marks the league a blank League setting prices in (see
    /// [`leagues::default_league`]; one whenever the list has a league).
    pub fn known_leagues(&self) -> Vec<LeagueInfo> {
        let state = lock(&self.leagues);
        if state.merged.is_empty() {
            let saved = leagues::merge(leagues::Sources {
                saved: Some(&state.saved),
                ..leagues::Sources::default()
            });
            return infos(saved);
        }
        infos(state.merged.clone())
    }

    /// How long ago [`Pricer::refresh_leagues`] last ran; `None` before the first time.
    pub fn leagues_age(&self) -> Option<Duration> {
        lock(&self.leagues).refreshed_at.map(|at| at.elapsed())
    }

    /// Fetches the league list: the trade site's (`with_trade`: only while the player has
    /// trade on; one request under its rate limiter) merged with poe.ninja's economy
    /// leagues (cached) and poe2scout's running ones (see [`leagues::merge`]). One log line
    /// per source fetched, with its count or its failure. `Ok` with the list when at least
    /// one source answered (worth saving); `Err` when none did, the last list kept.
    pub async fn refresh_leagues(&self, with_trade: bool) -> Result<Vec<LeagueInfo>, Error> {
        let asked = Instant::now();
        let _one = self.leagues_lock.lock().await;
        // A refresh that ran while this one waited (two callers at once: the game starting
        // and Settings opening) already has the answer: no second round of requests.
        {
            let state = lock(&self.leagues);
            if state.refreshed_at.is_some_and(|at| at >= asked) && !state.merged.is_empty() {
                return Ok(infos(state.merged.clone()));
            }
        }
        if with_trade {
            match self.rare.leagues().await {
                Ok(list) => {
                    log::info!("league list from the trade site: {} leagues", list.len());
                    lock(&self.leagues).trade = Some(Arc::new(list));
                    self.retire_ended_league();
                }
                Err(Error::NotTradeable) => {}
                Err(e) => log::warn!("league list from the trade site failed: {e}"),
            }
        } else {
            // Trade off: the app never asks the trade site, and an old list of it goes.
            lock(&self.leagues).trade = None;
        }
        let lists = self.league_lists().await;
        lock(&self.leagues).refreshed_at = Some(Instant::now());
        let (list, scout, live) = lists?;
        if live {
            Ok(infos(list))
        } else {
            Err(scout
                .err()
                .unwrap_or_else(|| Error::ScoutUnavailable("no answer".into())))
        }
    }

    /// The merged league list (the trade site's last list, poe.ninja's, poe2scout's; the
    /// saved one when none of them answered), poe2scout's own list (for the download) or
    /// its error, and whether any source answered. `Err` only when there is no list at all.
    async fn league_lists(
        &self,
    ) -> Result<
        (
            Vec<leagues::Listed>,
            Result<Vec<scout::League>, Error>,
            bool,
        ),
        Error,
    > {
        // Both at once: a poe.ninja that does not answer never adds its wait to poe2scout's.
        let (ninja, scout) = tokio::join!(self.ninja.leagues(), self.scout.leagues());
        match &scout {
            Ok(list) => log::info!("league list from poe2scout: {} leagues", list.len()),
            Err(e) => log::warn!("league list from poe2scout failed: {e}"),
        }
        let mut state = lock(&self.leagues);
        let trade = state.trade.clone();
        let live = trade.is_some() || ninja.is_some() || scout.is_ok();
        let merged = leagues::merge(leagues::Sources {
            trade: trade.as_deref().map(Vec::as_slice),
            ninja: ninja.as_deref().map(Vec::as_slice),
            scout: scout.as_deref().ok(),
            saved: Some(&state.saved),
        });
        if live {
            state.merged = merged.clone();
        }
        drop(state);
        if merged.is_empty()
            && let Err(e) = scout
        {
            return Err(e);
        }
        Ok((merged, scout, live))
    }

    /// With the League setting blank: the default league of the merged list (see
    /// [`leagues::default_league`]: poe2scout's current one when two run at once, else the
    /// trade site's newest, else Standard), remembered as `detected` (cleared only when no
    /// league is listed at all), with poe2scout's entry for the download. When neither source
    /// answered, `detected` is left as it was.
    async fn blank_league(&self) -> Result<scout::League, Error> {
        let (list, scout, _) = self.league_lists().await?;
        let name = leagues::default_league(&list).map(str::to_owned);
        *lock(&self.detected) = name.clone();
        let name = name.ok_or(Error::NoLeague)?;
        scout::find_league(scout?, &name)
    }

    /// Downloads prices ahead of the first check (the full download takes seconds).
    pub async fn warm_up(&self) -> Result<(), Error> {
        self.refresh().await
    }

    /// Loads the rare source's static data. Call only when the player enabled it.
    pub async fn warm_up_rare(&self) -> Result<(), Error> {
        self.rare.warm_up().await
    }

    /// Aggregated price for currency, uniques and gems, or `None` when the source has no
    /// data for it (or the item is normal/magic/rare: see [`Pricer::price_rare`]).
    pub async fn price(&self, item: &Item) -> Result<Option<Quote>, Error> {
        if !matches!(item.rarity, Rarity::Currency | Rarity::Unique | Rarity::Gem) {
            return Ok(None);
        }
        // With no prices at all, a failed poe2scout download is not repeated on every key
        // press: the same error comes back until `SCOUT_RETRY` passes.
        let early = if lock(&self.cache).is_none()
            && lock(&self.scout_failed_at).is_some_and(|at| at.elapsed() < SCOUT_RETRY)
        {
            lock(&self.last_scout_error).clone()
        } else {
            None
        };
        let refreshed = match early {
            Some(e) => Err(e),
            None => self.refresh().await,
        };
        let snapshot = self.matching();
        if item.rarity == Rarity::Currency
            && let Some(quote) = self.stackable_quote(item, snapshot.as_deref()).await
        {
            return Ok(Some(quote));
        }
        refreshed?;
        let mut quote = snapshot.and_then(|snap| snap.quote(item));
        if item.rarity == Rarity::Currency
            && let Some(q) = quote.as_mut()
        {
            q.ninja_unreachable = self.ninja.unreachable();
        }
        Ok(quote)
    }

    /// A stackable's price from the player's pin, else from our price cache when it is
    /// fresh; `None` leaves poe2scout's estimate. Only the selected league is asked.
    async fn stackable_quote(&self, item: &Item, snapshot: Option<&Snapshot>) -> Option<Quote> {
        let league = self.league(snapshot)?;
        if let Some(pin) = self.pin(&league, &item.base_type) {
            return Some(Quote {
                source: "pin".into(),
                source_url: None,
                league,
                value: pin.value,
                unit: pin.unit,
                low: None,
                high: None,
                volume: None,
                skipped_mods: Vec::new(),
                filters: None,
                icon: snapshot
                    .and_then(|s| s.icon(&item.base_type))
                    .map(str::to_string),
                fetched_at: None,
                ninja_unreachable: false,
                ninja_pair: None,
                samples: Vec::new(),
            });
        }
        let loaded = match self.ninja.get(&league).await {
            ninja::Answer::Prices(loaded) => loaded,
            ninja::Answer::Unreachable | ninja::Answer::NoPrices => return None,
        };
        // Only the item being priced gets its details (one request, cached per item).
        let pair = match loaded.details_of(&item.base_type) {
            Some((details, divine)) => self.ninja.pair(&league, &details, divine).await,
            None => None,
        };
        let mut quote = loaded.quote(&item.base_type, pair)?;
        quote.icon = snapshot
            .and_then(|s| s.icon(&item.base_type))
            .map(str::to_string);
        Some(quote)
    }

    fn pin(&self, league: &str, name: &str) -> Option<PricePin> {
        self.pins
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&(league.to_lowercase(), name.to_lowercase()))
            .cloned()
    }

    /// Sets (`Some`) or clears (`None`) the price the player typed for `name` in `league`.
    /// Returns every pin, for saving, or `None` when the limit of [`MAX_PINS`] would be
    /// exceeded by a new one (changing or clearing an existing pin always works).
    pub fn set_pin(
        &self,
        league: &str,
        name: &str,
        price: Option<(f64, String)>,
    ) -> Option<Vec<PricePin>> {
        let mut pins = self
            .pins
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let key = (league.to_lowercase(), name.to_lowercase());
        match price {
            Some((value, unit)) => {
                if pins.len() >= MAX_PINS && !pins.contains_key(&key) {
                    return None;
                }
                pins.insert(
                    key,
                    PricePin {
                        league: league.into(),
                        name: name.into(),
                        value,
                        unit,
                    },
                );
            }
            None => {
                pins.remove(&key);
            }
        }
        Some(pins.values().cloned().collect())
    }

    /// Loads the saved pins (at startup).
    pub fn load_pins(&self, saved: Vec<PricePin>) {
        let mut pins = self
            .pins
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for pin in saved {
            if pin.value.is_finite() && pin.value > 0.0 {
                pins.insert((pin.league.to_lowercase(), pin.name.to_lowercase()), pin);
            }
        }
    }

    /// The pins of `league`, as `(name, value, unit)`.
    pub fn pins_of(&self, league: &str) -> Vec<PricePin> {
        let league = league.to_lowercase();
        self.pins
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|((l, _), _)| *l == league)
            .map(|(_, p)| p.clone())
            .collect()
    }

    /// Price of a normal, magic or rare item from the rare source (one search and one
    /// fetch at most). The poe2scout snapshot, when available, converts currencies.
    /// The same item (same text, options and league) pressed again within the TTL of its
    /// last answer gets that answer back without a request (a quote with its age).
    /// Behind the rate limit it waits its turn ([`Pricer::queued`]) instead of failing.
    pub async fn price_rare(&self, item: &Item, options: RareOptions) -> Result<Quote, Error> {
        if !matches!(
            item.rarity,
            Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique
        ) {
            return Err(Error::NotTradeable);
        }
        // The parsed item stands for its text: every line, value and property is in it.
        let text = serde_json::to_string(item).unwrap_or_default();
        let key = item_key(&text, options, self.target_league().as_deref());
        if let Some(found) = self.item_result(key) {
            return found;
        }
        // In press order; a press of the same item that waited behind this one's search is
        // answered from its result, not searched again.
        let _turn = self.trade_queue.lock().await;
        if let Some(found) = self.item_result(key) {
            return found;
        }
        let result = self
            .queued(Box::pin(self.rare_quote(RareSearch::Item(item), options)))
            .await;
        if let Some(found) = ItemResult::of(&result) {
            let mut results = lock(&self.item_results);
            if results.len() >= ITEM_RESULTS_CAP {
                results.retain(|_, (at, r)| at.elapsed() < r.ttl());
                if results.len() >= ITEM_RESULTS_CAP {
                    results.clear();
                }
            }
            results.insert(key, (Instant::now(), found));
        }
        result
    }

    /// The item's last answer while it is fresh; a quote says when it was fetched.
    fn item_result(&self, key: u64) -> Option<Result<Quote, Error>> {
        let (at, found) = lock(&self.item_results).get(&key).cloned()?;
        let age = at.elapsed();
        if age >= found.ttl() {
            return None;
        }
        Some(match found {
            ItemResult::Quote(q) => Ok(Quote {
                fetched_at: q
                    .fetched_at
                    .or_else(|| Some(build_cost::now_secs().saturating_sub(age.as_secs()))),
                ..*q
            }),
            ItemResult::Failed(e) => Err(e),
        })
    }

    /// Price of a base with `item`'s fractured mod (base type, the mod in the trade
    /// list's fractured group, at least its item level, not corrupted): one search and one
    /// fetch at most, through the same rate limiter, only on the player's click (crafting's
    /// "Search fractured base price").
    pub async fn price_fractured_base(
        &self,
        item: &Item,
        options: RareOptions,
    ) -> Result<Quote, Error> {
        if !item.modifiers.iter().any(|m| m.fractured) {
            return Err(Error::NoMatchingMods {
                skipped: Vec::new(),
            });
        }
        self.rare_quote(RareSearch::FracturedBase(item), options)
            .await
    }

    /// Price of the finished item of a craft target: base type, wanted stats, and each
    /// broadened group as a trade `count` group (at least N of its members), so the listings
    /// match what the craft would accept. One search and one fetch at most, through the same
    /// rate limiter, only on the player's click.
    pub async fn price_craft_target(
        &self,
        target: &domain::CraftTarget,
        options: RareOptions,
    ) -> Result<Quote, Error> {
        self.rare_quote(RareSearch::Craft(target), options).await
    }

    /// The item's default trade search as editable filters, without searching and
    /// without any request (only data already loaded). For a check that built a search
    /// but got no price (no listings, rate limit, a rejected search), so the player can
    /// loosen it and search again. `None` for items the trade search doesn't price or
    /// when the search can't be built.
    pub fn editable_search(&self, item: &Item, options: RareOptions) -> Option<ItemSearch> {
        if !matches!(
            item.rarity,
            Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique
        ) {
            return None;
        }
        self.rare.editable_search(item, options.clamped())
    }

    /// The base of a magic item from simple text, from the trade site's base list when it
    /// is already in memory (no request; the trade search loads it once a day). For the
    /// item view; `false` when nothing changed.
    pub fn resolve_base(&self, item: &mut Item) -> bool {
        self.rare.resolve_base(item)
    }

    /// The item's default trade search as editable filters, for the item view's "Filters"
    /// button: only the stat list (static data, downloaded once a day), never a search.
    pub async fn item_search(
        &self,
        item: &Item,
        options: RareOptions,
    ) -> Result<ItemSearch, Error> {
        if !matches!(
            item.rarity,
            Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique
        ) {
            return Err(Error::NotTradeable);
        }
        self.rare.editable_filters(item, options.clamped()).await
    }

    /// The listings of the item's default search, or of the filters the player edited:
    /// ten at most, one search and one fetch at most (none when the same search was just
    /// priced), through the same rate limiter and cache as [`Pricer::price_rare`]. Only
    /// on the player's click (or on the hotkey with "show listings" on).
    pub async fn listings(
        &self,
        search: RareSearch<'_>,
        options: RareOptions,
    ) -> Result<ListingsPage, Error> {
        self.check_trade_league(true).await;
        let snapshot = self.rates().await;
        let league = self.league(snapshot.as_deref()).ok_or(Error::NoLeague)?;
        let page = self
            .rare
            .listings(RareRequest {
                search,
                league: &league,
                rates: snapshot.as_deref(),
                options: options.clamped(),
            })
            .await;
        match page {
            Err(e) => Err(self.explain_refusal(e, &league).await),
            ok => ok,
        }
    }

    /// "Load more": the next ten listings of a search listed before, one fetch. `None`
    /// when the search expired from the cache.
    pub async fn more_listings(&self, search_id: &str) -> Result<Option<ListingsPage>, Error> {
        self.rare.more_listings(search_id).await
    }

    /// The whisper text of a listing, for the player's "Copy whisper" click.
    pub fn whisper(&self, search_id: &str, listing_id: &str) -> Option<String> {
        self.rare.whisper(search_id, listing_id)
    }

    /// The official trade page of a search listed before.
    pub fn trade_page_url(&self, search_id: &str) -> Option<String> {
        self.rare.trade_page_url(search_id)
    }

    /// Searches again with filters the player edited, from a previous trade quote. One
    /// search and one fetch at most, through the same rate limiter and cache as
    /// [`Pricer::price_rare`]; `options.range_pct` is unused (the bounds are in the
    /// filters).
    pub async fn search_rare(
        &self,
        filters: &TradeFilters,
        options: RareOptions,
    ) -> Result<Quote, Error> {
        self.rare_quote(RareSearch::Filters(filters), options).await
    }

    async fn rare_quote(
        &self,
        search: RareSearch<'_>,
        options: RareOptions,
    ) -> Result<Quote, Error> {
        self.check_trade_league(true).await;
        let snapshot = self.rates().await;
        let league = self.league(snapshot.as_deref()).ok_or(Error::NoLeague)?;
        let quote = self
            .rare
            .quote(RareRequest {
                search,
                league: &league,
                rates: snapshot.as_deref(),
                options: options.clamped(),
            })
            .await;
        match quote {
            Err(e) => Err(self.explain_refusal(e, &league).await),
            ok => ok,
        }
    }

    /// The poe2scout snapshot for converting trade prices, refreshed when stale. `None`
    /// when poe2scout is down; trade still works then if the league is configured, so a
    /// recent poe2scout failure is not retried here.
    async fn rates(&self) -> Option<Arc<Snapshot>> {
        let recently_failed =
            lock(&self.scout_failed_at).is_some_and(|at| at.elapsed() < SCOUT_RETRY);
        if lock(&self.cache).is_some() || !recently_failed {
            let _ = self.refresh().await;
        }
        self.matching()
    }

    /// The cached snapshot, only when it is of the target league: a download that raced a
    /// league change in Settings is never handed out, and with no target league (blank
    /// setting and no single current league) none is.
    fn matching(&self) -> Option<Arc<Snapshot>> {
        let target = self.target_league()?;
        lock(&self.cache)
            .as_ref()
            .map(|(_, snap)| snap)
            .filter(|snap| target.eq_ignore_ascii_case(&snap.league))
            .cloned()
    }

    /// The league to search on trade: the target league (the one set, else poe2scout's
    /// current one as last seen) in poe2scout's spelling when the snapshot has it. `None`
    /// without a target league: never a cached snapshot's league.
    fn league(&self, snapshot: Option<&Snapshot>) -> Option<String> {
        self.target_league().map(|target| match snapshot {
            // poe2scout's spelling of a league typed with other letter case.
            Some(snap) if snap.league.eq_ignore_ascii_case(&target) => snap.league.clone(),
            _ => target,
        })
    }

    /// The league prices should be of: the one set, else (no league set) poe2scout's
    /// current league as last seen. `None` before poe2scout answered once.
    fn target_league(&self) -> Option<String> {
        self.league_setting()
            .or_else(|| lock(&self.detected).clone())
    }

    /// Downloads a new snapshot when the cached one is old, is of another league than
    /// the target (the one set, or poe2scout's current one as last seen), or poe2scout
    /// moved to a new current league. Prices of another league than the target are
    /// never kept, and with no league decidable (blank setting, two leagues running) no
    /// prices are kept at all. The requests run without the `cache` lock; the result is
    /// stored only when the league did not change meanwhile.
    async fn refresh(&self) -> Result<(), Error> {
        let _single = self.refresh_lock.lock().await;
        let generation = self.generation.load(std::sync::atomic::Ordering::SeqCst);
        let set = self.league_setting();
        // With no league set, a league list checked here is handed to the download, so
        // it is not fetched twice.
        let mut checked = None;
        if set.is_none() && lock(&self.cache).is_some() && self.league_check_due() {
            match self.blank_league().await {
                // No league listed at all: nothing to price in, the old prices go.
                Err(Error::NoLeague) => {
                    *lock(&self.cache) = None;
                    checked = Some(Err(Error::NoLeague));
                }
                found @ (Ok(_) | Err(Error::LeagueNotFound(_))) => checked = Some(found),
                // A failed check changes nothing: the next one is `league_check` away.
                Err(_) => {}
            }
        }
        {
            let target = self.target_league();
            let mut cache = lock(&self.cache);
            if cache
                .as_ref()
                .is_some_and(|(_, snap)| !of_league(target.as_deref(), snap))
            {
                *cache = None;
            }
            let stale = cache
                .as_ref()
                .is_none_or(|(at, _)| at.elapsed() >= self.config.refresh);
            if !stale {
                return Ok(());
            }
        }
        let league = match (checked, set.as_deref()) {
            (Some(Ok(league)), _) => Ok(league),
            (_, Some(name)) => match self.scout.leagues().await {
                Ok(list) => scout::find_league(list, name),
                Err(e) => Err(e),
            },
            (Some(Err(e)), None) => Err(e),
            (None, None) => self.blank_league().await,
        };
        let result = match league {
            Ok(league) => self.scout.snapshot(league).await,
            Err(e) => Err(e),
        };
        // The league may have changed in Settings during the requests: then this
        // result (and its failure) is of a league nobody targets any more.
        let same = self.generation.load(std::sync::atomic::Ordering::SeqCst) == generation;
        if same {
            *lock(&self.scout_failed_at) = result.is_err().then(Instant::now);
        }
        let target = self.target_league();
        let mut cache = lock(&self.cache);
        match result {
            Ok(snap) => {
                if same && of_league(target.as_deref(), &snap) {
                    *cache = Some((Instant::now(), Arc::new(snap)));
                    *lock(&self.league_next_check) =
                        Some(Instant::now() + self.config.league_check);
                } else if cache
                    .as_ref()
                    .is_some_and(|(_, old)| !of_league(target.as_deref(), old))
                {
                    *cache = None;
                }
                Ok(())
            }
            Err(e) => {
                // No league decidable: the old snapshot is of a league nobody chose, so
                // it goes. Otherwise the download may have found a new current league
                // (`detected`): keep serving the old snapshot only if it is still of the
                // target league.
                let keep = !matches!(e, Error::NoLeague)
                    && cache
                        .as_ref()
                        .is_some_and(|(_, snap)| of_league(target.as_deref(), snap));
                if keep {
                    return Ok(());
                }
                *cache = None;
                if same {
                    *lock(&self.last_scout_error) = Some(e.clone());
                }
                Err(e)
            }
        }
    }

    /// Whether the league list is due for a check; schedules the next one when it is.
    fn league_check_due(&self) -> bool {
        let mut next = lock(&self.league_next_check);
        let now = Instant::now();
        let due = next.is_none_or(|at| now >= at);
        if due {
            *next = Some(now + self.config.league_check);
        }
        due
    }
}

/// Whether `snap` is of the `target` league; never with no target league.
fn of_league(target: Option<&str>, snap: &Snapshot) -> bool {
    target.is_some_and(|l| l.eq_ignore_ascii_case(&snap.league))
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Trimmed league name; blank = `None` (poe2scout's current league).
fn normalize_league(league: Option<String>) -> Option<String> {
    league
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
}

/// Short, log-safe reason of a failed HTTP call, for the "unavailable" messages. Never
/// the URL or the body.
pub(crate) fn http_reason(e: &reqwest::Error) -> String {
    if let Some(status) = e.status() {
        format!("HTTP {}", status.as_u16())
    } else if e.is_timeout() {
        "no answer in time".into()
    } else if e.is_decode() {
        "unexpected answer".into()
    } else {
        "can't be reached".into()
    }
}

/// Minimal percent-encoding for a URL path segment or query value.
pub(crate) fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_official_trade_site_is_opened() {
        assert!(is_trade_page_url(
            "https://www.pathofexile.com/trade2/search/poe2/Standard/abc"
        ));
        for url in [
            "http://www.pathofexile.com/trade2/search/poe2/Standard/abc",
            "https://www.pathofexile.com.evil.test/trade2/search",
            "https://www.pathofexile.com/trade/search/Standard/abc",
            "https://evil.test/https://www.pathofexile.com/trade2/",
            "file:///C:/Windows/System32/calc.exe",
            "",
        ] {
            assert!(!is_trade_page_url(url), "{url}");
        }
    }

    use super::*;

    fn snapshot() -> Snapshot {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).unwrap();

        let leagues: Vec<scout::League> =
            serde_json::from_str(&read("scout_leagues.json")).unwrap();
        let league = leagues.into_iter().find(|l| l.is_current).unwrap();
        let unit = league.base_currency_text.clone().unwrap();
        let page = |f| {
            let p: scout::Page = serde_json::from_str(&read(f)).unwrap();
            p.items
                .into_iter()
                .filter_map(scout::ScoutItem::into_entry)
                .collect()
        };
        Snapshot {
            league: league.value,
            unit: unit.clone(),
            divine_price: league.divine_price,
            currency: page("scout_currency.json"),
            uniques: page("scout_uniques.json"),
            icons: league
                .default_currency
                .and_then(|c| c.icon_url)
                .map(|url| (unit.clone(), url))
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn base_unit_icon_comes_from_the_league_response() {
        let snap = snapshot();
        let url = snap.icon("Exalted Orb").unwrap();
        assert!(url.starts_with("https://web.poecdn.com/"));
        assert_eq!(
            snap.rates().icons.get("Exalted Orb").map(String::as_str),
            Some(url)
        );
    }

    fn item(text: &str) -> Item {
        item_parser::parse(text).unwrap()
    }

    #[test]
    fn parses_real_responses() {
        let snap = snapshot();
        assert_eq!(snap.league, "Conquerors of Wraeclast");
        assert_eq!(snap.unit, "Exalted Orb");
        assert!(snap.currency.contains_key("Mirror of Kalandra"));
        assert!(snap.uniques.contains_key("Temporalis"));
    }

    #[test]
    fn currency_quote_in_divines_when_expensive() {
        let snap = snapshot();
        let q = snap
            .quote(&item("Item Class: Stackable Currency\nRarity: Currency\nMirror of Kalandra\n--------\nStack Size: 1/10"))
            .unwrap();
        assert_eq!(q.unit, "Divine Orb");
        assert!(q.value > 1.0);
        assert!(q.low.unwrap() <= q.high.unwrap());
    }

    #[test]
    fn quote_unit_direction_and_range_share_the_unit() {
        let mut snap = snapshot();
        snap.divine_price = Some(400.0);
        let entry = |price, low, high| Entry {
            price,
            low: Some(low),
            high: Some(high),
            volume: Some(100),
        };
        snap.currency
            .insert("Omen of Amelioration".into(), entry(200.0, 100.0, 300.0));
        snap.currency
            .insert("Fancy Omen".into(), entry(800.0, 600.0, 1000.0));
        let omen = |name: &str| {
            item(&format!(
                "Item Class: Stackable Currency\nRarity: Currency\n{name}\n--------\nStack Size: 10/10"
            ))
        };
        // Cheaper than a divine: stays in exalts, 200 ex is half a divine, never 2 or 200 div.
        let cheap = snap.quote(&omen("Omen of Amelioration")).unwrap();
        assert_eq!((cheap.value, cheap.unit.as_str()), (200.0, "Exalted Orb"));
        assert_eq!((cheap.low, cheap.high), (Some(100.0), Some(300.0)));
        // Dearer: divided by the divine price (ex per divine), range scaled the same way.
        let dear = snap.quote(&omen("Fancy Omen")).unwrap();
        assert_eq!((dear.value, dear.unit.as_str()), (2.0, "Divine Orb"));
        assert_eq!((dear.low, dear.high), (Some(1.5), Some(2.5)));
        // One unit's price times the stack gives the stack's total in the same unit.
        assert_eq!(dear.value * 10.0, 20.0);
    }

    #[test]
    fn unique_quote_by_name() {
        let snap = snapshot();
        let q = snap
            .quote(&item("Item Class: Body Armours\nRarity: Unique\nTemporalis\nSilk Robe\n--------\nItem Level: 80"))
            .unwrap();
        assert_eq!(q.source, "poe2scout");
        assert_eq!(q.league, "Conquerors of Wraeclast");
    }

    #[test]
    fn unknown_and_rare_items_have_no_quote() {
        let snap = snapshot();
        assert!(
            snap.quote(&item(
                "Item Class: Stackable Currency\nRarity: Currency\nMade Up Orb"
            ))
            .is_none()
        );
        assert!(snap
            .quote(&item("Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81"))
            .is_none());
    }

    /// Records what it was asked and answers with a fixed quote.
    struct FakeRare {
        /// (league, options, rates available, edited filters).
        seen: std::sync::Mutex<Vec<(String, RareOptions, bool, bool)>>,
    }

    impl RarePriceSource for FakeRare {
        fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
            self.seen.lock().unwrap().push((
                req.league.to_string(),
                req.options,
                req.rates.is_some(),
                matches!(req.search, RareSearch::Filters(_)),
            ));
            Box::pin(async move {
                Ok(Quote {
                    icon: None,
                    fetched_at: None,
                    ninja_unreachable: false,
                    ninja_pair: None,
                    samples: Vec::new(),
                    source: "fake".into(),
                    source_url: None,
                    league: req.league.to_string(),
                    value: 1.0,
                    unit: "Exalted Orb".into(),
                    low: None,
                    high: None,
                    volume: None,
                    skipped_mods: vec!["skipped line".into()],
                    filters: None,
                })
            })
        }

        fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
            Box::pin(async { Ok(()) })
        }
    }

    fn offline_pricer(rare: std::sync::Arc<FakeRare>) -> Pricer {
        let config = Config {
            league: Some("Standard".into()),
            // Nothing listens there: poe2scout is unavailable, trade still works.
            scout_url: test_server::closed_url(),
            ..Config::default()
        };
        pricer_with(config, rare)
    }

    fn pricer_with(config: Config, rare: std::sync::Arc<FakeRare>) -> Pricer {
        struct Shared(std::sync::Arc<FakeRare>);
        impl RarePriceSource for Shared {
            fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
                self.0.quote(req)
            }
            fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
                self.0.warm_up()
            }
        }
        Pricer::with_rare_source(config, Box::new(Shared(rare)))
    }

    /// Answers from a script (one entry per request), counting the requests.
    struct Scripted {
        answers: std::sync::Mutex<std::collections::VecDeque<Result<Quote, Error>>>,
        asked: std::sync::atomic::AtomicUsize,
        /// What `ready_in` answers, one per call (then zero).
        ready: std::sync::Mutex<std::collections::VecDeque<Duration>>,
    }

    impl RarePriceSource for std::sync::Arc<Scripted> {
        fn quote<'a>(&'a self, _req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
            self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let next = self.answers.lock().unwrap().pop_front();
            Box::pin(async move { next.unwrap_or(Err(Error::NoListings)) })
        }
        fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
            Box::pin(async { Ok(()) })
        }
        fn ready_in(&self) -> Duration {
            self.ready
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Duration::ZERO)
        }
    }

    fn scripted(answers: Vec<Result<Quote, Error>>) -> std::sync::Arc<Scripted> {
        std::sync::Arc::new(Scripted {
            answers: std::sync::Mutex::new(answers.into()),
            asked: std::sync::atomic::AtomicUsize::new(0),
            ready: std::sync::Mutex::new(std::collections::VecDeque::new()),
        })
    }

    fn scripted_pricer(source: &std::sync::Arc<Scripted>) -> Pricer {
        let config = Config {
            league: Some("Standard".into()),
            scout_url: test_server::closed_url(),
            ..Config::default()
        };
        Pricer::with_rare_source(config, Box::new(source.clone()))
    }

    const EQUIPPED: &str = "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81\n--------\n+30 to maximum Life";

    /// B3 of the 1.0.2 QA: F2 over the same equipped item searches once within the TTL.
    #[tokio::test]
    async fn the_same_item_is_searched_once_within_its_ttl() {
        let source = scripted(vec![Err(Error::NoListings)]);
        let pricer = scripted_pricer(&source);
        let ring = item(EQUIPPED);
        for _ in 0..5 {
            assert!(matches!(
                pricer.price_rare(&ring, RareOptions::default()).await,
                Err(Error::NoListings)
            ));
        }
        assert_eq!(source.asked.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Two presses at once of a new item: the second waits its turn and reuses the first.
        let other = item(&EQUIPPED.replace("+30", "+31"));
        let (a, b) = tokio::join!(
            pricer.price_rare(&other, RareOptions::default()),
            pricer.price_rare(&other, RareOptions::default())
        );
        assert!(matches!(
            (a, b),
            (Err(Error::NoListings), Err(Error::NoListings))
        ));
        assert_eq!(source.asked.load(std::sync::atomic::Ordering::SeqCst), 2);
        // Another league is another search.
        pricer.set_league(Some("Hardcore".into()));
        let _ = pricer.price_rare(&ring, RareOptions::default()).await;
        assert_eq!(source.asked.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    /// B3: a quote answers the same item for 10 minutes (with its age), no listings or an
    /// error for 2; after that a press searches again.
    #[test]
    fn item_results_expire() {
        let pricer = scripted_pricer(&scripted(Vec::new()));
        let quote = Quote {
            icon: None,
            fetched_at: None,
            ninja_unreachable: false,
            ninja_pair: None,
            samples: Vec::new(),
            source: "trade".into(),
            source_url: None,
            league: "Standard".into(),
            value: 3.0,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            volume: None,
            skipped_mods: Vec::new(),
            filters: None,
        };
        // A machine up for less than 11 minutes cannot go that far back (Windows): skip.
        let Some(eleven) = Instant::now().checked_sub(Duration::from_secs(11 * 60)) else {
            return;
        };
        let ago = |secs| eleven + Duration::from_secs(11 * 60 - secs);
        let put = |key, secs, r| {
            lock(&pricer.item_results).insert(key, (ago(secs), r));
        };
        put(1, 9 * 60, ItemResult::Quote(Box::new(quote.clone())));
        put(2, 11 * 60, ItemResult::Quote(Box::new(quote)));
        put(3, 60, ItemResult::Failed(Error::NoListings));
        put(4, 3 * 60, ItemResult::Failed(Error::NoListings));
        put(
            5,
            3 * 60,
            ItemResult::Failed(Error::TradeUnavailable("down".into())),
        );
        let fresh = pricer.item_result(1).unwrap().unwrap();
        let age = build_cost::now_secs() - fresh.fetched_at.unwrap();
        assert!((9 * 60..=9 * 60 + 2).contains(&age), "{age}");
        assert!(pricer.item_result(2).is_none());
        assert!(matches!(
            pricer.item_result(3),
            Some(Err(Error::NoListings))
        ));
        assert!(pricer.item_result(4).is_none());
        assert!(pricer.item_result(5).is_none());
        assert!(ItemResult::of(&Err(Error::RateLimited { wait_secs: 5 })).is_none());
    }

    /// B3: a check behind the rate limit waits (and says how long) instead of failing; a rate
    /// limit is never kept as the item's answer (an outage is, for 2 minutes).
    #[tokio::test]
    async fn a_rate_limited_check_waits_its_turn_and_says_so() {
        let quote = || Quote {
            icon: None,
            fetched_at: None,
            ninja_unreachable: false,
            ninja_pair: None,
            samples: Vec::new(),
            source: "fake".into(),
            source_url: None,
            league: "Standard".into(),
            value: 3.0,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            volume: None,
            skipped_mods: Vec::new(),
            filters: None,
        };
        let source = scripted(vec![Ok(quote())]);
        source
            .ready
            .lock()
            .unwrap()
            .push_back(Duration::from_millis(300));
        let pricer = scripted_pricer(&source);
        let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = told.clone();
        pricer.on_trade_wait(move |s| seen.lock().unwrap().push(s));
        let q = pricer
            .price_rare(&item(EQUIPPED), RareOptions::default())
            .await
            .unwrap();
        assert_eq!(q.value, 3.0);
        assert_eq!(*told.lock().unwrap(), vec![1, 0]);
        // One search for the press: waiting sent nothing.
        assert_eq!(source.asked.load(std::sync::atomic::Ordering::SeqCst), 1);

        // A wait longer than the queue allows is told as the error it is, and not kept.
        let source = scripted(vec![
            Err(Error::RateLimited { wait_secs: 600 }),
            Ok(quote()),
        ]);
        source
            .ready
            .lock()
            .unwrap()
            .push_back(Duration::from_secs(600));
        let pricer = scripted_pricer(&source);
        assert!(matches!(
            pricer
                .price_rare(&item(EQUIPPED), RareOptions::default())
                .await,
            Err(Error::RateLimited { wait_secs: 600 })
        ));
        assert!(
            pricer
                .price_rare(&item(EQUIPPED), RareOptions::default())
                .await
                .is_ok()
        );
    }

    fn fake_rare() -> std::sync::Arc<FakeRare> {
        std::sync::Arc::new(FakeRare {
            seen: std::sync::Mutex::new(Vec::new()),
        })
    }

    type Leagues = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, bool)>>>;

    fn leagues(list: &[(&'static str, bool)]) -> Leagues {
        std::sync::Arc::new(std::sync::Mutex::new(list.to_vec()))
    }

    /// Fake poe2scout: lists `leagues` (name, current) and prices a Chaos Orb at 2 ex in
    /// any of them.
    fn scout_server(leagues: Leagues) -> test_server::TestServer {
        scout_server_with(leagues, &[])
    }

    /// Like [`scout_server`], but the price pages of the `down` leagues answer 503.
    fn scout_server_with(
        leagues: Leagues,
        down: &'static [&'static str],
    ) -> test_server::TestServer {
        test_server::TestServer::start(move |_, path| {
            if down
                .iter()
                .any(|l| path.starts_with(&format!("/poe2/Leagues/{}/", encode(l))))
            {
                return (503, "{}".into());
            }
            if path == "/poe2/Leagues" {
                let list: Vec<_> = leagues
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|(name, current)| {
                        serde_json::json!({
                            "Value": name,
                            "IsCurrent": current,
                            "DivinePrice": 100.0,
                            "BaseCurrencyText": "Exalted Orb"
                        })
                    })
                    .collect();
                return (200, serde_json::Value::Array(list).to_string());
            }
            if path.contains("/Currencies/ByCategory?category=currency&") {
                return (
                    200,
                    r#"{"Pages":1,"Items":[{"Text":"Chaos Orb","CurrentPrice":2.0}]}"#.into(),
                );
            }
            (200, r#"{"Pages":1,"Items":[]}"#.into())
        })
    }

    fn scout_config(url: &str, league_check: Duration) -> Config {
        Config {
            scout_url: url.into(),
            ninja_url: "http://127.0.0.1:1".into(),
            ninja_retry: Duration::ZERO,
            league_check,
            ..Config::default()
        }
    }

    const CHAOS: &str =
        "Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\nStack Size: 1/20";

    async fn chaos_league(pricer: &Pricer) -> Result<String, Error> {
        let q = pricer
            .price(&item(CHAOS))
            .await?
            .expect("chaos has a price");
        Ok(q.league)
    }

    #[tokio::test]
    async fn picks_up_a_new_current_league_without_restart() {
        let list = leagues(&[("Old", true)]);
        let server = scout_server(list.clone());
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");

        // League start: poe2scout marks the new league current. The snapshot is far from
        // its hourly refresh, but the league check sees the change.
        *list.lock().unwrap() = vec![("Old", false), ("New", true)];
        assert_eq!(chaos_league(&pricer).await.unwrap(), "New");
    }

    #[tokio::test]
    async fn a_new_league_without_prices_yet_never_serves_the_old_one() {
        let list = leagues(&[("Old", true)]);
        let server = scout_server_with(list.clone(), &["New"]);
        let fake = fake_rare();
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake.clone());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");

        // poe2scout marks the new league current but can't serve its prices yet.
        *list.lock().unwrap() = vec![("Old", false), ("New", true)];
        for _ in 0..2 {
            let err = chaos_league(&pricer).await.unwrap_err();
            assert!(
                matches!(&err, Error::ScoutUnavailable(r) if r == "HTTP 503"),
                "{err:?}"
            );
        }
        let rare = item(
            "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81",
        );
        let q = pricer
            .price_rare(&rare, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(q.league, "New");
        let seen = fake.seen.lock().unwrap();
        assert_eq!(seen[0].0, "New");
        assert!(!seen[0].2, "no rates from the old league");
    }

    #[tokio::test]
    async fn the_hourly_refresh_finding_a_new_league_drops_the_old_prices() {
        let list = leagues(&[("Old", true)]);
        let server = scout_server_with(list.clone(), &["New"]);
        let config = Config {
            // Every lookup is a full refresh; the league check never runs.
            refresh: Duration::ZERO,
            ..scout_config(&server.url, Duration::from_secs(3600))
        };
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");

        *list.lock().unwrap() = vec![("Old", false), ("New", true)];
        let err = chaos_league(&pricer).await.unwrap_err();
        assert!(
            matches!(&err, Error::ScoutUnavailable(r) if r == "HTTP 503"),
            "{err:?}"
        );
        assert!(lock(&pricer.cache).is_none(), "old league dropped");
    }

    #[tokio::test]
    async fn a_dead_poe2scout_is_asked_at_most_once_per_retry_window() {
        let server = test_server::TestServer::start(|_, _| (503, "{}".into()));
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake_rare());
        for _ in 0..3 {
            let err = chaos_league(&pricer).await.unwrap_err();
            assert!(
                matches!(&err, Error::ScoutUnavailable(r) if r == "HTTP 503"),
                "{err:?}"
            );
        }
        assert_eq!(server.requests().len(), 1, "{:?}", server.requests());
        // A league change is worth a fresh try right away.
        pricer.set_league(Some("Dawn".into()));
        let _ = chaos_league(&pricer).await;
        assert_eq!(server.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_league_typed_in_other_case_uses_poe2scouts_name() {
        let server = scout_server(leagues(&[("Old", false), ("Past League", true)]));
        let fake = fake_rare();
        let config = Config {
            league: Some("past LEAGUE".into()),
            ..scout_config(&server.url, Duration::ZERO)
        };
        let pricer = pricer_with(config, fake.clone());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Past League");
        let rare = item("Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring");
        pricer
            .price_rare(&rare, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(fake.seen.lock().unwrap()[0].0, "Past League");
        // One snapshot only: the league is not seen as "another league" on every check.
        chaos_league(&pricer).await.unwrap();
        assert_eq!(server.count("/poe2/Leagues"), 1, "{:?}", server.requests());
    }

    #[tokio::test]
    async fn league_list_is_checked_at_most_once_per_interval() {
        let list = leagues(&[("Old", true)]);
        let server = scout_server(list.clone());
        let pricer = pricer_with(
            scout_config(&server.url, Duration::from_secs(3600)),
            fake_rare(),
        );
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");
        *list.lock().unwrap() = vec![("Old", false), ("New", true)];
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");
        assert_eq!(server.count("/poe2/Leagues"), 1, "{:?}", server.requests());
    }

    const OMEN: &str =
        "Item Class: Omens\nRarity: Currency\nOmen of Amelioration\n--------\nStack Size: 3/10";
    const NINJA_RITUAL: &str = include_str!("fixtures/ninja_ritual.json");
    const NINJA_DETAILS: &str = include_str!("fixtures/ninja_details_omen.json");
    const NINJA_EMPTY: &str = r#"{"core":{"rates":{"exalted":436.0,"chaos":9.6},"primary":"divine"},"lines":[],"items":[]}"#;

    type Seen = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

    fn ninja_server(status: u16) -> (test_server::TestServer, Seen) {
        let seen: Seen = std::sync::Arc::default();
        let log = seen.clone();
        let server = test_server::TestServer::start(move |_, path| {
            log.lock().unwrap().push(path.to_string());
            if status != 200 {
                return (status, "{}".into());
            }
            if path.contains("/details?") && path.contains("id=omen-of-amelioration") {
                return (200, NINJA_DETAILS.into());
            }
            if path.contains("type=Ritual") {
                return (200, NINJA_RITUAL.into());
            }
            (200, NINJA_EMPTY.into())
        });
        (server, seen)
    }

    async fn omen(pricer: &Pricer) -> Quote {
        pricer.price(&item(OMEN)).await.unwrap().unwrap()
    }

    #[tokio::test]
    async fn stackables_come_from_poe_ninja_for_the_selected_league_only() {
        let list = leagues(&[("A", true), ("B", true)]);
        let scout = scout_server(list);
        let (ninja, seen) = ninja_server(200);
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.league = Some("B".into());
        let pricer = pricer_with(config, fake_rare());

        let q = omen(&pricer).await;
        assert_eq!((q.source.as_str(), q.league.as_str()), ("poe.ninja", "B"));
        assert_eq!(
            q.value, 45.86,
            "the Exalted Orb pair, not 0.2018 div × 489.8"
        );
        assert_eq!(q.ninja_pair.as_deref(), Some("exalted"));
        assert!(q.fetched_at.is_some() && !q.ninja_unreachable);
        assert!(seen.lock().unwrap().iter().all(|p| p.contains("league=B&")));
        let requests = seen.lock().unwrap().len();
        let overviews = seen
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.contains("/overview?"))
            .count();
        assert_eq!(
            overviews,
            ninja::CATEGORIES.len(),
            "one request per category"
        );
        assert_eq!(
            requests,
            overviews + 1,
            "plus the details of the item priced"
        );
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .any(|p| p.ends_with("/details?league=B&type=Ritual&id=omen-of-amelioration"))
        );

        omen(&pricer).await;
        assert_eq!(
            seen.lock().unwrap().len(),
            requests,
            "cached, no new requests"
        );

        assert!(pricer.set_league(Some("A".into())));
        let q = omen(&pricer).await;
        assert_eq!(q.league, "A");
        let last = seen.lock().unwrap().last().cloned().unwrap();
        assert!(last.contains("league=A&"), "{last}");
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .skip(requests)
                .all(|p| p.contains("league=A&"))
        );
    }

    fn flaky_ninja(
        mode: std::sync::Arc<std::sync::atomic::AtomicU16>,
        only: Option<&'static str>,
    ) -> (test_server::TestServer, Seen) {
        let seen: Seen = std::sync::Arc::default();
        let log = seen.clone();
        let server = test_server::TestServer::start(move |_, path| {
            log.lock().unwrap().push(path.to_string());
            let status = mode.load(std::sync::atomic::Ordering::SeqCst);
            if status != 200 && only.is_none_or(|t| path.contains(t)) {
                return (status, "{}".into());
            }
            if path.contains("type=Ritual") {
                return (200, NINJA_RITUAL.into());
            }
            (200, NINJA_EMPTY.into())
        });
        (server, seen)
    }

    #[tokio::test]
    async fn a_failing_refresh_keeps_the_prices_it_had() {
        let mode = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(200));
        let (ninja, _) = flaky_ninja(mode.clone(), None);
        let scout = scout_server(leagues(&[("A", true)]));
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.ninja_refresh = Duration::ZERO;
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(omen(&pricer).await.source, "poe.ninja");

        mode.store(503, std::sync::atomic::Ordering::SeqCst);
        let q = omen(&pricer).await;
        assert_eq!(q.source, "poe.ninja", "the old prices still serve");
        assert!(!q.ninja_unreachable);
    }

    #[tokio::test]
    async fn without_its_details_the_overview_prices_the_item() {
        let mode = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(503));
        let (ninja, seen) = flaky_ninja(mode, Some("/details?"));
        let scout = scout_server(leagues(&[("A", true)]));
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.ninja_retry = Duration::from_secs(60);
        let pricer = pricer_with(config, fake_rare());
        let q = omen(&pricer).await;
        assert!((q.value - 98.84).abs() < 0.01, "{}", q.value);
        assert_eq!(q.ninja_pair.as_deref(), Some("divine"));
        omen(&pricer).await;
        let details = seen
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.contains("/details?"))
            .count();
        assert_eq!(
            details, 1,
            "a failed details answer is not asked again at once"
        );
    }

    #[tokio::test]
    async fn a_category_that_failed_is_asked_again_on_the_next_check() {
        let mode = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(429));
        let (ninja, seen) = flaky_ninja(mode.clone(), Some("type=Ritual"));
        let scout = scout_server(leagues(&[("A", true)]));
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        let pricer = pricer_with(config, fake_rare());

        assert!(
            pricer.price(&item(OMEN)).await.unwrap().is_none(),
            "no poe.ninja price and none from poe2scout: nothing stamped fresh"
        );
        assert!(
            !pricer.ninja.unreachable(),
            "a 429 is not a blocked network"
        );

        mode.store(200, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(omen(&pricer).await.source, "poe.ninja");
        let seen = seen.lock().unwrap();
        let count = |t: &str| {
            seen.iter()
                .filter(|p| p.contains("/overview?") && p.contains(t))
                .count()
        };
        assert_eq!(count("type=Ritual"), 2, "retried");
        assert_eq!(count("type=Currency"), 1, "the others were not asked again");
    }

    #[tokio::test]
    async fn a_hardcore_league_goes_to_poe_ninja_by_its_own_name() {
        let scout = scout_server(leagues(&[("B", true), ("HC B", true)]));
        let (ninja, seen) = ninja_server(200);
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.league = Some("HC B".into());
        let pricer = pricer_with(config, fake_rare());
        let q = omen(&pricer).await;
        assert_eq!(
            (q.source.as_str(), q.league.as_str()),
            ("poe.ninja", "HC B")
        );
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .all(|p| p.contains("league=HC%20B&"))
        );
    }

    #[tokio::test]
    async fn without_poe_ninja_the_scout_price_is_an_estimate() {
        let scout = scout_server(leagues(&[("A", true)]));
        let (ninja, _) = ninja_server(404);
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        let pricer = pricer_with(config, fake_rare());
        let q = pricer.price(&item(CHAOS)).await.unwrap().unwrap();
        assert_eq!(q.source, "poe2scout");
        assert!(!q.ninja_unreachable, "a 404 is not a blocked network");

        let pricer = pricer_with(scout_config(&scout.url, Duration::ZERO), fake_rare());
        let q = pricer.price(&item(CHAOS)).await.unwrap().unwrap();
        assert_eq!(q.source, "poe2scout");
        assert!(
            q.ninja_unreachable,
            "connection refused: unreachable, retried only later"
        );
    }

    #[test]
    fn the_pin_limit_is_checked_before_adding() {
        let pricer = pricer_with(Config::default(), fake_rare());
        for i in 0..MAX_PINS {
            assert!(
                pricer
                    .set_pin("A", &format!("Item {i}"), Some((1.0, "Exalted Orb".into())))
                    .is_some()
            );
        }
        assert!(
            pricer
                .set_pin("A", "One more", Some((1.0, "Exalted Orb".into())))
                .is_none()
        );
        assert_eq!(pricer.pins_of("A").len(), MAX_PINS, "nothing was added");
        assert!(
            pricer
                .set_pin("A", "item 0", Some((2.0, "Divine Orb".into())))
                .is_some(),
            "an existing one can change"
        );
        assert!(pricer.set_pin("A", "Item 1", None).is_some());
        assert!(
            pricer
                .set_pin("A", "One more", Some((1.0, "Exalted Orb".into())))
                .is_some()
        );
    }

    #[tokio::test]
    async fn a_pin_wins_and_belongs_to_one_league() {
        let scout = scout_server(leagues(&[("A", true), ("B", true)]));
        let (ninja, _) = ninja_server(200);
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.league = Some("A".into());
        let pricer = pricer_with(config, fake_rare());
        pricer.set_pin(
            "A",
            "Omen of Amelioration",
            Some((19.0, "Exalted Orb".into())),
        );
        let q = omen(&pricer).await;
        assert_eq!(
            (q.source.as_str(), q.value, q.league.as_str()),
            ("pin", 19.0, "A")
        );
        assert!(pricer.set_league(Some("B".into())));
        assert_eq!(
            omen(&pricer).await.source,
            "poe.ninja",
            "A's pin is not B's"
        );
        pricer.set_pin("A", "omen of amelioration", None);
        assert!(pricer.set_league(Some("A".into())));
        assert_eq!(omen(&pricer).await.source, "poe.ninja");
    }

    #[tokio::test]
    async fn two_current_leagues_with_none_selected_price_the_first() {
        // PoE 2 1.0: the Early Access league stays playable beside the new one. A blank
        // League setting must still price (never `NoLeague` while a league exists).
        let list = leagues(&[("A", true), ("HC A", true), ("B", true), ("HC B", true)]);
        let server = scout_server(list);
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "A");
    }

    #[tokio::test]
    async fn only_standard_and_hardcore_with_none_selected_price_standard() {
        let list = leagues(&[("Standard", false), ("Hardcore", false)]);
        let server = scout_server(list);
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Standard");
    }

    #[tokio::test]
    async fn the_selected_league_is_requested_even_when_others_are_current() {
        let list = leagues(&[("A", true), ("HC A", true), ("B", true), ("HC B", true)]);
        let server = scout_server(list);
        let mut config = scout_config(&server.url, Duration::ZERO);
        config.league = Some("b".into());
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "B");
        assert!(pricer.set_league(Some("A".into())));
        assert_eq!(chaos_league(&pricer).await.unwrap(), "A");
        assert!(pricer.set_league(Some("Missing".into())));
        assert!(matches!(
            chaos_league(&pricer).await,
            Err(Error::LeagueNotFound(_))
        ));
    }

    #[tokio::test]
    async fn league_set_at_runtime_applies_on_the_next_lookup() {
        let list = leagues(&[("Old", true), ("New", false)]);
        let server = scout_server(list);
        let pricer = pricer_with(
            scout_config(&server.url, Duration::from_secs(3600)),
            fake_rare(),
        );
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");

        assert_eq!(pricer.current_league().as_deref(), Some("Old"), "detected");
        assert!(pricer.set_league(Some(" New ".into())));
        assert_eq!(pricer.league_setting().as_deref(), Some("New"));
        assert_eq!(pricer.current_league().as_deref(), Some("New"));
        assert!(!pricer.set_league(Some("New".into())), "unchanged");
        assert_eq!(chaos_league(&pricer).await.unwrap(), "New");

        // Back to automatic: poe2scout's current league again, right away.
        assert!(pricer.set_league(Some("  ".into())));
        assert_eq!(pricer.league_setting(), None);
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");
    }

    #[tokio::test]
    async fn a_league_poe2scout_lacks_still_prices_rares_on_trade() {
        let server = scout_server(leagues(&[("Old", true)]));
        let fake = fake_rare();
        let config = Config {
            league: Some("Dawn".into()),
            ..scout_config(&server.url, Duration::ZERO)
        };
        let pricer = pricer_with(config, fake.clone());

        let err = chaos_league(&pricer).await.unwrap_err();
        assert!(
            matches!(&err, Error::LeagueNotFound(l) if l == "Dawn"),
            "{err:?}"
        );
        let message = err.to_string();
        assert!(
            message.contains("\"Dawn\"") && message.contains("Settings"),
            "{message}"
        );

        let rare = item(
            "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81",
        );
        let q = pricer
            .price_rare(&rare, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(q.league, "Dawn");
        assert_eq!(fake.seen.lock().unwrap()[0].0, "Dawn");
    }

    #[tokio::test]
    async fn prices_of_another_league_are_never_served() {
        let server = scout_server(leagues(&[("Old", true)]));
        let pricer = pricer_with(
            scout_config(&server.url, Duration::from_secs(3600)),
            fake_rare(),
        );
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old");
        pricer.set_league(Some("Dawn".into()));
        assert!(matches!(
            chaos_league(&pricer).await,
            Err(Error::LeagueNotFound(_))
        ));
    }

    #[tokio::test]
    async fn no_current_league_asks_for_the_setting() {
        let server = scout_server(leagues(&[("Old", false)]));
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake_rare());
        let err = chaos_league(&pricer).await.unwrap_err();
        assert!(matches!(err, Error::NoLeague), "{err:?}");
        assert!(err.to_string().contains("Settings"));
        // Trade can't guess the league either.
        let rare = item("Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring");
        assert!(matches!(
            pricer.price_rare(&rare, RareOptions::default()).await,
            Err(Error::NoLeague)
        ));
    }

    #[tokio::test]
    async fn poe2scout_down_says_so() {
        let down = test_server::TestServer::start(|_, _| (503, "{}".into()));
        let garbled = test_server::TestServer::start(|_, _| (200, "<html>".into()));
        let closed = test_server::closed_url();
        for (url, reason) in [
            (down.url.as_str(), "HTTP 503"),
            (garbled.url.as_str(), "unexpected answer"),
            (closed.as_str(), "can't be reached"),
        ] {
            let pricer = pricer_with(scout_config(url, Duration::ZERO), fake_rare());
            let err = chaos_league(&pricer).await.unwrap_err();
            assert!(
                matches!(&err, Error::ScoutUnavailable(r) if r == reason),
                "{err:?}"
            );
            let message = err.to_string();
            assert!(
                message.starts_with("poe2scout is unavailable right now") && !message.contains(url),
                "{message}"
            );
        }
    }

    #[tokio::test]
    async fn lists_poe2scout_leagues_without_poe_ninja() {
        let server = scout_server(leagues(&[("Old", false), ("New", true)]));
        let pricer = pricer_with(scout_config(&server.url, Duration::ZERO), fake_rare());
        assert_eq!(
            pricer.refresh_leagues(false).await.unwrap(),
            vec![LeagueInfo {
                name: "New".into(),
                current: true
            }],
            "poe.ninja unreachable: poe2scout's running leagues alone, no past league"
        );
        assert_eq!(pricer.known_leagues().len(), 1);
        assert!(pricer.leagues_age().is_some());
    }

    const TRADE_LEAGUES: &str = include_str!("../tests/fixtures/trade_leagues.json");
    const TRADE_PATH: &str = "/api/trade2/data/leagues";

    /// A pricer with the real trade source on a fake trade site serving the real league
    /// list, poe2scout naming only one of the two running leagues, poe.ninja unreachable.
    fn with_trade_site() -> (Pricer, test_server::TestServer, test_server::TestServer) {
        let scout = scout_server(leagues(&[
            ("Past League", false),
            ("Old League", true),
            ("HC Old League", true),
            ("Standard", false),
        ]));
        let trade = test_server::TestServer::start(|_, path| match path {
            TRADE_PATH => (200, TRADE_LEAGUES.into()),
            _ => (404, "{}".into()),
        });
        let config = Config {
            trade_url: trade.url.clone(),
            ..scout_config(&scout.url, Duration::ZERO)
        };
        (Pricer::new(config), trade, scout)
    }

    #[tokio::test]
    async fn the_trade_site_gives_every_league_even_when_poe2scout_lags() {
        let (pricer, trade, _scout) = with_trade_site();
        let names = |l: Vec<LeagueInfo>| l.into_iter().map(|l| l.name).collect::<Vec<_>>();
        let every = vec![
            "Conquerors of Wraeclast",
            "Old League",
            "HC Conquerors of Wraeclast",
            "HC Old League",
            "Standard",
            "Hardcore",
        ];
        let list = pricer.refresh_leagues(true).await.unwrap();
        let current: Vec<&str> = list
            .iter()
            .filter(|l| l.current)
            .map(|l| l.name.as_str())
            .collect();
        assert_eq!(
            current,
            ["Conquerors of Wraeclast"],
            "two running: the trade site's newest"
        );
        assert_eq!(names(list), every);
        assert_eq!(names(pricer.known_leagues()), every);
        assert_eq!(trade.count(TRADE_PATH), 1);
        // Two leagues running and a blank setting: the trade site's newest, even though
        // poe2scout marks the other one. poe2scout has no data for it yet: "no prices for
        // this league yet", never the other league's prices.
        match chaos_league(&pricer).await {
            Err(Error::LeagueNotFound(l)) => assert_eq!(l, "Conquerors of Wraeclast"),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            pricer.current_league().as_deref(),
            Some("Conquerors of Wraeclast")
        );
        assert!(
            pricer.rates_snapshot().await.is_none(),
            "no other league's rates"
        );

        // Trade off: the trade site is never asked, and its old list goes.
        assert_eq!(
            names(pricer.refresh_leagues(false).await.unwrap()),
            vec!["Old League", "HC Old League", "Standard"]
        );
        assert_eq!(trade.count(TRADE_PATH), 1);
    }

    /// A league set in Settings that the trade site no longer lists ended: the setting goes
    /// back to the current league, Settings can say so, and a running league set by hand
    /// (HC, Standard) stays (change `selected-league-everywhere`).
    #[tokio::test]
    async fn an_ended_league_in_settings_goes_back_to_the_current_league() {
        let (pricer, _trade, _scout) = with_trade_site();
        for kept in ["HC Conquerors of Wraeclast", "standard"] {
            pricer.set_league(Some(kept.into()));
            pricer.refresh_leagues(true).await.unwrap();
            assert_eq!(pricer.league_setting().as_deref(), Some(kept));
            assert_eq!(pricer.ended_league(), None);
        }

        pricer.set_league(Some("Forbidden Rites".into()));
        pricer.refresh_leagues(true).await.unwrap();
        assert_eq!(pricer.league_setting(), None, "back to automatic");
        assert_eq!(pricer.ended_league().as_deref(), Some("Forbidden Rites"));
        assert_eq!(
            pricer
                .known_leagues()
                .into_iter()
                .find(|l| l.current)
                .map(|l| l.name)
                .as_deref(),
            Some("Conquerors of Wraeclast"),
            "the trade site's first running softcore league"
        );
        // The player picking a league again clears the notice.
        pricer.set_league(Some("Standard".into()));
        assert_eq!(pricer.ended_league(), None);

        // Trade off: no trade list, nothing is retired.
        pricer.set_league(Some("Forbidden Rites".into()));
        pricer.refresh_leagues(false).await.unwrap();
        assert_eq!(pricer.league_setting().as_deref(), Some("Forbidden Rites"));
    }

    const STATS: &str = include_str!("../tests/fixtures/trade_stats.json");
    const RING: &str = "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81\n--------\n+68 to maximum Life\n+31% to Fire Resistance";

    /// A fake trade site: the live 1.0 league list (plus `extra` while it is set), the stat
    /// list, and "Invalid query" to every search, as the real site answers a search in a
    /// league it does not run.
    fn trade_refusing(
        extra: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> test_server::TestServer {
        test_server::TestServer::start(move |_, path| {
            match path {
            TRADE_PATH if extra.load(std::sync::atomic::Ordering::SeqCst) => (
                200,
                TRADE_LEAGUES.replace(
                    r#"{"id":"Standard""#,
                    r#"{"id":"Forbidden Rites","realm":"poe2","text":"Forbidden Rites"},{"id":"Standard""#,
                ),
            ),
            TRADE_PATH => (200, TRADE_LEAGUES.into()),
            "/api/trade2/data/stats" => (200, STATS.into()),
            p if p.starts_with("/api/trade2/search/") => {
                (400, r#"{"error":{"code":2,"message":"Invalid query"}}"#.into())
            }
            _ => (404, "{}".into()),
        }
        })
    }

    fn trade_pricer(trade: &test_server::TestServer) -> Pricer {
        let down = test_server::closed_url();
        Pricer::new(Config {
            trade_url: trade.url.clone(),
            ..scout_config(&down, Duration::ZERO)
        })
    }

    /// No search is ever sent for a league the trade site does not list: before the first
    /// search the list is fetched and a dead league in Settings goes back to automatic.
    #[tokio::test]
    async fn a_dead_league_in_settings_is_never_searched() {
        let trade = trade_refusing(std::sync::Arc::default());
        let pricer = trade_pricer(&trade);
        pricer.set_league(Some("Forbidden Rites".into()));
        let _ = pricer.price_rare(&item(RING), RareOptions::default()).await;
        assert_eq!(trade.count("/api/trade2/search/poe2/Forbidden%20Rites"), 0);
        assert_eq!(pricer.league_setting(), None);
        assert_eq!(pricer.ended_league().as_deref(), Some("Forbidden Rites"));
    }

    /// A league that started after the cached trade list (launch day) is not taken as
    /// ended: the list is fetched again first, and the league the player set stays.
    #[tokio::test]
    async fn a_league_newer_than_the_cached_list_is_kept() {
        let trade = trade_refusing(std::sync::Arc::default());
        let pricer = trade_pricer(&trade);
        pricer.seed_trade_leagues(&["Standard", "Hardcore"]);
        pricer.set_league(Some("Conquerors of Wraeclast".into()));
        let _ = pricer.price_rare(&item(RING), RareOptions::default()).await;
        assert_eq!(
            pricer.league_setting().as_deref(),
            Some("Conquerors of Wraeclast")
        );
        assert_eq!(pricer.ended_league(), None);
        // Once before the search, once to explain the fake site's refusal.
        assert_eq!(trade.count(TRADE_PATH), 2);

        // A private league typed by hand is never taken as ended.
        pricer.set_league(Some("My Race (PL12345)".into()));
        let _ = pricer.price_rare(&item(RING), RareOptions::default()).await;
        assert_eq!(
            pricer.league_setting().as_deref(),
            Some("My Race (PL12345)")
        );
    }

    /// A league that ends while the app runs: the site's bare "Invalid query" is told as
    /// "the trade site does not know the league", and the setting goes back to automatic.
    #[tokio::test]
    async fn invalid_query_for_a_league_that_ended_says_so() {
        let listed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let trade = trade_refusing(listed.clone());
        let pricer = trade_pricer(&trade);
        pricer.set_league(Some("Forbidden Rites".into()));
        pricer.refresh_leagues(true).await.unwrap();
        assert_eq!(pricer.league_setting().as_deref(), Some("Forbidden Rites"));
        // The league ends.
        listed.store(false, std::sync::atomic::Ordering::SeqCst);
        let err = pricer
            .price_rare(&item(RING), RareOptions::default())
            .await
            .unwrap_err();
        assert!(
            matches!(&err, Error::TradeUnknownLeague(l) if l == "Forbidden Rites"),
            "{err:?}"
        );
        assert_eq!(trade.count("/api/trade2/search/poe2/Forbidden%20Rites"), 1);
        assert_eq!(pricer.league_setting(), None);
        assert_eq!(pricer.ended_league().as_deref(), Some("Forbidden Rites"));

        // A league the site lists keeps the site's own message.
        let err = pricer
            .price_rare(&item(RING), RareOptions::default())
            .await
            .unwrap_err();
        assert!(
            matches!(&err, Error::Rejected(m) if m == "Invalid query"),
            "{err:?}"
        );
    }

    /// `cargo test -p pricing -- --ignored live_league_list --nocapture` prints the merged
    /// list the picker shows (trade site, poe.ninja, poe2scout).
    #[tokio::test]
    #[ignore]
    async fn live_league_list() {
        let pricer = Pricer::new(Config::default());
        let list = pricer
            .refresh_leagues(true)
            .await
            .expect("a source answers");
        eprintln!("league list: {list:?}");
        assert!(list.iter().any(|l| l.name == "Standard"));
    }

    #[tokio::test]
    async fn the_saved_list_is_shown_while_no_source_answers() {
        let down = test_server::TestServer::start(|_, _| (503, "{}".into()));
        let config = Config {
            trade_url: down.url.clone(),
            ..scout_config(&down.url, Duration::ZERO)
        };
        let pricer = Pricer::new(config);
        pricer.seed_leagues(vec![
            "Conquerors of Wraeclast".into(),
            "Old League".into(),
            "Standard".into(),
        ]);
        assert_eq!(pricer.known_leagues().len(), 3, "before any fetch");
        assert!(
            pricer.refresh_leagues(true).await.is_err(),
            "nothing to save"
        );
        let names: Vec<String> = pricer.known_leagues().into_iter().map(|l| l.name).collect();
        assert_eq!(
            names,
            vec!["Conquerors of Wraeclast", "Old League", "Standard"]
        );
        assert!(pricer.leagues_age().is_some(), "not asked again at once");
    }

    const NINJA_INDEX: &str = include_str!("fixtures/ninja_index_state.json");

    /// Fake poe.ninja serving the real index-state (`status` 200) or failing with `status`.
    fn ninja_index(
        status: std::sync::Arc<std::sync::atomic::AtomicU16>,
    ) -> test_server::TestServer {
        test_server::TestServer::start(move |_, path| {
            let status = status.load(std::sync::atomic::Ordering::SeqCst);
            match path {
                "/poe2/api/data/index-state" if status == 200 => (200, NINJA_INDEX.into()),
                "/poe2/api/data/index-state" => (status, "{}".into()),
                _ => (404, "{}".into()),
            }
        })
    }

    const INDEX: &str = "/poe2/api/data/index-state";

    fn ok() -> std::sync::Arc<std::sync::atomic::AtomicU16> {
        std::sync::Arc::new(std::sync::atomic::AtomicU16::new(200))
    }

    #[tokio::test]
    async fn the_picker_lists_every_league_poe_ninja_names() {
        // poe2scout names only one of the two running leagues.
        let scout = scout_server(leagues(&[
            ("Past League", false),
            ("Old League", true),
            ("HC Old League", true),
            ("Standard", false),
        ]));
        let ninja = ninja_index(ok());
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.ninja_retry = Duration::from_secs(60);
        let pricer = pricer_with(config, fake_rare());
        let list = pricer.refresh_leagues(false).await.unwrap();
        let names: Vec<&str> = list.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Conquerors of Wraeclast",
                "Old League",
                "HC Conquerors of Wraeclast",
                "HC Old League",
                "Standard",
                "Hardcore",
            ]
        );
        let current: Vec<&str> = list
            .iter()
            .filter(|l| l.current)
            .map(|l| l.name.as_str())
            .collect();
        assert_eq!(
            current,
            ["Old League"],
            "two leagues running: poe2scout's current one is the blank league"
        );
        pricer.refresh_leagues(false).await.unwrap();
        assert_eq!(ninja.count(INDEX), 1, "cached for ninja_refresh");
    }

    #[tokio::test]
    async fn poe_ninja_down_leaves_poe2scouts_list_and_pauses_a_minute() {
        let scout = scout_server(leagues(&[("Old", false), ("New", true)]));
        let status = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(503));
        let ninja = ninja_index(status.clone());
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        config.ninja_retry = Duration::from_secs(60);
        let pricer = pricer_with(config, fake_rare());
        let names = |l: Vec<LeagueInfo>| l.into_iter().map(|l| l.name).collect::<Vec<_>>();
        assert_eq!(
            names(pricer.refresh_leagues(false).await.unwrap()),
            vec!["New"]
        );
        status.store(200, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(
            names(pricer.refresh_leagues(false).await.unwrap()),
            vec!["New"]
        );
        assert_eq!(ninja.count(INDEX), 1, "not asked again within ninja_retry");

        // poe2scout down too: poe.ninja's list alone would do, but it is paused.
        let down = test_server::TestServer::start(|_, _| (503, "{}".into()));
        let mut config = scout_config(&down.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(
            pricer.refresh_leagues(false).await.unwrap().len(),
            6,
            "poe.ninja alone"
        );
        let mut config = scout_config(&down.url, Duration::ZERO);
        config.ninja_url = test_server::closed_url();
        let pricer = pricer_with(config, fake_rare());
        assert!(matches!(
            pricer.refresh_leagues(false).await,
            Err(Error::ScoutUnavailable(_))
        ));
    }

    #[tokio::test]
    async fn two_leagues_on_poe_ninja_with_none_selected_price_poe2scouts() {
        let list = leagues(&[("Old League", true), ("HC Old League", true)]);
        let scout = scout_server(list);
        let ninja = ninja_index(ok());
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old League");
        assert_eq!(pricer.current_league().as_deref(), Some("Old League"));

        // The selected league is always the one used, listed or typed freely; poe2scout
        // lacking it is an error, never another league's prices.
        let rare = item("Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring");
        for league in [
            "Conquerors of Wraeclast",
            "Old League",
            "My Private League (PL1)",
        ] {
            assert!(pricer.set_league(Some(league.into())));
            assert_eq!(pricer.current_league().as_deref(), Some(league));
            match chaos_league(&pricer).await {
                Ok(priced) => assert_eq!(priced, "Old League"),
                Err(Error::LeagueNotFound(l)) => {
                    assert_ne!(l, "Old League");
                    assert_eq!(l, league);
                }
                Err(e) => panic!("{e:?}"),
            }
            let q = pricer
                .price_rare(&rare, RareOptions::default())
                .await
                .unwrap();
            assert_eq!(q.league, league);
        }
    }

    #[tokio::test]
    async fn a_second_league_starting_keeps_poe2scouts_league() {
        let list = leagues(&[("Old League", true)]);
        let scout = scout_server(list);
        let status = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(503));
        let ninja = ninja_index(status.clone());
        let mut config = scout_config(&scout.url, Duration::ZERO);
        config.ninja_url = ninja.url.clone();
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old League");

        // poe.ninja now lists Conquerors of Wraeclast too: poe2scout's current league stays.
        status.store(200, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(chaos_league(&pricer).await.unwrap(), "Old League");
        assert_eq!(pricer.current_league().as_deref(), Some("Old League"));
    }

    #[tokio::test]
    async fn a_stale_blank_league_with_no_league_now_keeps_no_prices() {
        let list = leagues(&[("A", true)]);
        let server = scout_server(list.clone());
        let config = Config {
            // Every lookup is a full refresh; the hourly league check never runs.
            refresh: Duration::ZERO,
            ..scout_config(&server.url, Duration::from_secs(3600))
        };
        let pricer = pricer_with(config, fake_rare());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "A");
        assert_eq!(pricer.current_league().as_deref(), Some("A"));

        // A ends and nothing runs: with a blank setting no league is decidable, so A's
        // prices go and nothing (rates, the trade league, the current league) falls back
        // to them.
        *list.lock().unwrap() = vec![("A", false)];
        assert!(matches!(chaos_league(&pricer).await, Err(Error::NoLeague)));
        assert!(lock(&pricer.cache).is_none(), "A's snapshot dropped");
        assert!(pricer.rates_snapshot().await.is_none());
        assert_eq!(pricer.current_league(), None);
        let rare = item("Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring");
        assert!(matches!(
            pricer.price_rare(&rare, RareOptions::default()).await,
            Err(Error::NoLeague)
        ));
        assert!(matches!(chaos_league(&pricer).await, Err(Error::NoLeague)));
    }

    #[tokio::test]
    async fn a_snapshot_is_never_served_without_a_target_league() {
        let pricer = pricer_with(
            scout_config(&test_server::closed_url(), Duration::ZERO),
            fake_rare(),
        );
        *lock(&pricer.cache) = Some((Instant::now(), Arc::new(snapshot())));
        assert_eq!(pricer.current_league(), None);
        assert!(pricer.matching().is_none());
        assert_eq!(pricer.league(Some(&snapshot())), None);
    }

    #[tokio::test]
    async fn a_download_that_raced_a_league_change_is_not_stored() {
        let gate = std::sync::Arc::new(std::sync::Barrier::new(2));
        let wait = gate.clone();
        let reached = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = reached.clone();
        let server = test_server::TestServer::start(move |_, path| {
            if path == "/poe2/Leagues" {
                return (
                    200,
                    r#"[{"Value":"A","IsCurrent":true,"DivinePrice":100.0,"BaseCurrencyText":"Exalted Orb"},{"Value":"B","IsCurrent":false,"DivinePrice":100.0,"BaseCurrencyText":"Exalted Orb"}]"#.into(),
                );
            }
            if path.contains("/Currencies/ByCategory?category=currency&") && path.contains("/A/") {
                // Held until the test changed the league.
                seen.store(true, std::sync::atomic::Ordering::SeqCst);
                wait.wait();
                return (
                    200,
                    r#"{"Pages":1,"Items":[{"Text":"Chaos Orb","CurrentPrice":2.0}]}"#.into(),
                );
            }
            (200, r#"{"Pages":1,"Items":[]}"#.into())
        });
        let config = Config {
            league: Some("A".into()),
            ..scout_config(&server.url, Duration::ZERO)
        };
        let pricer = std::sync::Arc::new(pricer_with(config, fake_rare()));
        let task = tokio::spawn({
            let pricer = pricer.clone();
            async move { pricer.warm_up().await }
        });
        while !reached.load(std::sync::atomic::Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // The cache is free while the download runs.
        assert!(lock(&pricer.cache).is_none());
        assert!(pricer.set_league(Some("B".into())));
        tokio::task::spawn_blocking(move || gate.wait())
            .await
            .unwrap();
        task.await.unwrap().unwrap();
        assert!(
            lock(&pricer.cache).is_none(),
            "A's download is not B's prices"
        );
    }

    #[tokio::test]
    async fn a_failed_download_that_raced_a_league_change_does_not_block_the_new_league() {
        let gate = std::sync::Arc::new(std::sync::Barrier::new(2));
        let wait = gate.clone();
        let reached = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = reached.clone();
        let server = test_server::TestServer::start(move |_, path| {
            if path == "/poe2/Leagues" {
                // The first list (A's download) is held until the test changed the league.
                if !seen.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    wait.wait();
                }
                return (
                    200,
                    r#"[{"Value":"B","IsCurrent":true,"DivinePrice":100.0,"BaseCurrencyText":"Exalted Orb"}]"#.into(),
                );
            }
            if path.contains("/Currencies/ByCategory?category=currency&") {
                return (
                    200,
                    r#"{"Pages":1,"Items":[{"Text":"Chaos Orb","CurrentPrice":2.0}]}"#.into(),
                );
            }
            (200, r#"{"Pages":1,"Items":[]}"#.into())
        });
        let config = Config {
            league: Some("A".into()),
            ..scout_config(&server.url, Duration::ZERO)
        };
        let pricer = std::sync::Arc::new(pricer_with(config, fake_rare()));
        let task = tokio::spawn({
            let pricer = pricer.clone();
            async move { chaos_league(&pricer).await }
        });
        while !reached.load(std::sync::atomic::Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(pricer.set_league(Some("B".into())));
        tokio::task::spawn_blocking(move || gate.wait())
            .await
            .unwrap();
        let err = task.await.unwrap().unwrap_err();
        assert!(
            matches!(&err, Error::LeagueNotFound(l) if l == "A"),
            "{err:?}"
        );
        // A's failure is not remembered as B's: B is tried right away.
        assert!(lock(&pricer.scout_failed_at).is_none());
        assert!(lock(&pricer.last_scout_error).is_none());
        assert_eq!(chaos_league(&pricer).await.unwrap(), "B");
    }

    #[tokio::test]
    async fn rare_items_go_to_the_rare_source_with_clamped_options() {
        let fake = std::sync::Arc::new(FakeRare {
            seen: std::sync::Mutex::new(Vec::new()),
        });
        let pricer = offline_pricer(fake.clone());
        let rare = item(
            "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81",
        );
        let q = pricer
            .price_rare(
                &rare,
                RareOptions {
                    range_pct: 200,
                    listings: 20,
                },
            )
            .await
            .unwrap();
        assert_eq!(q.source, "fake");
        assert_eq!(q.skipped_mods, vec!["skipped line".to_string()]);
        // poe2scout was unreachable: remembered, so the next rare check skips it.
        assert!(pricer.scout_failed_at.lock().unwrap().is_some());
        let seen = fake.seen.lock().unwrap();
        assert_eq!(
            seen[0],
            (
                "Standard".to_string(),
                RareOptions {
                    range_pct: 50,
                    listings: 10
                },
                false,
                false
            )
        );
    }

    #[tokio::test]
    async fn edited_filters_go_to_the_rare_source() {
        let fake = std::sync::Arc::new(FakeRare {
            seen: std::sync::Mutex::new(Vec::new()),
        });
        let pricer = offline_pricer(fake.clone());
        let filters = TradeFilters {
            stats: vec![StatFilter {
                id: "pseudo.pseudo_total_life".into(),
                label: "+# total maximum Life".into(),
                enabled: true,
                value: Some(68.0),
                min: Some(80.0),
                max: None,
            }],
            item_level: RangeFilter {
                enabled: false,
                min: None,
                max: None,
            },
            quality: RangeFilter {
                enabled: false,
                min: None,
                max: None,
            },
            required_level: crate::filters::RangeFilter::default(),
            corrupted: ToggleFilter {
                enabled: false,
                value: false,
            },
            category: Some("accessory.ring".into()),
            rarity: TradeRarity::Nonunique,
            base_type: None,
            name: None,
            groups: Vec::new(),
        };
        let q = pricer
            .search_rare(
                &filters,
                RareOptions {
                    range_pct: 10,
                    listings: 30,
                },
            )
            .await
            .unwrap();
        assert_eq!(q.source, "fake");
        let seen = fake.seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].1.listings, 10, "options are clamped");
        assert!(seen[0].3, "searched with the edited filters");
    }

    #[tokio::test]
    async fn currency_never_reaches_the_rare_source_and_a_unique_does() {
        let fake = std::sync::Arc::new(FakeRare {
            seen: std::sync::Mutex::new(Vec::new()),
        });
        let pricer = offline_pricer(fake.clone());
        let currency = item(
            "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 1/20",
        );
        assert!(matches!(
            pricer.price_rare(&currency, RareOptions::default()).await,
            Err(Error::NotTradeable)
        ));
        assert!(fake.seen.lock().unwrap().is_empty());
        // A unique is priced by its rolls through the same source (one search, one fetch).
        let unique = item(
            "Item Class: Body Armours\nRarity: Unique\nTemporalis\nSilk Robe\n--------\nItem Level: 80",
        );
        let _ = pricer.price_rare(&unique, RareOptions::default()).await;
        assert_eq!(fake.seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn options_clamp() {
        let o = RareOptions {
            range_pct: 0,
            listings: 0,
        }
        .clamped();
        assert_eq!(
            o,
            RareOptions {
                range_pct: 1,
                listings: 1
            }
        );
    }

    #[test]
    fn quote_serializes_skipped_mods() {
        let snap = snapshot();
        let q = snap
            .quote(&item("Item Class: Body Armours\nRarity: Unique\nTemporalis\nSilk Robe\n--------\nItem Level: 80"))
            .unwrap();
        let json = serde_json::to_value(&q).unwrap();
        assert_eq!(json["skipped_mods"], serde_json::json!([]));
        assert_eq!(json["filters"], serde_json::Value::Null);
        for key in [
            "source",
            "source_url",
            "league",
            "value",
            "unit",
            "low",
            "high",
            "volume",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
    }

    /// Hits the real API. Run with `cargo test -p pricing -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn live_scout() {
        let pricer = Pricer::new(Config::default());
        let q = pricer
            .price(&item("Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 1/20"))
            .await
            .unwrap()
            .expect("divine orb has a price");
        assert_eq!(q.unit, "Exalted Orb");
        assert!(q.value > 1.0);
    }
}
