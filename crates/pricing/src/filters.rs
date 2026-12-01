//! Editable trade search filters.
//!
//! A rare price check returns the filters its search used ([`crate::Quote::filters`]); the
//! player can include or exclude each one, change its bounds and the rarity, add item
//! level, quality and corrupted, and search again with [`crate::Pricer::search_rare`]. The filters carry the
//! fixed part of the search (category, base type) too, so searching again needs no
//! copy of the item. Everything that comes back from the UI is validated before it becomes
//! a request body.

use serde::{Deserialize, Serialize};

use crate::Error;

/// At most this many stat filters in one search (items have far fewer mods).
const MAX_STATS: usize = 64;
/// At most this many `count` groups in one search.
const MAX_GROUPS: usize = 8;
const MAX_ID_LEN: usize = 64;
const MAX_BASE_TYPE_LEN: usize = 128;
/// Bounds beyond this are typos, not searches.
const MAX_ABS_VALUE: f64 = 1e9;

/// The editable trade search for one item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TradeFilters {
    /// Pseudo totals and matched stats, in search order.
    pub stats: Vec<StatFilter>,
    /// Off by default: the default search does not filter on item level.
    pub item_level: RangeFilter,
    /// Off by default.
    pub quality: RangeFilter,
    /// Character level requirement (the trade site's "Level" requirement filter). Off by
    /// default; the guide's gear progression searches with a maximum (items the character
    /// can wear now). Missing in filters from older UIs = off.
    #[serde(default)]
    pub required_level: RangeFilter,
    /// Off by default.
    pub corrupted: ToggleFilter,
    /// Trade category (e.g. "accessory.ring"), from the item class. Not editable.
    pub category: Option<String>,
    /// The player can change it in the editor (normal, magic, any non-unique); a unique
    /// stays a unique.
    pub rarity: TradeRarity,
    /// Searched base type: for items without mods, uniques (name and base), and normal or
    /// magic jewels, flasks, charms and waystones. Not editable.
    pub base_type: Option<String>,
    /// Searched unique name (uniques only). Not editable. Missing in filters from older UIs
    /// = none.
    #[serde(default)]
    pub name: Option<String>,
    /// "At least N of these stats" (the trade API's `count` stat group): a broadened craft
    /// target. Missing in filters from older UIs = none.
    #[serde(default)]
    pub groups: Vec<GroupFilter>,
}

/// A trade `count` group: the listing needs at least `min_count` of the `stats`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupFilter {
    /// What the player sees ("2 of any elemental resistance").
    pub label: String,
    pub enabled: bool,
    /// At least this many of the enabled stats.
    pub min_count: u32,
    pub stats: Vec<StatFilter>,
}

/// One trade stat filter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatFilter {
    /// Trade stat id (e.g. "pseudo.pseudo_total_life").
    pub id: String,
    /// What the player sees: the item's line(s), or the pseudo stat text.
    pub label: String,
    pub enabled: bool,
    /// The item's value for this stat (summed for pseudo totals), when it has one.
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// An optional min/max filter (item level, quality, required level).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RangeFilter {
    pub enabled: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// An optional yes/no filter (corrupted).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleFilter {
    pub enabled: bool,
    pub value: bool,
}

/// The trade site's rarity option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeRarity {
    Normal,
    /// A magic item with its own few mods: rares with the same mods (and more) cost more.
    Magic,
    Nonunique,
    /// A unique, searched by name and base.
    Unique,
}

impl TradeRarity {
    pub(crate) fn option(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Magic => "magic",
            Self::Nonunique => "nonunique",
            Self::Unique => "unique",
        }
    }
}

