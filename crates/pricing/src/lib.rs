//! Price lookups for parsed items.
//!
//! Today: aggregated prices for currency and uniques from poe2scout, cached in memory and
//! refreshed at most once per `Config::refresh`. Rares (trade API, isolated and optional)
//! come next.

mod scout;

use std::collections::HashMap;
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
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `None` = the source's current challenge league.
    pub league: Option<String>,
    pub scout_url: String,
    pub user_agent: String,
    pub refresh: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            league: None,
            scout_url: "https://api.poe2scout.com".into(),
            user_agent: concat!(
                "exiled/",
                env!("CARGO_PKG_VERSION"),
                " (Path of Exile 2 price-check overlay)"
            )
            .into(),
            refresh: Duration::from_secs(60 * 60),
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
    /// Lowest/highest daily price over the last week, in `unit`.
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// Trade volume reported by the source for the last day.
    pub volume: Option<u32>,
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

        let (scale, unit) = match self.divine_price {
            Some(div) if div > 0.0 && entry.price >= div && item.base_type != "Divine Orb" => {
                (div, "Divine Orb".to_string())
            }
            _ => (1.0, self.unit.clone()),
        };

        Some(Quote {
            source: "poe2scout".into(),
            source_url: Some("https://poe2scout.com".into()),
            league: self.league.clone(),
            value: entry.price / scale,
            unit,
            low: entry.low.map(|v| v / scale),
            high: entry.high.map(|v| v / scale),
            volume: entry.volume,
        })
    }
}

pub struct Pricer {
    config: Config,
    scout: scout::Client,
    cache: Mutex<Option<(Instant, Snapshot)>>,
}

impl Pricer {
    pub fn new(config: Config) -> Self {
        let scout = scout::Client::new(&config.scout_url, &config.user_agent);
        Self {
            config,
            scout,
            cache: Mutex::new(None),
        }
    }

    /// Downloads prices ahead of the first check (the full download takes seconds).
    pub async fn warm_up(&self) -> Result<(), Error> {
        let mut cache = self.cache.lock().await;
        self.refresh(&mut cache).await
    }

    /// Price for an item, or `None` when the source has no data for it.
    pub async fn price(&self, item: &Item) -> Result<Option<Quote>, Error> {
        if !matches!(item.rarity, Rarity::Currency | Rarity::Unique | Rarity::Gem) {
            return Ok(None);
        }
        let mut cache = self.cache.lock().await;
        self.refresh(&mut cache).await?;
        Ok(cache.as_ref().and_then(|(_, snap)| snap.quote(item)))
    }

    async fn refresh(&self, cache: &mut Option<(Instant, Snapshot)>) -> Result<(), Error> {
        let stale = cache
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() >= self.config.refresh);
        if stale {
            match self.scout.snapshot(self.config.league.as_deref()).await {
                Ok(snap) => *cache = Some((Instant::now(), snap)),
                // Keep serving the old snapshot if a refresh fails.
                Err(e) if cache.is_none() => return Err(e),
                Err(_) => {}
            }
        }
        Ok(())
    }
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
