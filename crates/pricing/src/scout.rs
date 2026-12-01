//! poe2scout (https://poe2scout.com, MIT, open API at api.poe2scout.com).
//!
//! Prices come in the league's base currency (exalted). We download whole categories
//! (`perPage=250`) on refresh and answer lookups from memory: never one request per item.

use std::collections::HashMap;

use serde::Deserialize;

use crate::{Entry, Error, Snapshot, encode, http_reason};

pub(crate) const CURRENCY_CATEGORIES: &[&str] = &[
    "currency",
    "fragments",
    "runes",
    "essences",
    "ultimatum",
    "expedition",
    "ritual",
    "vaultkeys",
    "breach",
    "abyss",
    "uncutgems",
    "lineagesupportgems",
    "delirium",
    "incursion",
    "idol",
    "verisium",
    "vaal",
];

pub(crate) const UNIQUE_CATEGORIES: &[&str] = &[
    "accessory",
    "armour",
    "flask",
    "jewel",
    "map",
    "weapon",
    "sanctum",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct League {
    pub value: String,
    pub is_current: bool,
    pub divine_price: Option<f64>,
    pub base_currency_text: Option<String>,
    /// The league's base currency, with its icon (on GGG's CDN).
    #[serde(default)]
    pub default_currency: Option<DefaultCurrency>,
}

/// poe2scout's `DefaultCurrency`: the league's base currency and its icon URL.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct DefaultCurrency {
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Page {
    pub pages: u32,
    pub items: Vec<ScoutItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct ScoutItem {
    /// Currency name, or "Name Base" for uniques.
    pub text: String,
    /// Unique name only.
    pub name: Option<String>,
    pub current_price: Option<f64>,
    pub current_quantity: Option<u32>,
    /// Icon of the item on GGG's CDN, as poe2scout links it (`web.poecdn.com` only is used).
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub price_logs: Vec<Option<PriceLog>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PriceLog {
    pub price: Option<f64>,
    pub quantity: Option<u32>,
}

impl ScoutItem {
    /// The lookup key of the item (its name, for uniques) and its icon URL.
    pub(crate) fn icon(&self) -> Option<(String, String)> {
        let url = self.icon_url.clone()?;
        let key = self.name.clone().unwrap_or_else(|| self.text.clone());
        Some((key, url))
    }

    pub(crate) fn into_entry(self) -> Option<(String, Entry)> {
        let current = self.current_price?;
        let logs: Vec<(f64, u32)> = self
            .price_logs
            .iter()
            .flatten()
            .filter_map(|l| Some((l.price?, l.quantity.unwrap_or(0))))
            .filter(|(p, _)| p.is_finite())
            .collect();
        let key = self.name.unwrap_or(self.text);
        let (price, low, high) = robust(current, self.current_quantity, &logs);
        Some((
            key,
            Entry {
                price,
                low,
                high,
                volume: self.current_quantity,
            },
        ))
    }
}

/// A price log needs this many traded units to count as a market price.
const SOLID: u32 = 10;

/// The price, and the low/high of the week, in the base unit. poe2scout's current price can
/// come from a few units only (a stack of omens priced by one trade at several times the
/// week's price); then the volume-weighted median of the well-traded days stands in for
/// it. The range always contains the price and is made of well-traded days when there are
/// any.
fn robust(
    current: f64,
    quantity: Option<u32>,
    logs: &[(f64, u32)],
) -> (f64, Option<f64>, Option<f64>) {
    // Well traded: at least SOLID units and a twentieth of the busiest day's.
    let floor = logs
        .iter()
        .map(|(_, q)| *q / 20)
        .max()
        .unwrap_or(0)
        .max(SOLID);
    let solid: Vec<(f64, u32)> = logs.iter().copied().filter(|(_, q)| *q >= floor).collect();
    let price = if quantity.unwrap_or(0) < SOLID && solid.len() >= 2 {
        weighted_median(&solid)
    } else {
        current
    };
    let basis = if solid.is_empty() { logs } else { &solid };
    let low = basis.iter().map(|(p, _)| *p).fold(price, f64::min);
    let high = basis.iter().map(|(p, _)| *p).fold(price, f64::max);
    (price, Some(low), Some(high))
}

fn weighted_median(logs: &[(f64, u32)]) -> f64 {
    let mut sorted = logs.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = sorted.iter().map(|(_, q)| f64::from(*q)).sum();
    let mut seen = 0.0;
    for (price, q) in &sorted {
        seen += f64::from(*q);
        if seen * 2.0 >= total {
            return *price;
        }
    }
    sorted.last().map_or(0.0, |(p, _)| *p)
}

/// Whether `name` is a hardcore variant of a league (poe2scout prefixes them with "HC ").
fn is_hardcore(name: &str) -> bool {
    name.eq_ignore_ascii_case("hardcore") || name.to_ascii_lowercase().starts_with("hc ")
}

/// The league to use when the player set none: the only softcore league poe2scout marks
/// current (else the only current one). With two leagues running at once, poe2scout marks
/// several as current and there is no way to know which one the player is in, so nothing is
/// guessed: `None`, and the player picks the league in Settings.
pub(crate) fn default_league(leagues: &[League]) -> Option<&League> {
    let mut current: Vec<&League> = leagues.iter().filter(|l| l.is_current).collect();
    let softcore = current.iter().filter(|l| !is_hardcore(&l.value)).count();
    if softcore == 1 {
        current.retain(|l| !is_hardcore(&l.value));
    }
    (current.len() == 1).then(|| current.remove(0))
}

fn default_league_owned(leagues: Vec<League>) -> Option<League> {
    let name = default_league(&leagues)?.value.clone();
    leagues.into_iter().find(|l| l.value == name)
}

pub(crate) struct Client {
    http: reqwest::Client,
    base_url: String,
}

impl Client {
    pub(crate) fn new(base_url: &str, user_agent: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(std::time::Duration::from_secs(20))
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()
            .expect("valid reqwest client");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// Any failure (no connection, timeout, error status, a body in another format) is
    /// [`Error::ScoutUnavailable`] with a short reason, never the URL.
    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.base_url);
        let unavailable = |e: reqwest::Error| Error::ScoutUnavailable(http_reason(&e));
        let res = self
            .http
            .get(&url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(unavailable)?;
        res.json().await.map_err(unavailable)
    }

    pub(crate) async fn leagues(&self) -> Result<Vec<League>, Error> {
        self.get("/poe2/Leagues").await
    }

    /// The league used when none is set (see [`default_league`]), `None` when it is
    /// ambiguous or there is none.
    pub(crate) async fn current_league(&self) -> Result<Option<League>, Error> {
        Ok(default_league_owned(self.leagues().await?))
    }

    /// The league named `name` (case-insensitive; poe2scout's spelling is kept), or the
    /// current one for `None`.
    pub(crate) async fn find_league(&self, name: Option<&str>) -> Result<League, Error> {
        let leagues = self.leagues().await?;
        match name {
            Some(name) => leagues
                .into_iter()
                .find(|l| l.value.eq_ignore_ascii_case(name))
                .ok_or_else(|| Error::LeagueNotFound(name.to_owned())),
            None => default_league_owned(leagues).ok_or(Error::NoLeague),
        }
    }

    /// All prices of `league` (from [`Client::find_league`] or
    /// [`Client::current_league`], so the league list is not fetched twice).
    pub(crate) async fn snapshot(&self, league: League) -> Result<Snapshot, Error> {
        let path_league = encode(&league.value);
        let mut currency = HashMap::new();
        let mut icons = HashMap::new();
        for cat in CURRENCY_CATEGORIES {
            self.fetch_category(&path_league, "Currencies", cat, &mut currency, &mut icons)
                .await?;
        }
        let mut uniques = HashMap::new();
        for cat in UNIQUE_CATEGORIES {
            self.fetch_category(&path_league, "Uniques", cat, &mut uniques, &mut icons)
                .await?;
        }
        let unit = league
            .base_currency_text
            .unwrap_or_else(|| "Exalted Orb".into());
        if let Some(url) = league.default_currency.and_then(|c| c.icon_url) {
            icons.insert(unit.clone(), url);
        }

        Ok(Snapshot {
            league: league.value,
            unit,
            divine_price: league.divine_price,
            currency,
            uniques,
            icons,
        })
    }

    async fn fetch_category(
        &self,
        league: &str,
        kind: &str,
        category: &str,
        into: &mut HashMap<String, Entry>,
        icons: &mut HashMap<String, String>,
    ) -> Result<(), Error> {
        let mut page = 1;
        loop {
            let res: Page = self
                .get(&format!(
                    "/poe2/Leagues/{league}/{kind}/ByCategory?category={category}&page={page}&perPage=250"
                ))
                .await?;
            for item in res.items {
                icons.extend(item.icon());
                into.extend(item.into_entry());
            }
            if page >= res.pages {
                return Ok(());
            }
            page += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thin_current_price_does_not_beat_the_weeks_traded_price() {
        // Omen of Amelioration: today's price from 4 units, the week from hundreds.
        let logs = [
            (524.4, 18),
            (140.6, 868),
            (121.3, 1662),
            (112.9, 1332),
            (100.1, 1084),
        ];
        let (price, low, high) = robust(881.2, Some(4), &logs);
        assert!((price - 121.3).abs() < 1e-9, "{price}");
        assert!(low.unwrap() <= price && price <= high.unwrap());
        assert!(high.unwrap() < 200.0, "the thin day is not the range's top");
    }

    #[test]
    fn a_well_traded_current_price_stands_and_the_range_contains_it() {
        let logs = [(10.0, 50), (12.0, 60)];
        let (price, low, high) = robust(30.0, Some(500), &logs);
        assert_eq!(price, 30.0);
        assert_eq!((low, high), (Some(10.0), Some(30.0)));
        // No usable history: the price alone.
        assert_eq!(robust(5.0, Some(1), &[]), (5.0, Some(5.0), Some(5.0)));
    }

    fn league(name: &str, current: bool) -> League {
        League {
            value: name.into(),
            is_current: current,
            divine_price: None,
            base_currency_text: None,
            default_currency: None,
        }
    }

    #[test]
    fn two_leagues_running_are_never_guessed() {
        let two = vec![
            league("Forbidden Rites", true),
            league("HC Forbidden Rites", true),
            league("Runes of Aldur", true),
            league("HC Runes of Aldur", true),
            league("Standard", false),
        ];
        assert!(default_league(&two).is_none());
    }

    #[test]
    fn the_one_softcore_current_league_is_the_default() {
        let one = vec![
            league("HC New", true),
            league("New", true),
            league("Old", false),
        ];
        assert_eq!(default_league(&one).unwrap().value, "New");
        assert!(default_league(&[league("Old", false)]).is_none());
        let only_hc = vec![league("HC New", true), league("Standard", false)];
        assert_eq!(default_league(&only_hc).unwrap().value, "HC New");
    }

    #[test]
    fn encodes_league_names() {
        assert_eq!(encode("Forbidden Rites"), "Forbidden%20Rites");
        assert_eq!(encode("HC Forbidden Rites"), "HC%20Forbidden%20Rites");
    }
}