impl TradeFilters {
    /// Checks what came back from the UI (edited filters only; the default search from
    /// the hotkey is built from the stat list and never fails here). `known_category`
    /// tells whether a category is one the app itself would search. Bounds of excluded
    /// stats are ignored: they are not sent.
    pub(crate) fn validate(&self, known_category: impl Fn(&str) -> bool) -> Result<(), Error> {
        let invalid = |msg: String| Err(Error::InvalidFilters(msg));
        if self.stats.len() > MAX_STATS {
            return invalid(format!("more than {MAX_STATS} stat filters"));
        }
        for stat in &self.stats {
            if !valid_id(&stat.id) {
                return invalid("unknown stat id".into());
            }
            if stat.enabled {
                check_bounds(stat.min, stat.max)?;
            }
        }
        if self.groups.len() > MAX_GROUPS {
            return invalid(format!("more than {MAX_GROUPS} stat groups"));
        }
        for group in &self.groups {
            if group.stats.len() > MAX_STATS {
                return invalid(format!("more than {MAX_STATS} stats in a group"));
            }
            for stat in &group.stats {
                if !valid_id(&stat.id) {
                    return invalid("unknown stat id".into());
                }
                if stat.enabled {
                    check_bounds(stat.min, stat.max)?;
                }
            }
            let enabled = group.stats.iter().filter(|s| s.enabled).count();
            if group.enabled && (group.min_count == 0 || group.min_count as usize > enabled) {
                return invalid(
                    "a group needs at least one and at most as many as its stats".into(),
                );
            }
        }
        if self.item_level.enabled {
            check_bounds(self.item_level.min, self.item_level.max)?;
        }
        if self.quality.enabled {
            check_bounds(self.quality.min, self.quality.max)?;
        }
        if self.required_level.enabled {
            check_bounds(self.required_level.min, self.required_level.max)?;
        }
        if let Some(c) = &self.category
            && !known_category(c)
        {
            return invalid("unknown item category".into());
        }
        if let Some(base) = &self.base_type
            && (base.is_empty()
                || base.len() > MAX_BASE_TYPE_LEN
                || base.chars().any(char::is_control))
        {
            return invalid("invalid base type".into());
        }
        let any_stat =
            self.stats.iter().any(|s| s.enabled) || self.groups.iter().any(|g| g.enabled);
        if !self.stats.is_empty() && self.base_type.is_none() && !any_stat {
            return invalid("select at least one mod".into());
        }
        if !any_stat && self.category.is_none() && self.base_type.is_none() {
            return invalid("nothing to search on".into());
        }
        Ok(())
    }
}

/// "group.name" with lowercase ASCII letters, digits, `_`, and `|` for the option
/// variants of a stat (e.g. "explicit.stat_3642528642|7", seen in the live stat list).
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.contains('.')
        && id.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'|')
        })
}

