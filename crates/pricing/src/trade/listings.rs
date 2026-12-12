//! Fetched listings → one price in one currency.

use serde::Deserialize;

use crate::page::{ListedMod, SellerStatus, TradeListing};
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
    #[serde(default)]
    pub id: String,
    pub listing: Listing,
    #[serde(default)]
    pub item: Option<ListedItem>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Listing {
    pub price: Option<Price>,
    pub indexed: Option<String>,
    pub account: Option<Account>,
    pub whisper: Option<String>,
    /// Present on instant buyout listings (the seller's merchant tab): the trade site's
    /// "Travel to Hideout" uses it with the player's own logged-in session. exiled only
    /// reads whether it is there; the token itself is dropped here and never stored, sent
    /// or shown.
    #[serde(default, deserialize_with = "present")]
    pub hideout_token: bool,
}

/// Whether a field holds a non-empty string; its value is discarded.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(d)?;
    Ok(matches!(value, Some(serde_json::Value::String(s)) if !s.is_empty()))
}

#[derive(Debug, Deserialize)]
pub(crate) struct Account {
    /// `null` for an offline seller, an object (`{"league": ..., "status": "afk"}`) otherwise.
    pub online: Option<Online>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Online {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ListedItem {
    /// The item's art on GGG's CDN.
    #[serde(default)]
    pub icon: Option<String>,
    pub ilvl: Option<u32>,
    #[serde(rename = "implicitMods", default, deserialize_with = "mod_lines")]
    pub implicit: Vec<String>,
    #[serde(rename = "explicitMods", default, deserialize_with = "mod_lines")]
    pub explicit: Vec<String>,
    #[serde(rename = "fracturedMods", default, deserialize_with = "mod_lines")]
    pub fractured: Vec<String>,
    #[serde(rename = "runeMods", default, deserialize_with = "mod_lines")]
    pub rune: Vec<String>,
    #[serde(rename = "enchantMods", default, deserialize_with = "mod_lines")]
    pub enchant: Vec<String>,
    #[serde(rename = "craftedMods", default, deserialize_with = "mod_lines")]
    pub crafted: Vec<String>,
}

/// A mod list: plain strings, or objects with a `description` (what the trade site returns
/// now, with the tier and magnitudes beside it). Anything else in the list is skipped, so a
/// new kind of entry never fails the whole answer.
fn mod_lines<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let values = Option::<Vec<serde_json::Value>>::deserialize(d)?;
    Ok(values
        .into_iter()
        .flatten()
        .filter_map(|v| match v {
            serde_json::Value::String(text) => Some(text),
            serde_json::Value::Object(mut o) => match o.remove("description") {
                Some(serde_json::Value::String(text)) => Some(text),
                _ => None,
            },
            _ => None,
        })
        .collect())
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

/// The art of the first listed item that has one (the quote's icon).
pub(crate) fn first_icon(fetch: &FetchResponse) -> Option<String> {
    fetch
        .result
        .iter()
        .flatten()
        .find_map(|entry| entry.item.as_ref()?.icon.clone())
}

/// `[Tag|Text]` → `Text` and `[Text]` → `Text`: the trade site's markup for linked terms.
fn strip_markup(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find(']') else {
            break;
        };
        out.push_str(&rest[..open]);
        let inner = &rest[open + 1..open + close];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// The listings of a fetch response, in the order the search returned them (cheapest
/// first). Entries without a price are dropped.
pub(crate) fn to_listings(fetch: &FetchResponse) -> Vec<TradeListing> {
    fetch
        .result
        .iter()
        .flatten()
        .filter_map(|entry| {
            let price = entry.listing.price.as_ref().filter(|p| p.amount > 0.0)?;
            let mut mods = Vec::new();
            if let Some(item) = &entry.item {
                let groups: [(&'static str, &Vec<String>); 6] = [
                    ("enchant", &item.enchant),
                    ("implicit", &item.implicit),
                    ("fractured", &item.fractured),
                    ("explicit", &item.explicit),
                    ("crafted", &item.crafted),
                    ("rune", &item.rune),
                ];
                for (kind, lines) in groups {
                    mods.extend(lines.iter().map(|text| ListedMod {
                        kind,
                        text: strip_markup(text),
                    }));
                }
            }
            let seller_status = entry
                .listing
                .account
                .as_ref()
                .and_then(|a| a.online.as_ref())
                .map(|o| match o.status.as_deref() {
                    Some("afk") => SellerStatus::Afk,
                    _ => SellerStatus::Online,
                });
            Some(TradeListing {
                id: entry.id.clone(),
                amount: price.amount,
                currency: price.currency.clone(),
                currency_name: currency_name(&price.currency).map(str::to_string),
                indexed: entry.listing.indexed.clone(),
                seller_status,
                item_level: entry.item.as_ref().and_then(|i| i.ilvl),
                mods,
                can_whisper: entry
                    .listing
                    .whisper
                    .as_deref()
                    .is_some_and(|w| !w.is_empty()),
                whisper: entry.listing.whisper.clone().filter(|w| !w.is_empty()),
                instant_buyout: entry.listing.hideout_token,
            })
        })
        .collect()
}

/// The price part of a quote, before source/league/URL are filled in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Summary {
    pub value: f64,
    pub unit: String,
    pub low: f64,
    pub high: f64,
    pub count: u32,
    /// The prices the summary is based on, cheapest first, in `unit`.
    pub samples: Vec<f64>,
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
        samples: values.iter().map(|v| v / scale).collect(),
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
    #[test]
    fn mods_as_objects_with_a_description_are_read() {
        let json = r#"{"result":[{"id":"a","listing":{"price":{"type":"~b/o","amount":1,"currency":"exalted"},
            "account":{"name":"x#1","online":null}},
            "item":{"ilvl":69,"icon":"https://example.invalid/i.png",
            "implicitMods":["+5 to Dexterity"],
            "explicitMods":[{"description":"+43 to [Armour|Armour]","domain":"explicit","hash":"stat.explicit.stat_1",
              "mods":[{"name":"Pliant","tier":"P4","level":16,"magnitudes":[{"min":"17","max":"46"}]}]},
              {"unknown":true}, 7],
            "fracturedMods":null,"extended":{"ev":1}}}]}"#;
        let fetch: FetchResponse = serde_json::from_str(json).unwrap();
        let item = fetch.result[0].as_ref().unwrap().item.as_ref().unwrap();
        assert_eq!(item.explicit, ["+43 to [Armour|Armour]"]);
        assert_eq!(item.implicit, ["+5 to Dexterity"]);
        assert!(item.fractured.is_empty());
        assert_eq!(item.ilvl, Some(69));
    }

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
            league: "Conquerors of Wraeclast".into(),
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
    fn listings_keep_the_api_order_and_strip_markup() {
        let l = to_listings(&fetch());
        assert_eq!(l.len(), 10);
        assert_eq!(l[0].currency, "regal");
        assert_eq!(l[0].currency_name.as_deref(), Some("Regal Orb"));
        assert!(
            l[0].mods
                .iter()
                .any(|m| m.text == "+34% to Fire Resistance")
        );
        assert!(l[0].mods.iter().any(|m| m.text == "+115 to Evasion Rating"));
        assert!(!l[0].can_whisper);
        assert_eq!(l[0].seller_status, None);
    }

    #[test]
    fn instant_buyout_listings_are_marked_without_keeping_the_token() {
        let f: FetchResponse = serde_json::from_str(
            r#"{"result":[{"id":"a","listing":{"price":{"amount":2,"currency":"divine"},"hideout_token":"secret-token"},"item":{}},{"id":"b","listing":{"price":{"amount":3,"currency":"divine"},"whisper":"@s hi","hideout_token":""},"item":{}}]}"#,
        )
        .unwrap();
        let l = to_listings(&f);
        assert!(l[0].instant_buyout);
        assert!(!l[0].can_whisper);
        assert!(!l[1].instant_buyout);
        assert!(l[1].can_whisper);
        let json = serde_json::to_string(&l).unwrap();
        assert!(!json.contains("secret-token"));
    }

    #[test]
    fn whisper_and_seller_status_come_from_the_listing() {
        let f: FetchResponse = serde_json::from_str(
            r#"{"result":[{"id":"a","listing":{"indexed":"2026-11-28T12:13:33Z","price":{"amount":2,"currency":"divine"},"whisper":"@seller Hi, I would like to buy","account":{"name":"s#1","online":{"league":"Standard","status":"afk"}}},"item":{"ilvl":80,"explicitMods":["[Life]"]}}]}"#,
        )
        .unwrap();
        let l = to_listings(&f);
        assert_eq!(l[0].seller_status, Some(SellerStatus::Afk));
        assert_eq!(
            l[0].whisper.as_deref(),
            Some("@seller Hi, I would like to buy")
        );
        assert!(l[0].can_whisper);
        assert_eq!(l[0].item_level, Some(80));
        assert_eq!(l[0].mods[0].text, "Life");
    }

    #[test]
    fn median_of_even_and_odd() {
        assert_eq!(median(&[1.0, 2.0, 3.0]), Some(2.0));
        assert_eq!(median(&[1.0, 2.0, 3.0, 5.0]), Some(2.5));
        assert_eq!(median(&[]), None);
    }
}
