//! poe.ninja (PoE2 economy, documented public API at poe.ninja/docs/api): exchange-traded
//! stackables (currency, omens, runes, soul cores, essences, fragments...). The app asks
//! poe.ninja itself, one request per category when the cache is older than `REFRESH` (poe2
//! lists refresh about hourly), only while the player prices a stackable, never in the
//! background. Cached in memory by league and category; a league poe.ninja does not list
//! is simply absent, never replaced by another league. A category that fails (429, 5xx,
//! timeout) keeps what it had and is asked again on the next check; the whole download is
//! capped at `TOTAL_CAP`. When poe.ninja cannot be reached (some ISPs block it) and there is
//! nothing cached, it is left alone for `UNREACHABLE` (a minute, so a VPN turned on works on
//! the next click; never saved to disk) and poe2scout answers as an estimate.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::Quote;

/// Exchange categories poe.ninja lists for PoE2 that hold stackables (no gems, no uniques).
pub(crate) const CATEGORIES: &[&str] = &[
    "Currency",
    "Fragments",
    "Abyss",
    "UncutGems",
    "Essences",
    "SoulCores",
    "Idols",
    "Runes",
    "Ritual",
    "Expedition",
    "Delirium",
    "Breach",
    "Verisium",
];

pub(crate) const UNREACHABLE: Duration = Duration::from_secs(60);
/// Cached prices older than this are not served.
pub(crate) const FRESH: Duration = Duration::from_secs(3 * 60 * 60);
const TOTAL_CAP: Duration = Duration::from_secs(8);

#[derive(Deserialize)]
struct Overview {
    core: Core,
    #[serde(default)]
    lines: Vec<Line>,
    #[serde(default)]
    items: Vec<ItemRef>,
}

#[derive(Deserialize)]
struct Core {
    rates: Rates,
    #[serde(default)]
    primary: String,
}

#[derive(Deserialize)]
struct Rates {
    exalted: f64,
}

#[derive(Deserialize)]
struct Line {
    id: String,
    #[serde(rename = "primaryValue", default)]
    primary_value: Option<f64>,
    #[serde(rename = "volumePrimaryValue", default)]
    volume_primary_value: Option<f64>,
}

#[derive(Deserialize)]
struct ItemRef {
    id: String,
    name: String,
}

#[derive(Clone, Copy)]
struct Price {
    exalted: f64,
    per_hour: Option<f64>,
}

/// One category's prices as last downloaded.
struct Category {
    at: Instant,
    fetched: u64,
    divine_in_exalted: f64,
    prices: HashMap<String, Price>,
}

impl Category {
    /// `None` when the body is not a usable overview (HTML, an unexpected primary currency).
    fn parse(body: &[u8]) -> Option<Self> {
        let overview = serde_json::from_slice::<Overview>(body).ok()?;
        let rate = overview.core.rates.exalted;
        if overview.core.primary != "divine" || !rate.is_finite() || rate <= 0.0 {
            return None;
        }
        let names: HashMap<&str, &str> = overview
            .items
            .iter()
            .map(|i| (i.id.as_str(), i.name.as_str()))
            .collect();
        let mut prices = HashMap::new();
        for line in &overview.lines {
            let (Some(name), Some(value)) = (names.get(line.id.as_str()), line.primary_value)
            else {
                continue;
            };
            if !value.is_finite() || value <= 0.0 {
                continue;
            }
            let per_hour = line
                .volume_primary_value
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| v / value);
            prices.insert(
                name.to_lowercase(),
                Price {
                    exalted: value * rate,
                    per_hour,
                },
            );
        }
        Some(Self {
            at: Instant::now(),
            fetched: crate::now_secs(),
            divine_in_exalted: rate,
            prices,
        })
    }

    fn empty() -> Self {
        Self {
            at: Instant::now(),
            fetched: crate::now_secs(),
            divine_in_exalted: 0.0,
            prices: HashMap::new(),
        }
    }

    fn usable(&self) -> bool {
        self.at.elapsed() < FRESH
    }
}

/// The prices of one league, as served.
pub(crate) struct Loaded {
    league: String,
    divine_in_exalted: f64,
    prices: HashMap<String, (Price, u64)>,
}

impl Loaded {
    fn merge(league: &str, categories: &HashMap<&'static str, Category>) -> Self {
        let mut loaded = Self {
            league: league.to_string(),
            divine_in_exalted: 0.0,
            prices: HashMap::new(),
        };
        for cat in categories.values().filter(|c| c.usable()) {
            if cat.divine_in_exalted > 0.0 {
                loaded.divine_in_exalted = cat.divine_in_exalted;
            }
            for (name, price) in &cat.prices {
                loaded.prices.insert(name.clone(), (*price, cat.fetched));
            }
        }
        loaded
    }

