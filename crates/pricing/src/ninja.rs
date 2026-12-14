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
//!
//! The league list (`/poe2/api/data/index-state`, its `economyLeagues`) comes from here too:
//! poe.ninja names every league running now, poe2scout may lag behind. One request, cached
//! for `refresh`; a failed one is left alone for `retry_pause` and the last list kept.
//!
//! The overview prices every item against the Divine Orb; converted to exalted through the
//! divine rate it can be far from the in-game ratio of the Exalted Orb pair (Omen of
//! Amelioration: 0.22 div × 488 = 109 ex, while the exchange traded it at about 46-50 ex).
//! So the item being priced also gets its details (`/details`, one request, cached for
//! `refresh` per league and item): the Exalted Orb pair's own rate is used when at least
//! one unit's worth traded in it (`Pair`), else the divine-converted overview.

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
/// The one details request of a check never waits longer than this.
const DETAILS_CAP: Duration = Duration::from_secs(4);
/// The league list request never waits longer than this.
const LEAGUES_CAP: Duration = Duration::from_secs(4);
/// The longest pause after repeated league list failures (see [`leagues_pause`]).
const LEAGUES_MAX_PAUSE: Duration = Duration::from_secs(6 * 60 * 60);

/// How long the league list is left alone after `failures` failed requests in a row:
/// `retry_pause`, doubled per failure, at most [`LEAGUES_MAX_PAUSE`]. A poe.ninja that never
/// answers (blocked on the player's network) costs a few requests, not one per refresh.
pub(crate) fn leagues_pause(retry_pause: Duration, failures: u32) -> Duration {
    let doubled = retry_pause.saturating_mul(1u32 << failures.saturating_sub(1).min(16));
    doubled.min(LEAGUES_MAX_PAUSE)
}
/// Details cached per league at most (oldest dropped first).
const MAX_DETAILS: usize = 256;

/// Which exchange pair a poe.ninja price comes from (`Quote::ninja_pair`).
pub(crate) const PAIR_EXALTED: &str = "exalted";
pub(crate) const PAIR_DIVINE: &str = "divine";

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
    #[serde(rename = "detailsId", default)]
    details_id: Option<String>,
}

/// poe.ninja's index: the leagues it has economy data for.
#[derive(Deserialize)]
struct IndexState {
    #[serde(rename = "economyLeagues")]
    economy_leagues: Vec<IndexLeague>,
}

#[derive(Deserialize)]
struct IndexLeague {
    name: String,
    #[serde(rename = "isPrivate", default)]
    is_private: bool,
}

/// The public economy league names of an index-state answer, in poe.ninja's order; `None`
/// when the body is not one (HTML, no `economyLeagues`) or lists no league.
pub(crate) fn parse_leagues(body: &[u8]) -> Option<Vec<String>> {
    let index = serde_json::from_slice::<IndexState>(body).ok()?;
    let names: Vec<String> = index
        .economy_leagues
        .into_iter()
        .filter(|l| !l.is_private)
        .map(|l| l.name.trim().to_owned())
        .filter(|n| !n.is_empty())
        .collect();
    (!names.is_empty()).then_some(names)
}

#[derive(Clone)]
struct Price {
    exalted: f64,
    per_hour: Option<f64>,
    /// The id of the item's details page (`detailsId`).
    details: String,
}

/// An item's details: what it traded at against other currencies.
#[derive(Deserialize)]
struct Details {
    #[serde(default)]
    pairs: Vec<PairLine>,
}

#[derive(Deserialize)]
struct PairLine {
    id: String,
    /// Units of the pair's currency for one item.
    #[serde(default)]
    rate: Option<f64>,
    /// Traded value in the overview's primary currency (divine).
    #[serde(rename = "volumePrimaryValue", default)]
    volume_primary_value: Option<f64>,
}

/// The Exalted Orb pair of one item: exalted for one unit, units per hour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pair {
    exalted: f64,
    per_hour: f64,
}

