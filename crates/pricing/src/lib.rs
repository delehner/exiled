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
mod scout;
mod trade;

pub use build_cost::{
    BuildCost, BuildCostOptions, BuildProgress, BuildSlot, PerTier, PriceSource, SlotCost, Tier,
    TierOutcome, TierTotal,
};
pub use filters::{RangeFilter, StatFilter, ToggleFilter, TradeFilters, TradeRarity};

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use item_parser::{Item, Rarity};
use serde::Serialize;
use tokio::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("price source unavailable: {0}")]
    Http(#[from] reqwest::Error),
    #[error("league not found in price source")]
    NoLeague,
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
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `None` = the source's current challenge league.
    pub league: Option<String>,
    pub scout_url: String,
    /// Origin of the PoE 2 trade API (`/api/trade2/...`) and site (`/trade2/...`).
    pub trade_url: String,
    pub user_agent: String,
    pub refresh: Duration,
    /// How long a trade search result is reused for the same league and query.
    pub trade_cache_ttl: Duration,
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
                " (+https://exiled.denilsonlehner.com)"
            )
            .into(),
            refresh: Duration::from_secs(60 * 60),
            trade_cache_ttl: Duration::from_secs(5 * 60),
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
        })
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

    /// The default search for an item without searching (may load static data such as the
    /// stat list). Used by the build cost to derive its tiers.
    fn filters<'a>(
        &'a self,
        _item: &'a Item,
        _options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        Box::pin(async { Err(Error::NotTradeable) })
    }

    /// Same as [`RarePriceSource::filters`], but only from data already loaded: never a
    /// request and never a wait. `None` when it can't be built (no stat list loaded, no
    /// matching mods) or the source has no editable search. For the "Edit search" panel
    /// when a check found no price (e.g. no listings).
    fn editable_search(&self, _item: &Item, _options: RareOptions) -> Option<ItemSearch> {
        None
    }

    /// How long until one more search and fetch would pass the source's rate limiter;
    /// zero when they would pass now.
    fn ready_in(&self) -> Duration {
        Duration::ZERO
    }
}

/// With no snapshot yet, a failed poe2scout download is not retried by rare checks for
/// this long, so a dead aggregator doesn't stall every trade lookup.
const SCOUT_RETRY: Duration = Duration::from_secs(60);