    pub(crate) fn quote(&self, name: &str) -> Option<Quote> {
        let key = name.to_lowercase();
        let own = self.prices.get(&key);
        let exalted = if key == "divine orb" && self.divine_in_exalted > 0.0 {
            self.divine_in_exalted
        } else if key == "exalted orb" && self.divine_in_exalted > 0.0 {
            1.0
        } else {
            own?.0.exalted
        };
        let fetched = own.map_or_else(crate::now_secs, |(_, at)| *at);
        let per_hour = own.and_then(|(p, _)| p.per_hour);
        let (value, unit) = if self.divine_in_exalted > 0.0 && exalted >= self.divine_in_exalted {
            (exalted / self.divine_in_exalted, "Divine Orb")
        } else {
            (exalted, "Exalted Orb")
        };
        Some(Quote {
            source: "poe.ninja".into(),
            source_url: Some("https://poe.ninja".into()),
            league: self.league.clone(),
            value,
            unit: unit.into(),
            low: None,
            high: None,
            volume: per_hour.map(|v| v.round() as u32),
            skipped_mods: Vec::new(),
            filters: None,
            icon: None,
            fetched_at: Some(fetched),
            ninja_unreachable: false,
        })
    }
}

#[derive(Default)]
struct State {
    /// The league asked for, lower case (the key), and as spelled.
    league: Option<(String, String)>,
    categories: HashMap<&'static str, Category>,
    unreachable_since: Option<Instant>,
    failed_at: Option<Instant>,
}

pub(crate) struct Client {
    http: reqwest::Client,
    base: String,
    refresh: Duration,
    retry_pause: Duration,
    state: Mutex<State>,
}

pub(crate) enum Answer {
    Prices(Arc<Loaded>),
    Unreachable,
    NoPrices,
}

enum Fetched {
    Body(Vec<u8>),
    Nothing,
    Failed,
    Unreachable,
}