impl Pair {
    /// The Exalted Orb pair of a details answer, when it has a rate and at least one unit
    /// of the item traded in it; `None` otherwise. The volume (in divine) is counted in
    /// units at the pair's own price in divine (its rate over `divine_in_exalted`), not at
    /// the overview's price.
    fn parse(body: &[u8], divine_in_exalted: f64) -> Option<Self> {
        let details = serde_json::from_slice::<Details>(body).ok()?;
        let line = details.pairs.iter().find(|p| p.id == PAIR_EXALTED)?;
        let rate = line.rate.filter(|r| r.is_finite() && *r > 0.0)?;
        let volume = line.volume_primary_value.filter(|v| v.is_finite())?;
        if !(divine_in_exalted.is_finite() && divine_in_exalted > 0.0) {
            return None;
        }
        let per_hour = volume / (rate / divine_in_exalted);
        (per_hour >= 1.0).then_some(Self {
            exalted: rate,
            per_hour,
        })
    }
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
    fn parse(body: &[u8], category: &'static str) -> Option<Self> {
        let overview = serde_json::from_slice::<Overview>(body).ok()?;
        let rate = overview.core.rates.exalted;
        if overview.core.primary != "divine" || !rate.is_finite() || rate <= 0.0 {
            return None;
        }
        let names: HashMap<&str, (&str, &str)> = overview
            .items
            .iter()
            .map(|i| {
                let details = i.details_id.as_deref().unwrap_or(i.id.as_str());
                (i.id.as_str(), (i.name.as_str(), details))
            })
            .collect();
        let mut prices = HashMap::new();
        for line in &overview.lines {
            let (Some((name, details)), Some(value)) =
                (names.get(line.id.as_str()), line.primary_value)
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
                    details: format!("{category}/{details}"),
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
                loaded
                    .prices
                    .insert(name.clone(), (price.clone(), cat.fetched));
            }
        }
        loaded
    }

    /// Where to ask for the details of `name` (`<category>/<detailsId>`) and the divine
    /// rate in exalted (to count the pair's volume in units), or `None` for the Divine and
    /// Exalted Orbs (priced by the rate itself) and items poe.ninja does not list.
    pub(crate) fn details_of(&self, name: &str) -> Option<(String, f64)> {
        let key = name.to_lowercase();
        if key == "divine orb" || key == "exalted orb" {
            return None;
        }
        self.prices
            .get(&key)
            .map(|(p, _)| (p.details.clone(), self.divine_in_exalted))
    }

    /// The price of `name`: from its Exalted Orb `pair` when there is one, else the
    /// overview's divine price converted at the divine rate. The Divine and Exalted Orbs
    /// are the rate itself: no pair is named (`ninja_pair` is `None`).
    pub(crate) fn quote(&self, name: &str, pair: Option<Pair>) -> Option<Quote> {
        let key = name.to_lowercase();
        let own = self.prices.get(&key);
        let rate_itself =
            self.divine_in_exalted > 0.0 && (key == "divine orb" || key == "exalted orb");
        let pair = pair.filter(|_| own.is_some() && !rate_itself);
        let exalted = if key == "divine orb" && self.divine_in_exalted > 0.0 {
            self.divine_in_exalted
        } else if key == "exalted orb" && self.divine_in_exalted > 0.0 {
            1.0
        } else if let Some(pair) = pair {
            pair.exalted
        } else {
            own?.0.exalted
        };
        let fetched = own.map_or_else(crate::now_secs, |(_, at)| *at);
        let per_hour = match pair {
            Some(pair) => Some(pair.per_hour),
            None => own.and_then(|(p, _)| p.per_hour),
        };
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
            ninja_pair: (!rate_itself).then(|| {
                if pair.is_some() {
                    PAIR_EXALTED
                } else {
                    PAIR_DIVINE
                }
                .into()
            }),
            samples: Vec::new(),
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
    /// Exalted Orb pairs by `<category>/<detailsId>` of the league: the pair (or `None`
    /// when it had too little volume or the answer failed) and until when it is reused.
    pairs: HashMap<String, (Instant, Option<Pair>)>,
    /// The economy league list as last downloaded, and when.
    leagues: Option<(Instant, Arc<Vec<String>>)>,
    leagues_failed_at: Option<Instant>,
    /// League list requests failed in a row (reset by a good answer).
    leagues_failures: u32,
}

