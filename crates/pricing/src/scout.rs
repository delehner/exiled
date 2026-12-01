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
}

impl ScoutItem {
    /// The lookup key of the item (its name, for uniques) and its icon URL.
    pub(crate) fn icon(&self) -> Option<(String, String)> {
        let url = self.icon_url.clone()?;
        let key = self.name.clone().unwrap_or_else(|| self.text.clone());
        Some((key, url))
    }

    pub(crate) fn into_entry(self) -> Option<(String, Entry)> {
        let price = self.current_price?;
        let history: Vec<f64> = self
            .price_logs
            .iter()
            .flatten()
            .filter_map(|l| l.price)
            .collect();
        let low = history.iter().copied().fold(f64::INFINITY, f64::min);
        let high = history.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let key = self.name.unwrap_or(self.text);
        Some((
            key,
            Entry {
                price,
                low: low.is_finite().then_some(low),
                high: high.is_finite().then_some(high),
                volume: self.current_quantity,
            },
        ))
    }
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

    /// poe2scout's current challenge league, `None` when none is marked current.
    pub(crate) async fn current_league(&self) -> Result<Option<League>, Error> {
        Ok(self.leagues().await?.into_iter().find(|l| l.is_current))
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
            None => leagues
                .into_iter()
                .find(|l| l.is_current)
                .ok_or(Error::NoLeague),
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
    fn encodes_league_names() {
        assert_eq!(encode("Forbidden Rites"), "Forbidden%20Rites");
        assert_eq!(encode("HC Forbidden Rites"), "HC%20Forbidden%20Rites");
    }
}
