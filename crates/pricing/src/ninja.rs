//! poe.ninja (PoE2 economy, documented public API at poe.ninja/docs/api): exchange-traded
//! stackables (currency, omens, runes, soul cores, essences, fragments...). The app asks
//! poe.ninja itself, one request per category when the cache is older than `REFRESH` (poe2
//! lists refresh about hourly), only while the player prices a stackable, never in the
//! background. Cached in memory by league; a league poe.ninja does not list is simply
//! absent, never replaced by another league. When poe.ninja cannot be reached (some ISPs
//! block it), it is left alone for `UNREACHABLE` and poe2scout answers as an estimate.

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

pub(crate) const REFRESH: Duration = Duration::from_secs(30 * 60);
pub(crate) const UNREACHABLE: Duration = Duration::from_secs(30 * 60);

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

pub(crate) struct Loaded {
    league: String,
    fetched: u64,
    divine_in_exalted: f64,
    prices: HashMap<String, Price>,
}

impl Loaded {
    fn new(league: &str, fetched: u64) -> Self {
        Self {
            league: league.to_string(),
            fetched,
            divine_in_exalted: 0.0,
            prices: HashMap::new(),
        }
    }

    fn add(&mut self, body: &[u8]) -> bool {
        let Ok(overview) = serde_json::from_slice::<Overview>(body) else {
            return false;
        };
        let rate = overview.core.rates.exalted;
        if overview.core.primary != "divine" || !rate.is_finite() || rate <= 0.0 {
            return false;
        }
        self.divine_in_exalted = rate;
        let names: HashMap<&str, &str> = overview
            .items
            .iter()
            .map(|i| (i.id.as_str(), i.name.as_str()))
            .collect();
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
            self.prices.insert(
                name.to_lowercase(),
                Price {
                    exalted: value * rate,
                    per_hour,
                },
            );
        }
        true
    }

    pub(crate) fn quote(&self, name: &str) -> Option<Quote> {
        let key = name.to_lowercase();
        let exalted = if key == "divine orb" {
            self.divine_in_exalted
        } else if key == "exalted orb" {
            1.0
        } else {
            self.prices.get(&key)?.exalted
        };
        if exalted <= 0.0 {
            return None;
        }
        let per_hour = self.prices.get(&key).and_then(|p| p.per_hour);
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
            fetched_at: Some(self.fetched),
            ninja_unreachable: false,
        })
    }
}

#[derive(Default)]
struct State {
    league: Option<String>,
    loaded: Option<Arc<Loaded>>,
    checked: Option<Instant>,
    unreachable_since: Option<Instant>,
}

pub(crate) struct Client {
    http: reqwest::Client,
    base: String,
    state: Mutex<State>,
}

pub(crate) enum Answer {
    Prices(Arc<Loaded>),
    Unreachable,
    NoPrices,
}

impl Client {
    pub(crate) fn new(base: &str, user_agent: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("valid reqwest client");
        Self {
            http,
            base: base.trim_end_matches('/').to_string(),
            state: Mutex::new(State::default()),
        }
    }

    pub(crate) async fn get(&self, league: &str) -> Answer {
        let key = league.to_lowercase();
        {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state
                .unreachable_since
                .is_some_and(|at| at.elapsed() < UNREACHABLE)
            {
                return Answer::Unreachable;
            }
            if state.league.as_deref() == Some(key.as_str())
                && state.checked.is_some_and(|at| at.elapsed() < REFRESH)
            {
                return state
                    .loaded
                    .clone()
                    .map_or(Answer::NoPrices, Answer::Prices);
            }
        }
        let result = self.fetch_all(league).await;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match result {
            Err(()) => {
                state.unreachable_since = Some(Instant::now());
                state.league = None;
                state.loaded = None;
                Answer::Unreachable
            }
            Ok(loaded) => {
                state.unreachable_since = None;
                state.league = Some(key);
                state.checked = Some(Instant::now());
                state.loaded = loaded.clone();
                loaded.map_or(Answer::NoPrices, Answer::Prices)
            }
        }
    }