pub(crate) struct Client {
    http: reqwest::Client,
    base: String,
    refresh: Duration,
    retry_pause: Duration,
    state: Mutex<State>,
    /// One league list request at a time: a second caller waits for it and takes its answer.
    leagues_fetch: tokio::sync::Mutex<()>,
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
            leagues_fetch: tokio::sync::Mutex::new(()),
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
                state.pairs.clear();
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
                Fetched::Body(body) => match Category::parse(&body, category) {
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

    /// The leagues poe.ninja has economy data for (see [`parse_leagues`]): one request when
    /// the cached list is older than `refresh`, none while poe.ninja is left alone or within
    /// `retry_pause` of a failed one (the last list is kept then). `None` when there is no
    /// list at all.
    pub(crate) async fn leagues(&self) -> Option<Arc<Vec<String>>> {
        if let Some(answer) = self.leagues_without_request() {
            return answer;
        }
        // One request at a time: a caller that waited here takes the answer just fetched
        // (or the pause after a failure) instead of asking again.
        let _one = self.leagues_fetch.lock().await;
        if let Some(answer) = self.leagues_without_request() {
            return answer;
        }
        let url = format!("{}/poe2/api/data/index-state", self.base);
        let fetched = tokio::time::timeout(LEAGUES_CAP, Self::one(&self.http, &url, "leagues"))
            .await
            .unwrap_or_else(|_| {
                log::warn!(
                    "poe.ninja leagues: no answer within {}s",
                    LEAGUES_CAP.as_secs()
                );
                Fetched::Unreachable
            });
        let list = match fetched {
            Fetched::Body(body) => {
                let list = parse_leagues(&body);
                match &list {
                    Some(list) => log::info!("league list from poe.ninja: {} leagues", list.len()),
                    None => log::warn!("poe.ninja leagues: answer not understood"),
                }
                list
            }
            Fetched::Nothing => {
                log::warn!("poe.ninja leagues: HTTP 404");
                None
            }
            Fetched::Failed | Fetched::Unreachable => None,
        };
        let mut state = lock(&self.state);
        match list {
            Some(list) => {
                let list = Arc::new(list);
                state.leagues = Some((Instant::now(), list.clone()));
                state.leagues_failed_at = None;
                state.leagues_failures = 0;
                Some(list)
            }
            None => {
                state.leagues_failed_at = Some(Instant::now());
                state.leagues_failures = state.leagues_failures.saturating_add(1);
                log::info!(
                    "poe.ninja leagues: not asked again for {} min",
                    leagues_pause(self.retry_pause, state.leagues_failures).as_secs() / 60
                );
                state.leagues.as_ref().map(|(_, list)| list.clone())
            }
        }
    }

    /// The league list when no request is due: `Some(answer)` from the fresh cache, or the
    /// last list while poe.ninja is left alone or within the pause after failures; `None`
    /// when a request is due.
    fn leagues_without_request(&self) -> Option<Option<Arc<Vec<String>>>> {
        let state = lock(&self.state);
        let cached = state.leagues.as_ref();
        if let Some((at, list)) = cached
            && at.elapsed() < self.refresh
        {
            return Some(Some(list.clone()));
        }
        let pause = leagues_pause(self.retry_pause, state.leagues_failures);
        let paused = Self::blocked(&state)
            || state
                .leagues_failed_at
                .is_some_and(|at| at.elapsed() < pause);
        paused.then(|| cached.map(|(_, list)| list.clone()))
    }

    /// The Exalted Orb pair of one item (`details` from [`Loaded::details_of`]): one
    /// request, capped at `DETAILS_CAP`, reused for `refresh` per league and item (a failed
    /// answer for `retry_pause`). `None` while poe.ninja is left alone, for another league
    /// than the one last asked, or when the pair has too little volume.
    pub(crate) async fn pair(
        &self,
        league: &str,
        details: &str,
        divine_in_exalted: f64,
    ) -> Option<Pair> {
        let key = league.to_lowercase();
        {
            let state = lock(&self.state);
            if state.league.as_ref().map(|(k, _)| k.as_str()) != Some(key.as_str()) {
                return None;
            }
            if let Some((until, pair)) = state.pairs.get(details)
                && Instant::now() < *until
            {
                return *pair;
            }
            if Self::blocked(&state) {
                return None;
            }
        }
        let (category, id) = details.split_once('/')?;
        let url = format!(
            "{}/poe2/api/economy/exchange/current/details?league={}&type={category}&id={}",
            self.base,
            crate::encode(league),
            crate::encode(id)
        );
        let label = format!("{category} details");
        let fetched = tokio::time::timeout(DETAILS_CAP, Self::one(&self.http, &url, &label))
            .await
            .unwrap_or(Fetched::Unreachable);
        let (pair, keep) = match fetched {
            Fetched::Body(body) => (Pair::parse(&body, divine_in_exalted), self.refresh),
            Fetched::Nothing => (None, self.refresh),
            Fetched::Failed | Fetched::Unreachable => (None, self.retry_pause),
        };
        let mut state = lock(&self.state);
        if state.league.as_ref().map(|(k, _)| k.as_str()) == Some(key.as_str()) {
            let now = Instant::now();
            state.pairs.retain(|_, (until, _)| now < *until);
            if state.pairs.len() >= MAX_DETAILS
                && let Some(first) = state
                    .pairs
                    .iter()
                    .min_by_key(|(_, (until, _))| *until)
                    .map(|(k, _)| k.clone())
            {
                state.pairs.remove(&first);
            }
            state.pairs.insert(details.to_string(), (now + keep, pair));
        }
        pair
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
    /// Real `/details` answers (Runes of Aldur, 2026-12-01), history trimmed to two days.
    pub(crate) const DETAILS_OMEN: &str = include_str!("fixtures/ninja_details_omen.json");
    /// Greater Essence of Sorcery: its Exalted Orb pair traded a fraction of one unit.
    pub(crate) const DETAILS_THIN: &str = include_str!("fixtures/ninja_details_thin.json");

    fn loaded() -> Loaded {
        let mut cats = HashMap::new();
        cats.insert(
            "Currency",
            Category::parse(CURRENCY.as_bytes(), "Currency").unwrap(),
        );
        cats.insert(
            "Ritual",
            Category::parse(RITUAL.as_bytes(), "Ritual").unwrap(),
        );
        Loaded::merge("Old League", &cats)
    }

    #[test]
    fn the_exalted_pair_wins_when_it_traded() {
        let l = loaded();
        let (details, rate) = l.details_of("Omen of Amelioration").unwrap();
        assert_eq!(details, "Ritual/omen-of-amelioration");
        assert_eq!(rate, l.divine_in_exalted);
        let pair = Pair::parse(DETAILS_OMEN.as_bytes(), rate).unwrap();
        let q = l.quote("Omen of Amelioration", Some(pair)).unwrap();
        assert_eq!((q.value, q.unit.as_str()), (45.86, "Exalted Orb"));
        assert_eq!(q.ninja_pair.as_deref(), Some(PAIR_EXALTED));
        assert_eq!(
            q.volume,
            Some(9),
            "0.8773 div traded / (45.86 ex / 489.8 ex per div) each, not / 0.2018 div"
        );

        let q = l.quote("Omen of Amelioration", None).unwrap();
        assert!((q.value - 98.84).abs() < 0.01, "{}", q.value);
        assert_eq!(q.ninja_pair.as_deref(), Some(PAIR_DIVINE));
    }

    #[test]
    fn a_thin_or_missing_exalted_pair_is_ignored() {
        // 0.0003416 div traded at 0.25 ex (0.00051 div): 0.67 of one unit.
        assert!(Pair::parse(DETAILS_THIN.as_bytes(), 489.8).is_none());
        let no_rate = DETAILS_OMEN.replace("\"rate\":45.86,", "");
        assert!(Pair::parse(no_rate.as_bytes(), 489.8).is_none());
        let no_exalted =
            DETAILS_OMEN.replace("\"id\":\"exalted\",\"rate\"", "\"id\":\"other\",\"rate\"");
        assert!(Pair::parse(no_exalted.as_bytes(), 489.8).is_none());
        assert!(Pair::parse(b"<html>", 489.8).is_none());
        assert!(Pair::parse(DETAILS_OMEN.as_bytes(), 0.0).is_none());
    }

    #[test]
    fn the_rate_itself_prices_divine_and_exalted() {
        let l = loaded();
        assert!(l.details_of("Divine Orb").is_none());
        assert!(l.details_of("Exalted Orb").is_none());
        assert!(l.details_of("Unknown").is_none());
        let pair = Pair::parse(DETAILS_OMEN.as_bytes(), 489.8);
        let ex = l.quote("Exalted Orb", pair).unwrap();
        assert_eq!(ex.value, 1.0);
        assert_eq!(ex.ninja_pair, None, "the rate itself, not a pair");
        let div = l.quote("Divine Orb", None).unwrap();
        assert_eq!((div.value, div.unit.as_str()), (1.0, "Divine Orb"));
        assert_eq!(div.ninja_pair, None, "the rate itself, not \"via Divine\"");
        assert!(l.quote("Unknown", pair).is_none());
    }

    #[test]
    fn prices_per_unit_in_exalted_or_divine() {
        let mut cats = HashMap::new();
        cats.insert(
            "Currency",
            Category::parse(CURRENCY.as_bytes(), "Currency").unwrap(),
        );
        cats.insert(
            "Ritual",
            Category::parse(RITUAL.as_bytes(), "Ritual").unwrap(),
        );
        let l = Loaded::merge("Old League", &cats);
        let q = l.quote("Omen of Amelioration", None).unwrap();
        assert_eq!(q.unit, "Exalted Orb");
        assert!((q.value - 98.84).abs() < 0.01, "{}", q.value);
        assert_eq!(q.volume, Some(18));
        assert_eq!(q.source, "poe.ninja");
        assert!(q.fetched_at.is_some());
        let d = l.quote("omen of light", None).unwrap();
        assert_eq!(d.unit, "Divine Orb");
        assert_eq!(d.value, 9.55);
        assert_eq!(l.quote("Divine Orb", None).unwrap().unit, "Divine Orb");
        assert_eq!(l.quote("Exalted Orb", None).unwrap().value, 1.0);
        assert!(l.quote("Unknown", None).is_none());
    }

    #[test]
    fn an_unexpected_primary_is_refused() {
        let body = RITUAL.replace("\"primary\":\"divine\"", "\"primary\":\"chaos\"");
        assert!(Category::parse(body.as_bytes(), "Ritual").is_none());
        assert!(Category::parse(b"<html>", "Ritual").is_none());
    }

    #[test]
    fn economy_leagues_come_from_the_index_state() {
        let body = include_bytes!("fixtures/ninja_index_state.json");
        assert_eq!(
            parse_leagues(body).unwrap(),
            vec![
                "Conquerors of Wraeclast",
                "Old League",
                "HC Conquerors of Wraeclast",
                "HC Old League",
                "Standard",
                "Hardcore",
            ],
            "economy leagues only: no SSF, no private build leagues"
        );
        let private =
            r#"{"economyLeagues":[{"name":"Mine (PL1)","isPrivate":true},{"name":" A "}]}"#;
        assert_eq!(parse_leagues(private.as_bytes()).unwrap(), vec!["A"]);
        assert!(parse_leagues(br#"{"economyLeagues":[]}"#).is_none());
        assert!(parse_leagues(CURRENCY.as_bytes()).is_none(), "an overview");
        assert!(parse_leagues(b"<html>").is_none());
    }

    #[test]
    fn league_list_failures_back_off_up_to_a_cap() {
        let pause = Duration::from_secs(60);
        assert_eq!(leagues_pause(pause, 0), pause);
        assert_eq!(leagues_pause(pause, 1), pause);
        assert_eq!(leagues_pause(pause, 2), pause * 2);
        assert_eq!(leagues_pause(pause, 4), pause * 8);
        assert_eq!(leagues_pause(pause, 30), LEAGUES_MAX_PAUSE);
    }

    /// B18 of the 1.0.2 QA: two refreshes at once asked poe.ninja twice, and a poe.ninja
    /// that never answers was asked (and waited for) on every refresh.
    #[tokio::test]
    async fn concurrent_league_requests_share_one_and_failures_back_off() {
        let server = crate::test_server::TestServer::start(|_, _| {
            (
                200,
                r#"{"economyLeagues":[{"name":"Standard"}]}"#.to_string(),
            )
        });
        let client = Client::new(
            &server.url,
            "exiled-test",
            Duration::from_secs(1800),
            Duration::from_secs(60),
        );
        let (a, b) = tokio::join!(client.leagues(), client.leagues());
        assert_eq!(a.unwrap().as_slice(), ["Standard"]);
        assert_eq!(b.unwrap().as_slice(), ["Standard"]);
        assert_eq!(server.count("/poe2/api/data/index-state"), 1);

        let down = crate::test_server::TestServer::start(|_, _| (500, String::new()));
        let client = Client::new(
            &down.url,
            "exiled-test",
            Duration::from_secs(1800),
            Duration::from_secs(60),
        );
        let (a, b) = tokio::join!(client.leagues(), client.leagues());
        assert!(a.is_none() && b.is_none());
        assert!(client.leagues().await.is_none());
        assert_eq!(
            down.count("/poe2/api/data/index-state"),
            1,
            "one try, then a pause"
        );
    }

    #[tokio::test]
    #[ignore = "hits the live poe.ninja"]
    async fn live_leagues() {
        let client = Client::new(
            "https://poe.ninja",
            "exiled/0.2.0 (+https://exiled.denilsonlehner.com)",
            Duration::from_secs(1800),
            Duration::from_secs(60),
        );
        let list = client.leagues().await.expect("poe.ninja lists leagues");
        eprintln!("poe.ninja economy leagues: {list:?}");
        assert!(list.len() >= 2);
    }

    #[tokio::test]
    #[ignore = "hits the live poe.ninja"]
    async fn live_omen_price() {
        let client = Client::new(
            "https://poe.ninja",
            "exiled/0.2.0 (+https://exiledoverlay.com)",
            Duration::from_secs(1800),
            Duration::from_secs(60),
        );
        let started = Instant::now();
        let answer = client.get("Old League").await;
        eprintln!("took {:?}", started.elapsed());
        match answer {
            Answer::Prices(l) => {
                eprintln!("prices={}", l.prices.len());
                for name in [
                    "Omen of Amelioration",
                    "Chaos Orb",
                    "Essence of the Abyss",
                    "Masterwork Rune",
                    "Orb of Alchemy",
                ] {
                    let Some((details, divine)) = l.details_of(name) else {
                        eprintln!("{name}: not listed");
                        continue;
                    };
                    let pair = client.pair("Old League", &details, divine).await;
                    let q = l.quote(name, pair).unwrap();
                    eprintln!(
                        "{name}: {} {} ({:?} pair; divine-converted {:.2} ex; vol {:?}/h)",
                        q.value,
                        q.unit,
                        q.ninja_pair,
                        divine * l.divine_in_exalted,
                        q.volume
                    );
                }
                assert!(l.quote("Omen of Amelioration", None).is_some());
            }
            Answer::Unreachable => panic!("unreachable"),
            Answer::NoPrices => panic!("no prices"),
        }
    }
}