fn lock(state: &Mutex<State>) -> std::sync::MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Client {
    pub(crate) fn new(
        base: &str,
        user_agent: &str,
        refresh: Duration,
        retry_pause: Duration,
    ) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(Duration::from_secs(6))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("valid reqwest client");
        Self {
            http,
            base: base.trim_end_matches('/').to_string(),
            refresh,
            retry_pause,
            state: Mutex::new(State::default()),
        }
    }

    /// Whether poe.ninja is being left alone because it could not be reached and nothing
    /// is cached.
    pub(crate) fn unreachable(&self) -> bool {
        let state = lock(&self.state);
        Self::blocked(&state) && Self::merged(&state).is_none()
    }

    fn blocked(state: &State) -> bool {
        state
            .unreachable_since
            .is_some_and(|at| at.elapsed() < UNREACHABLE)
    }

    fn merged(state: &State) -> Option<Arc<Loaded>> {
        let (_, name) = state.league.as_ref()?;
        let loaded = Loaded::merge(name, &state.categories);
        (!loaded.prices.is_empty()).then(|| Arc::new(loaded))
    }

    fn answer(state: &State) -> Answer {
        match Self::merged(state) {
            Some(loaded) => Answer::Prices(loaded),
            None if Self::blocked(state) => Answer::Unreachable,
            None => Answer::NoPrices,
        }
    }

    /// Prices for `league`, downloading the categories that are due (all at once, capped at
    /// `TOTAL_CAP`). Never holds the lock while waiting for the network.
    pub(crate) async fn get(&self, league: &str) -> Answer {
        let key = league.to_lowercase();
        let due: Vec<&'static str> = {
            let mut state = lock(&self.state);
            if state.league.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
                state.league = Some((key.clone(), league.to_string()));
                state.categories.clear();
                state.failed_at = None;
            }
            let paused = Self::blocked(&state)
                || state
                    .failed_at
                    .is_some_and(|at| at.elapsed() < self.retry_pause);
            if paused {
                return Self::answer(&state);
            }
            CATEGORIES
                .iter()
                .copied()
                .filter(|c| {
                    state
                        .categories
                        .get(c)
                        .is_none_or(|cat| cat.at.elapsed() >= self.refresh)
                })
                .collect()
        };
        if due.is_empty() {
            return Self::answer(&lock(&self.state));
        }
        let results = self.fetch(league, due).await;
        let mut state = lock(&self.state);
        if state.league.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
            return Answer::NoPrices;
        }
        let (mut failed, mut unreachable) = (false, false);
        for (category, result) in results {
            match result {
                Fetched::Body(body) => match Category::parse(&body) {
                    Some(cat) => {
                        state.categories.insert(category, cat);
                    }
                    None => {
                        log::warn!("poe.ninja {category}: answer not understood");
                        failed = true;
                    }
                },
                Fetched::Nothing => {
                    state.categories.insert(category, Category::empty());
                }
                Fetched::Failed => failed = true,
                Fetched::Unreachable => {
                    failed = true;
                    unreachable = true;
                }
            }
        }
        state.failed_at = failed.then(Instant::now);
        log::info!(
            "poe.ninja prices for {league}: {} categories cached{}",
            state.categories.len(),
            if failed { " (some failed)" } else { "" }
        );
        let has_data = Self::merged(&state).is_some();
        state.unreachable_since = (unreachable && !has_data).then(Instant::now);
        Self::answer(&state)
    }

    async fn fetch(
        &self,
        league: &str,
        categories: Vec<&'static str>,
    ) -> Vec<(&'static str, Fetched)> {
        let mut set = tokio::task::JoinSet::new();
        for category in &categories {
            let http = self.http.clone();
            let url = format!(
                "{}/poe2/api/economy/exchange/current/overview?league={}&type={category}",
                self.base,
                crate::encode(league)
            );
            let category = *category;
            set.spawn(async move { (category, Self::one(&http, &url, category).await) });
        }
        let mut done = Vec::new();
        let _ = tokio::time::timeout(TOTAL_CAP, async {
            while let Some(joined) = set.join_next().await {
                if let Ok(result) = joined {
                    done.push(result);
                }
            }
        })
        .await;
        set.abort_all();
        for category in categories {
            if !done.iter().any(|(c, _)| *c == category) {
                done.push((category, Fetched::Unreachable));
            }
        }
        done
    }

    async fn one(http: &reqwest::Client, url: &str, category: &str) -> Fetched {
        match http.get(url).send().await {
            Ok(res) if res.status().is_success() => match res.bytes().await {
                Ok(body) => Fetched::Body(body.to_vec()),
                Err(e) => {
                    log::warn!("poe.ninja {category}: body not read ({})", e.without_url());
                    Fetched::Failed
                }
            },
            Ok(res) if res.status() == reqwest::StatusCode::NOT_FOUND => Fetched::Nothing,
            Ok(res) => {
                log::warn!("poe.ninja {category}: HTTP {}", res.status().as_u16());
                Fetched::Failed
            }
            Err(e) if e.is_connect() || e.is_timeout() => {
                log::warn!("poe.ninja {category}: not reached ({})", e.without_url());
                Fetched::Unreachable
            }
            Err(e) => {
                log::warn!("poe.ninja {category}: request failed ({})", e.without_url());
                Fetched::Failed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const CURRENCY: &str = include_str!("fixtures/ninja_currency.json");
    pub(crate) const RITUAL: &str = include_str!("fixtures/ninja_ritual.json");

    #[test]
    fn prices_per_unit_in_exalted_or_divine() {
        let mut cats = HashMap::new();
        cats.insert("Currency", Category::parse(CURRENCY.as_bytes()).unwrap());
        cats.insert("Ritual", Category::parse(RITUAL.as_bytes()).unwrap());
        let l = Loaded::merge("Runes of Aldur", &cats);
        let q = l.quote("Omen of Amelioration").unwrap();
        assert_eq!(q.unit, "Exalted Orb");
        assert!((q.value - 98.84).abs() < 0.01, "{}", q.value);
        assert_eq!(q.volume, Some(18));
        assert_eq!(q.source, "poe.ninja");
        assert!(q.fetched_at.is_some());
        let d = l.quote("omen of light").unwrap();
        assert_eq!(d.unit, "Divine Orb");
        assert_eq!(d.value, 9.55);
        assert_eq!(l.quote("Divine Orb").unwrap().unit, "Divine Orb");
        assert_eq!(l.quote("Exalted Orb").unwrap().value, 1.0);
        assert!(l.quote("Unknown").is_none());
    }

    #[test]
    fn an_unexpected_primary_is_refused() {
        let body = RITUAL.replace("\"primary\":\"divine\"", "\"primary\":\"chaos\"");
        assert!(Category::parse(body.as_bytes()).is_none());
        assert!(Category::parse(b"<html>").is_none());
    }

    #[tokio::test]
    #[ignore = "hits the live poe.ninja"]
    async fn live_omen_price() {
        let client = Client::new(
            "https://poe.ninja",
            "exiled/0.2.0 (+https://exiled.denilsonlehner.com)",
            Duration::from_secs(1800),
            Duration::from_secs(60),
        );
        let started = Instant::now();
        let answer = client.get("Runes of Aldur").await;
        eprintln!("took {:?}", started.elapsed());
        match answer {
            Answer::Prices(l) => {
                let q = l.quote("Omen of Amelioration");
                eprintln!("{q:?} categories={}", l.prices.len());
                assert!(q.is_some());
            }
            Answer::Unreachable => panic!("unreachable"),
            Answer::NoPrices => panic!("no prices"),
        }
    }
}