    pub(crate) fn unreachable(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .unreachable_since
            .is_some_and(|at| at.elapsed() < UNREACHABLE)
    }

    async fn one(&self, league: &str, category: &str) -> Result<Option<Vec<u8>>, ()> {
        let url = format!(
            "{}/poe2/api/economy/exchange/current/overview?league={}&type={category}",
            self.base,
            crate::encode(league)
        );
        match self.http.get(&url).send().await {
            Ok(res) if res.status().is_success() => Ok(res.bytes().await.ok().map(|b| b.to_vec())),
            Ok(_) => Ok(None),
            Err(e) if e.is_connect() || e.is_timeout() => Err(()),
            Err(_) => Ok(None),
        }
    }

    /// `Err` only when poe.ninja cannot be reached; `Ok(None)` when it answered but lists
    /// nothing for this league.
    async fn fetch_all(&self, league: &str) -> Result<Option<Arc<Loaded>>, ()> {
        let mut loaded = Loaded::new(league, crate::now_secs());
        let mut any = false;
        if let Some(body) = self.one(league, CATEGORIES[0]).await? {
            any |= loaded.add(&body);
        }
        for category in &CATEGORIES[1..] {
            if let Some(body) = self.one(league, category).await? {
                any |= loaded.add(&body);
            }
        }
        Ok(any.then(|| Arc::new(loaded)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const CURRENCY: &str = r#"{"core":{"items":[],"rates":{"exalted":436.0,"chaos":9.6},"primary":"divine","secondary":"chaos"},"lines":[{"id":"exalted-orb","primaryValue":0.0022935,"volumePrimaryValue":9000},{"id":"chaos-orb","primaryValue":0.05}],"items":[{"id":"exalted-orb","name":"Exalted Orb","category":"Currency"},{"id":"chaos-orb","name":"Chaos Orb","category":"Currency"}]}"#;
    pub(crate) const RITUAL: &str = r#"{"core":{"items":[],"rates":{"exalted":436.0,"chaos":9.6},"primary":"divine"},"lines":[{"id":"omen-of-amelioration","primaryValue":0.047,"volumePrimaryValue":47,"sparkline":{"totalChange":1,"data":[]}},{"id":"omen-of-light","primaryValue":1.5,"volumePrimaryValue":3}],"items":[{"id":"omen-of-amelioration","name":"Omen of Amelioration","category":"Ritual"},{"id":"omen-of-light","name":"Omen of Light","category":"Ritual"}]}"#;

    #[test]
    fn prices_per_unit_in_exalted_or_divine() {
        let mut l = Loaded::new("Runes of Aldur", 1_000);
        assert!(l.add(CURRENCY.as_bytes()));
        assert!(l.add(RITUAL.as_bytes()));
        let q = l.quote("Omen of Amelioration").unwrap();
        assert_eq!(q.unit, "Exalted Orb");
        assert!((q.value - 20.492).abs() < 1e-3, "{}", q.value);
        assert_eq!(q.volume, Some(1000));
        assert_eq!(
            (q.source.as_str(), q.fetched_at),
            ("poe.ninja", Some(1_000))
        );
        let d = l.quote("omen of light").unwrap();
        assert_eq!(d.unit, "Divine Orb");
        assert_eq!(d.value, 1.5);
        assert_eq!(l.quote("Divine Orb").unwrap().unit, "Divine Orb");
        assert_eq!(l.quote("Exalted Orb").unwrap().value, 1.0);
        assert!(l.quote("Unknown").is_none());
    }

    #[test]
    fn an_unexpected_primary_is_refused() {
        let mut l = Loaded::new("X", 0);
        let body = RITUAL.replace("\"primary\":\"divine\"", "\"primary\":\"chaos\"");
        assert!(!l.add(body.as_bytes()));
        assert!(!l.add(b"<html>"));
        assert!(l.quote("Omen of Light").is_none());
    }
}