pub struct Pricer {
    config: Config,
    scout: scout::Client,
    rare: Box<dyn RarePriceSource>,
    cache: Mutex<Option<(Instant, Arc<Snapshot>)>>,
    scout_failed_at: std::sync::Mutex<Option<Instant>>,
    /// Build cost results per (league, search body), kept longer than the trade cache so a
    /// cancelled or interrupted build price resumes where it stopped.
    build_cache: build_cost::Cache,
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
        Self {
            config,
            scout,
            rare,
            cache: Mutex::new(None),
            scout_failed_at: std::sync::Mutex::new(None),
            build_cache: build_cost::Cache::default(),
        }
    }

    /// Downloads prices ahead of the first check (the full download takes seconds).
    pub async fn warm_up(&self) -> Result<(), Error> {
        let mut cache = self.cache.lock().await;
        self.refresh(&mut cache).await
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
        let mut cache = self.cache.lock().await;
        self.refresh(&mut cache).await?;
        Ok(cache.as_ref().and_then(|(_, snap)| snap.quote(item)))
    }

    /// Price of a normal, magic or rare item from the rare source (one search and one
    /// fetch at most). The poe2scout snapshot, when available, converts currencies.
    pub async fn price_rare(&self, item: &Item, options: RareOptions) -> Result<Quote, Error> {
        if !matches!(item.rarity, Rarity::Normal | Rarity::Magic | Rarity::Rare) {
            return Err(Error::NotTradeable);
        }
        self.rare_quote(RareSearch::Item(item), options).await
    }

    /// The item's default trade search as editable filters, without searching and
    /// without any request (only data already loaded). For a check that built a search
    /// but got no price (no listings, rate limit, a rejected search), so the player can
    /// loosen it and search again. `None` for items the trade search doesn't price or
    /// when the search can't be built.
    pub fn editable_search(&self, item: &Item, options: RareOptions) -> Option<ItemSearch> {
        if !matches!(item.rarity, Rarity::Normal | Rarity::Magic | Rarity::Rare) {
            return None;
        }
        self.rare.editable_search(item, options.clamped())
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
        let snapshot = self.rates().await;
        let league = self.league(snapshot.as_deref()).ok_or(Error::NoLeague)?;
        self.rare
            .quote(RareRequest {
                search,
                league: &league,
                rates: snapshot.as_deref(),
                options: options.clamped(),
            })
            .await
    }

    /// The poe2scout snapshot for converting trade prices, refreshed when stale. `None`
    /// when poe2scout is down; trade still works then if the league is configured, so a
    /// recent poe2scout failure is not retried here.
    async fn rates(&self) -> Option<Arc<Snapshot>> {
        let mut cache = self.cache.lock().await;
        let recently_failed = self
            .scout_failed_at
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some_and(|at| at.elapsed() < SCOUT_RETRY);
        if cache.is_some() || !recently_failed {
            let _ = self.refresh(&mut cache).await;
        }
        cache.as_ref().map(|(_, snap)| snap.clone())
    }

    /// The snapshot's league, else the configured one.
    fn league(&self, snapshot: Option<&Snapshot>) -> Option<String> {
        snapshot
            .map(|s| s.league.clone())
            .or_else(|| self.config.league.clone())
    }

    async fn refresh(&self, cache: &mut Option<(Instant, Arc<Snapshot>)>) -> Result<(), Error> {
        let stale = cache
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() >= self.config.refresh);
        if stale {
            let result = self.scout.snapshot(self.config.league.as_deref()).await;
            *self
                .scout_failed_at
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                result.is_err().then(Instant::now);
            match result {
                Ok(snap) => *cache = Some((Instant::now(), Arc::new(snap))),
                // Keep serving the old snapshot if a refresh fails.
                Err(e) if cache.is_none() => return Err(e),
                Err(_) => {}
            }
        }
        Ok(())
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
    use super::*;

    fn snapshot() -> Snapshot {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}")).unwrap();

        let leagues: Vec<scout::League> =
            serde_json::from_str(&read("scout_leagues.json")).unwrap();
        let league = leagues.into_iter().find(|l| l.is_current).unwrap();
        let page = |f| {
            let p: scout::Page = serde_json::from_str(&read(f)).unwrap();
            p.items
                .into_iter()
                .filter_map(scout::ScoutItem::into_entry)
                .collect()
        };
        Snapshot {
            league: league.value,
            unit: league.base_currency_text.unwrap(),
            divine_price: league.divine_price,
            currency: page("scout_currency.json"),
            uniques: page("scout_uniques.json"),
        }
    }

    fn item(text: &str) -> Item {
        item_parser::parse(text).unwrap()
    }

    #[test]
    fn parses_real_responses() {
        let snap = snapshot();
        assert_eq!(snap.league, "Forbidden Rites");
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
    fn unique_quote_by_name() {
        let snap = snapshot();
        let q = snap
            .quote(&item("Item Class: Body Armours\nRarity: Unique\nTemporalis\nSilk Robe\n--------\nItem Level: 80"))
            .unwrap();
        assert_eq!(q.source, "poe2scout");
        assert_eq!(q.league, "Forbidden Rites");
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
        struct Shared(std::sync::Arc<FakeRare>);
        impl RarePriceSource for Shared {
            fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
                self.0.quote(req)
            }
            fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
                self.0.warm_up()
            }
        }
        let config = Config {
            league: Some("Standard".into()),
            // Nothing listens there: poe2scout is unavailable, trade still works.
            scout_url: "http://127.0.0.1:9".into(),
            ..Config::default()
        };
        Pricer::with_rare_source(config, Box::new(Shared(rare)))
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
            corrupted: ToggleFilter {
                enabled: false,
                value: false,
            },
            category: Some("accessory.ring".into()),
            rarity: TradeRarity::Nonunique,
            base_type: None,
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
    async fn uniques_and_currency_never_reach_the_rare_source() {
        let fake = std::sync::Arc::new(FakeRare {
            seen: std::sync::Mutex::new(Vec::new()),
        });
        let pricer = offline_pricer(fake.clone());
        let unique = item(
            "Item Class: Body Armours\nRarity: Unique\nTemporalis\nSilk Robe\n--------\nItem Level: 80",
        );
        assert!(matches!(
            pricer.price_rare(&unique, RareOptions::default()).await,
            Err(Error::NotTradeable)
        ));
        assert!(fake.seen.lock().unwrap().is_empty());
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
