//! poe2scout (https://poe2scout.com, MIT, open API at api.poe2scout.com).
//!
//! Prices come in the league's base currency (exalted). We download whole categories
//! (`perPage=250`) on refresh and answer lookups from memory: never one request per item.

use std::collections::HashMap;

use serde::Deserialize;

use crate::{Entry, Error, Snapshot};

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
    #[serde(default)]
    pub price_logs: Vec<Option<PriceLog>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PriceLog {
    pub price: Option<f64>,
}

impl ScoutItem {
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
            .build()
            .expect("valid reqwest client");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.base_url);
        let res = self.http.get(&url).send().await?.error_for_status()?;
        Ok(res.json().await?)
    }

    pub(crate) async fn snapshot(&self, league: Option<&str>) -> Result<Snapshot, Error> {
        let leagues: Vec<League> = self.get("/poe2/Leagues").await?;
        let league = match league {
            Some(name) => leagues.into_iter().find(|l| l.value == name),
            None => leagues.into_iter().find(|l| l.is_current),
        }
        .ok_or(Error::NoLeague)?;

        let path_league = encode(&league.value);
        let mut currency = HashMap::new();
        for cat in CURRENCY_CATEGORIES {
            self.fetch_category(&path_league, "Currencies", cat, &mut currency)
                .await?;
        }
        let mut uniques = HashMap::new();
        for cat in UNIQUE_CATEGORIES {
            self.fetch_category(&path_league, "Uniques", cat, &mut uniques)
                .await?;
        }

        Ok(Snapshot {
            league: league.value,
            unit: league
                .base_currency_text
                .unwrap_or_else(|| "Exalted Orb".into()),
            divine_price: league.divine_price,
            currency,
            uniques,
        })
    }

    async fn fetch_category(
        &self,
        league: &str,
        kind: &str,
        category: &str,
        into: &mut HashMap<String, Entry>,
    ) -> Result<(), Error> {
        let mut page = 1;
        loop {
            let res: Page = self
                .get(&format!(
                    "/poe2/Leagues/{league}/{kind}/ByCategory?category={category}&page={page}&perPage=250"
                ))
                .await?;
            into.extend(res.items.into_iter().filter_map(ScoutItem::into_entry));
            if page >= res.pages {
                return Ok(());
            }
            page += 1;
        }
    }
}

/// Minimal percent-encoding for a league name in a URL path.
fn encode(s: &str) -> String {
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

    #[test]
    fn encodes_league_names() {
        assert_eq!(encode("Forbidden Rites"), "Forbidden%20Rites");
        assert_eq!(encode("HC Forbidden Rites"), "HC%20Forbidden%20Rites");
    }
}