fn check_bounds(min: Option<f64>, max: Option<f64>) -> Result<(), Error> {
    for v in [min, max].into_iter().flatten() {
        if !v.is_finite() || v.abs() > MAX_ABS_VALUE {
            return Err(Error::InvalidFilters("bound out of range".into()));
        }
    }
    if let (Some(lo), Some(hi)) = (min, max)
        && lo > hi
    {
        return Err(Error::InvalidFilters("min is above max".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(id: &str, enabled: bool, min: Option<f64>, max: Option<f64>) -> StatFilter {
        StatFilter {
            id: id.into(),
            label: "label".into(),
            enabled,
            value: min,
            min,
            max,
        }
    }

    fn filters(stats: Vec<StatFilter>) -> TradeFilters {
        TradeFilters {
            stats,
            item_level: RangeFilter {
                enabled: false,
                min: Some(81.0),
                max: None,
            },
            quality: RangeFilter {
                enabled: false,
                min: None,
                max: None,
            },
            required_level: crate::filters::RangeFilter::default(),
            corrupted: ToggleFilter {
                enabled: false,
                value: false,
            },
            category: Some("accessory.ring".into()),
            rarity: TradeRarity::Nonunique,
            base_type: None,
            name: None,
            groups: Vec::new(),
        }
    }

    fn known(c: &str) -> bool {
        c == "accessory.ring"
    }

    fn err(f: &TradeFilters) -> String {
        match f.validate(known) {
            Err(Error::InvalidFilters(msg)) => msg,
            other => panic!("expected InvalidFilters, got {other:?}"),
        }
    }

    #[test]
    fn accepts_valid_filters() {
        let f = filters(vec![
            stat("pseudo.pseudo_total_life", true, Some(61.0), Some(75.0)),
            stat("explicit.stat_123", false, Some(1.0), None),
            stat("explicit.stat_456", true, None, None),
        ]);
        f.validate(known).unwrap();
    }

    #[test]
    fn accepts_option_variant_ids() {
        let f = filters(vec![stat("explicit.stat_3642528642|7", true, None, None)]);
        f.validate(known).unwrap();
    }

    #[test]
    fn rejects_bad_ids() {
        for id in ["", "nodot", "Pseudo.Life", "explicit.stat 1", "a.\"b\""] {
            let f = filters(vec![stat(id, true, None, None)]);
            assert_eq!(err(&f), "unknown stat id", "{id:?}");
        }
        let long = format!("explicit.{}", "a".repeat(MAX_ID_LEN));
        assert_eq!(
            err(&filters(vec![stat(&long, true, None, None)])),
            "unknown stat id"
        );
    }

    #[test]
    fn rejects_bad_bounds() {
        let f = filters(vec![stat("explicit.stat_1", true, Some(10.0), Some(5.0))]);
        assert_eq!(err(&f), "min is above max");
        let f = filters(vec![stat("explicit.stat_1", true, Some(f64::NAN), None)]);
        assert_eq!(err(&f), "bound out of range");
        let f = filters(vec![stat(
            "explicit.stat_1",
            true,
            None,
            Some(f64::INFINITY),
        )]);
        assert_eq!(err(&f), "bound out of range");
        let f = filters(vec![stat("explicit.stat_1", true, Some(-2e9), None)]);
        assert_eq!(err(&f), "bound out of range");
    }

    #[test]
    fn ignores_bounds_of_excluded_stats() {
        // Excluded stats are not sent, so leftover bounds must not block the search.
        let f = filters(vec![
            stat("explicit.stat_1", true, None, None),
            stat("explicit.stat_2", false, Some(3.0), Some(1.0)),
        ]);
        f.validate(known).unwrap();
        let mut f = filters(vec![stat("explicit.stat_1", true, Some(3.0), Some(1.0))]);
        assert_eq!(err(&f), "min is above max");
        f.stats[0].enabled = false;
        f.stats
            .push(stat("explicit.stat_2", true, Some(1.0), Some(3.0)));
        f.validate(known).unwrap();
    }

    #[test]
    fn checks_item_filters_only_when_enabled() {
        let mut f = filters(vec![stat("explicit.stat_1", true, None, None)]);
        f.item_level.min = Some(90.0);
        f.item_level.max = Some(80.0);
        f.validate(known).unwrap();
        f.item_level.enabled = true;
        assert_eq!(err(&f), "min is above max");
        f.item_level.enabled = false;
        f.quality = RangeFilter {
            enabled: true,
            min: Some(f64::NAN),
            max: None,
        };
        assert_eq!(err(&f), "bound out of range");
    }

    #[test]
    fn rejects_unknown_category_and_bad_base_type() {
        let mut f = filters(vec![stat("explicit.stat_1", true, None, None)]);
        f.category = Some("weapon.made_up".into());
        assert_eq!(err(&f), "unknown item category");
        f.category = None;
        f.validate(known).unwrap();
        f.base_type = Some("Iron\nHelmet".into());
        assert_eq!(err(&f), "invalid base type");
        f.base_type = Some(String::new());
        assert_eq!(err(&f), "invalid base type");
        f.base_type = Some("x".repeat(MAX_BASE_TYPE_LEN + 1));
        assert_eq!(err(&f), "invalid base type");
    }

    #[test]
    fn needs_one_enabled_mod_when_the_item_has_mods() {
        let f = filters(vec![stat("explicit.stat_1", false, None, None)]);
        assert_eq!(err(&f), "select at least one mod");
        // Items without mods (category or base type only) stay searchable.
        filters(Vec::new()).validate(known).unwrap();
        let mut f = filters(Vec::new());
        f.category = None;
        f.base_type = Some("Iron Hat".into());
        f.validate(known).unwrap();
    }

    #[test]
    fn rejects_a_search_with_nothing_to_search_on() {
        let mut f = filters(Vec::new());
        f.category = None;
        assert_eq!(err(&f), "nothing to search on");
        // Item level, quality or corrupted alone would list every item on trade.
        f.item_level.enabled = true;
        f.corrupted.enabled = true;
        assert_eq!(err(&f), "nothing to search on");
    }

    #[test]
    fn rejects_too_many_stats() {
        let stats = (0..=MAX_STATS)
            .map(|i| stat(&format!("explicit.stat_{i}"), true, None, None))
            .collect();
        assert_eq!(err(&filters(stats)), "more than 64 stat filters");
    }

    #[test]
    fn json_shape_round_trips() {
        let f = filters(vec![stat(
            "pseudo.pseudo_total_life",
            true,
            Some(61.0),
            None,
        )]);
        let json = serde_json::to_value(&f).unwrap();
        assert_eq!(json["rarity"], "nonunique");
        assert_eq!(json["stats"][0]["max"], serde_json::Value::Null);
        assert_eq!(json["corrupted"]["enabled"], false);
        let back: TradeFilters = serde_json::from_value(json).unwrap();
        assert_eq!(back, f);
    }

    #[test]
    fn rejects_malformed_json() {
        let bad = serde_json::json!({ "stats": [], "rarity": "unique" });
        assert!(serde_json::from_value::<TradeFilters>(bad).is_err());
    }
}
