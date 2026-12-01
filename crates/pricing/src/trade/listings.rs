//! Fetched listings → one price in one currency.

use serde::Deserialize;

use crate::{Error, Snapshot};

#[derive(Debug, Deserialize)]
pub(crate) struct SearchResponse {
    pub id: String,
    #[serde(default)]
    pub result: Vec<String>,
    pub total: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FetchResponse {
    /// Entries can be `null` when a listing disappeared between search and fetch.
    #[serde(default)]
    pub result: Vec<Option<FetchEntry>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FetchEntry {
    pub listing: Listing,
    /// The listed item (its `icon` is the item's art on GGG's CDN).
    #[serde(default)]
    pub item: Option<TradeItem>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TradeItem {
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Listing {
    pub price: Option<Price>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Price {
    pub amount: f64,
    pub currency: String,
}

/// Trade currency ids (from `data/static`) → names used by poe2scout.
const CURRENCY_NAMES: &[(&str, &str)] = &[
    ("wisdom", "Scroll of Wisdom"),
    ("transmute", "Orb of Transmutation"),
    (
        "greater-orb-of-transmutation",
        "Greater Orb of Transmutation",
    ),
    (
        "perfect-orb-of-transmutation",
        "Perfect Orb of Transmutation",
    ),
    ("aug", "Orb of Augmentation"),
    ("greater-orb-of-augmentation", "Greater Orb of Augmentation"),
    ("perfect-orb-of-augmentation", "Perfect Orb of Augmentation"),
    ("chance", "Orb of Chance"),
    ("alch", "Orb of Alchemy"),
    ("chaos", "Chaos Orb"),
    ("greater-chaos-orb", "Greater Chaos Orb"),
    ("perfect-chaos-orb", "Perfect Chaos Orb"),
    ("vaal", "Vaal Orb"),
    ("regal", "Regal Orb"),
    ("greater-regal-orb", "Greater Regal Orb"),
    ("perfect-regal-orb", "Perfect Regal Orb"),
    ("exalted", "Exalted Orb"),
    ("greater-exalted-orb", "Greater Exalted Orb"),
    ("perfect-exalted-orb", "Perfect Exalted Orb"),
    ("divine", "Divine Orb"),
    ("annul", "Orb of Annulment"),
    ("artificers", "Artificer's Orb"),
    ("fracturing-orb", "Fracturing Orb"),
    ("mirror", "Mirror of Kalandra"),
    ("hinekoras-lock", "Hinekora's Lock"),
    ("lesser-jewellers-orb", "Lesser Jeweller's Orb"),
    ("greater-jewellers-orb", "Greater Jeweller's Orb"),
    ("perfect-jewellers-orb", "Perfect Jeweller's Orb"),
    ("scrap", "Armourer's Scrap"),
    ("whetstone", "Blacksmith's Whetstone"),
    ("etcher", "Arcanist's Etcher"),
    ("bauble", "Glassblower's Bauble"),
    ("gcp", "Gemcutter's Prism"),
];

pub(crate) fn currency_name(id: &str) -> Option<&'static str> {
    CURRENCY_NAMES
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, name)| *name)
}

/// The price part of a quote, before source/league/URL are filled in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Summary {
    pub value: f64,
    pub unit: String,
    pub low: f64,
    pub high: f64,
    pub count: u32,
}

/// Median, min and max of the cheapest `n` listings, in one currency.
///
/// With poe2scout rates, every listing in a known currency is converted to the base
/// currency (shown in divines above one divine). Without rates, only listings in the most
/// common currency are used.
pub(crate) fn summarize(
    fetch: &FetchResponse,
    rates: Option<&Snapshot>,
    n: usize,
) -> Result<Summary, Error> {
    let prices: Vec<&Price> = fetch
        .result
        .iter()
        .flatten()
        .filter_map(|e| e.listing.price.as_ref())
        .filter(|p| p.amount > 0.0)
        .collect();
    if prices.is_empty() {
        return Err(Error::NoListings);
    }

    let (mut values, unit, scale) = match rates {
        Some(snap) => {
            let values: Vec<f64> = prices
                .iter()
                .filter_map(|p| {
                    let rate = snap.currency_value(currency_name(&p.currency)?)?;
                    Some(p.amount * rate)
                })
                .collect();
            let mut sorted = values.clone();
            sorted.sort_by(f64::total_cmp);
            sorted.truncate(n);
            let (scale, unit) = match median(&sorted) {
                Some(m) => snap.display_scale(m, ""),
                None => (1.0, snap.unit.clone()),
            };
            (values, unit, scale)
        }
        None => {
            let mut counts: Vec<(&str, usize)> = Vec::new();
            for p in &prices {
                match counts.iter_mut().find(|(c, _)| *c == p.currency) {
                    Some((_, k)) => *k += 1,
                    None => counts.push((&p.currency, 1)),
                }
            }
            // Ties go to the currency listed first (the cheapest listings).
            let best = counts
                .iter()
                .fold(None::<(&str, usize)>, |acc, &(c, k)| match acc {
                    Some((_, best)) if best >= k => acc,
                    _ => Some((c, k)),
                })
                .map(|(c, _)| c);
            let unit = best
                .map(|c| {
                    currency_name(c)
                        .map(str::to_string)
                        .unwrap_or_else(|| c.to_string())
                })
                .unwrap_or_default();
            let values = prices
                .iter()
                .filter(|p| Some(p.currency.as_str()) == best)
                .map(|p| p.amount)
                .collect();
            (values, unit, 1.0)
        }
    };

    values.sort_by(f64::total_cmp);
    values.truncate(n);
    let (Some(value), Some(low), Some(high)) = (median(&values), values.first(), values.last())
    else {
        return Err(Error::NoConvertibleListings);
    };
    Ok(Summary {
        value: value / scale,
        unit,
        low: low / scale,
        high: high / scale,
        count: values.len() as u32,
    })
}

fn median(sorted: &[f64]) -> Option<f64> {
    let len = sorted.len();
    match len {
        0 => None,
        _ if len % 2 == 1 => Some(sorted[len / 2]),
        _ => Some((sorted[len / 2 - 1] + sorted[len / 2]) / 2.0),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::Entry;

    fn fetch() -> FetchResponse {
        serde_json::from_str(include_str!("../../tests/fixtures/trade_fetch.json")).unwrap()
    }

    fn rates(divine: f64) -> Snapshot {
        let entry = |price| Entry {
            price,
            low: None,
            high: None,
            volume: None,
        };
        Snapshot {
            icons: std::collections::HashMap::new(),
            league: "Forbidden Rites".into(),
            unit: "Exalted Orb".into(),
            divine_price: Some(divine),
            currency: HashMap::from([("Regal Orb".to_string(), entry(0.5))]),
            uniques: HashMap::new(),
        }
    }

    #[test]
    fn parses_real_search_response() {
        let s: SearchResponse =
            serde_json::from_str(include_str!("../../tests/fixtures/trade_search.json")).unwrap();
        assert!(!s.id.is_empty());
        assert_eq!(s.result.len(), 12);
        assert!(s.total.unwrap() >= 12);
    }

    #[test]
    fn converts_with_scout_rates() {
        // Fixture: 2 listings at 1 regal, 8 at 1 exalted. Regal = 0.5 ex.
        let s = summarize(&fetch(), Some(&rates(400.0)), 10).unwrap();
        assert_eq!(s.unit, "Exalted Orb");
        assert_eq!(s.count, 10);
        assert_eq!(s.low, 0.5);
        assert_eq!(s.high, 1.0);
        assert_eq!(s.value, 1.0);
    }

    #[test]
    fn takes_only_the_cheapest_n() {
        let s = summarize(&fetch(), Some(&rates(400.0)), 3).unwrap();
        assert_eq!(s.count, 3);
        assert_eq!(s.value, 0.5);
        assert_eq!(s.high, 1.0);
    }

    #[test]
    fn shows_divines_when_expensive() {
        let s = summarize(&fetch(), Some(&rates(0.5)), 10).unwrap();
        assert_eq!(s.unit, "Divine Orb");
        assert_eq!(s.value, 2.0);
    }

    #[test]
    fn without_rates_uses_the_most_common_currency() {
        let s = summarize(&fetch(), None, 10).unwrap();
        assert_eq!(s.unit, "Exalted Orb");
        assert_eq!(s.count, 8);
        assert_eq!(s.value, 1.0);
    }

    #[test]
    fn unknown_currencies_are_dropped() {
        let f: FetchResponse = serde_json::from_str(
            r#"{"result":[null,{"listing":{"price":{"amount":3,"currency":"made-up"}}},{"listing":{"price":null}}]}"#,
        )
        .unwrap();
        assert!(matches!(
            summarize(&f, Some(&rates(400.0)), 10),
            Err(Error::NoConvertibleListings)
        ));
        let empty: FetchResponse = serde_json::from_str(r#"{"result":[]}"#).unwrap();
        assert!(matches!(
            summarize(&empty, None, 10),
            Err(Error::NoListings)
        ));
    }

    #[test]
    fn median_of_even_and_odd() {
        assert_eq!(median(&[1.0, 2.0, 3.0]), Some(2.0));
        assert_eq!(median(&[1.0, 2.0, 3.0, 5.0]), Some(2.5));
        assert_eq!(median(&[]), None);
    }
}
