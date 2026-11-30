//! Item → trade search body.
//!
//! Mod lines are matched to trade stat ids through the public `data/stats` list by their
//! `template` ("+#% to Fire Resistance"). Matching ignores case and the `+` sign before a
//! number, prefers the "(Local)" variant on weapons and armour, and falls back to the
//! opposite wording ("reduced" ↔ "increased") with the value negated. Resistances, life,
//! mana and attributes are summed into the pseudo totals the trade site computes, so an
//! implicit and an explicit of the same stat count together. Lines with no match are
//! skipped and reported.

use std::collections::HashMap;

use item_parser::{Item, ModKind, ModLine, Rarity};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::filters::{RangeFilter, StatFilter, ToggleFilter, TradeFilters, TradeRarity, valid_id};
use crate::{Error, RareOptions};

#[derive(Debug, Deserialize)]
pub(crate) struct StatsResponse {
    pub result: Vec<StatGroup>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct StatGroup {
    pub id: String,
    pub entries: Vec<StatEntry>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct StatEntry {
    pub id: String,
    pub text: String,
}

/// Stat ids by (group, normalized text). Groups: "pseudo", "explicit", "implicit", "rune",
/// "enchant"...
#[derive(Debug, Default)]
pub(crate) struct StatIndex {
    by_text: HashMap<(String, String), String>,
    /// Display text by stat id, for the labels of pseudo filters.
    text_by_id: HashMap<String, String>,
}

impl StatIndex {
    pub(crate) fn from_response(res: StatsResponse) -> Self {
        let mut by_text = HashMap::new();
        let mut text_by_id = HashMap::new();
        for group in res.result {
            // An id the edited-search validation would reject is dropped here, so the
            // default search never fails on it: lines that would match it are skipped
            // and shown to the player as "not searched".
            for entry in group.entries.into_iter().filter(|e| valid_id(&e.id)) {
                text_by_id
                    .entry(entry.id.clone())
                    .or_insert_with(|| entry.text.clone());
                // Duplicated texts exist (e.g. "# to Spirit"); the first one wins.
                by_text
                    .entry((group.id.clone(), normalize(&entry.text)))
                    .or_insert(entry.id);
            }
        }
        Self {
            by_text,
            text_by_id,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.by_text.len()
    }

    fn get(&self, group: &str, text: &str) -> Option<&str> {
        self.by_text
            .get(&(group.to_string(), text.to_string()))
            .map(String::as_str)
    }

    /// Stat id and the value to search for one line.
    fn match_line(
        &self,
        group: &str,
        line: &ModLine,
        local: bool,
    ) -> Option<(String, Option<f64>)> {
        let text = normalize(&line.template);
        let value = average(line);
        // "10% reduced X" is stored as "#% increased X" with -10, and vice versa.
        let flipped = flip_wording(&text);
        let candidates = [
            (local.then(|| format!("{text} (local)")), value),
            (Some(text.clone()), value),
            (
                local
                    .then(|| flipped.as_ref().map(|f| format!("{f} (local)")))
                    .flatten(),
                value.map(|v| -v),
            ),
            (flipped.clone(), value.map(|v| -v)),
        ];
        candidates.into_iter().find_map(|(candidate, value)| {
            let id = self.get(group, candidate.as_deref()?)?;
            Some((id.to_string(), value))
        })
    }

    /// The default search for an item, as editable filters: every matched stat enabled,
    /// searched within ±`range_pct`; item level, quality and corrupted off. Errors when
    /// the item has mods but none of them match.
    pub(crate) fn filters(&self, item: &Item, options: RareOptions) -> Result<Search, Error> {
        let category = category(item.item_class.as_deref());
        let local = category.is_some_and(|c| {
            (c.starts_with("weapon") || c.starts_with("armour")) && c != "armour.quiver"
        });

        let mut pseudo: Vec<(String, f64)> = Vec::new();
        let mut stats: Vec<Matched> = Vec::new();
        let mut skipped = Vec::new();
        let mut lines = 0;

        for m in &item.modifiers {
            let group = match m.kind {
                ModKind::Implicit => "implicit",
                ModKind::Rune => "rune",
                ModKind::Enchant => "enchant",
                ModKind::Prefix | ModKind::Suffix | ModKind::Explicit | ModKind::Unique => {
                    "explicit"
                }
            };
            for line in &m.lines {
                lines += 1;
                if group != "enchant" && self.add_pseudo(line, &mut pseudo) {
                    continue;
                }
                match self.match_line(group, line, local) {
                    Some((id, value)) => merge(&mut stats, id, &line.text, value),
                    None => skipped.push(line.text.clone()),
                }
            }
        }

        if lines > 0 && pseudo.is_empty() && stats.is_empty() {
            return Err(Error::NoMatchingMods { skipped });
        }

        let stat_filters = pseudo
            .into_iter()
            .map(|(id, v)| {
                let label = self
                    .text_by_id
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| id.clone());
                (id, label, Some(v))
            })
            .chain(
                stats
                    .into_iter()
                    .map(|m| (m.id, m.labels.join(" / "), m.value)),
            )
            .map(|(id, label, value)| {
                let (min, max) = match value {
                    Some(v) => {
                        let (min, max) = bounds(v, options.range_pct);
                        (Some(min), Some(max))
                    }
                    None => (None, None),
                };
                StatFilter {
                    id,
                    label,
                    enabled: true,
                    value,
                    min,
                    max,
                }
            })
            .collect();

        Ok(Search {
            filters: TradeFilters {
                stats: stat_filters,
                item_level: RangeFilter {
                    enabled: false,
                    min: item.item_level.map(f64::from),
                    max: None,
                },
                quality: RangeFilter {
                    enabled: false,
                    min: item.quality.map(f64::from),
                    max: None,
                },
                corrupted: ToggleFilter {
                    enabled: false,
                    value: item.corrupted,
                },
                category: category.map(str::to_string),
                rarity: if item.rarity == Rarity::Normal {
                    TradeRarity::Normal
                } else {
                    TradeRarity::Nonunique
                },
                // Without mods to search on, the base type is what sets the price. Magic
                // base lines still carry the affix names, so they can't be used as a type.
                base_type: (lines == 0 && item.rarity != Rarity::Magic)
                    .then(|| item.base_type.clone()),
            },
            skipped,
        })
    }

    /// Adds a resistance/life/mana/attribute line to the pseudo totals. `false` when the
    /// line is not one of those (or the stat list lacks the pseudo stat).
    fn add_pseudo(&self, line: &ModLine, pseudo: &mut Vec<(String, f64)>) -> bool {
        let Some(value) = average(line) else {
            return false;
        };
        let targets: &[&str] = match normalize(&line.template).as_str() {
            "#% to fire resistance" => &["#% total to fire resistance"],
            "#% to cold resistance" => &["#% total to cold resistance"],
            "#% to lightning resistance" => &["#% total to lightning resistance"],
            "#% to chaos resistance" => &["#% total to chaos resistance"],
            "#% to all elemental resistances" => &[
                "#% total to fire resistance",
                "#% total to cold resistance",
                "#% total to lightning resistance",
            ],
            "# to maximum life" => &["# total maximum life"],
            "# to maximum mana" => &["# total maximum mana"],
            "# to strength" => &["# total to strength"],
            "# to dexterity" => &["# total to dexterity"],
            "# to intelligence" => &["# total to intelligence"],
            "# to all attributes" => &[
                "# total to strength",
                "# total to dexterity",
                "# total to intelligence",
            ],
            _ => return false,
        };
        let ids: Option<Vec<&str>> = targets.iter().map(|t| self.get("pseudo", t)).collect();
        let Some(ids) = ids else {
            return false;
        };
        for id in ids {
            match pseudo.iter_mut().find(|(i, _)| i == id) {
                Some((_, total)) => *total += value,
                None => pseudo.push((id.to_string(), value)),
            }
        }
        true
    }
}

/// The default search for an item and the lines it leaves out.
#[derive(Debug)]
pub(crate) struct Search {
    pub filters: TradeFilters,
    pub skipped: Vec<String>,
}

/// A matched stat while building: the item lines behind it and their summed value.
struct Matched {
    id: String,
    labels: Vec<String>,
    value: Option<f64>,
}

/// Same stat twice (e.g. two lines of one hybrid): one filter with the summed value.
fn merge(stats: &mut Vec<Matched>, id: String, label: &str, value: Option<f64>) {
    match stats.iter_mut().find(|m| m.id == id) {
        Some(existing) => {
            existing.labels.push(label.to_string());
            existing.value = match (existing.value, value) {
                (Some(a), Some(b)) => Some(a + b),
                (a, b) => a.or(b),
            }
        }
        None => stats.push(Matched {
            id,
            labels: vec![label.to_string()],
            value,
        }),
    }
}

/// Search body for filters edited in the UI: validated first, since they come back from
/// the webview.
pub(crate) fn body(filters: &TradeFilters) -> Result<Value, Error> {
    filters.validate(|c| CATEGORIES.iter().any(|(_, cat)| *cat == c))?;
    Ok(default_body(filters))
}

/// Search body without validation, for the default search built by
/// [`StatIndex::filters`] (ids from the filtered stat list, category from
/// [`CATEGORIES`]), so the hotkey check never fails on the edit rules. Enabled stats with
/// the bounds that are set, item level and quality as type filters and corrupted as a misc
/// filter when enabled.
pub(crate) fn default_body(filters: &TradeFilters) -> Value {
    let stats: Vec<Value> = filters
        .stats
        .iter()
        .filter(|s| s.enabled)
        .map(|s| match bounds_json(s.min, s.max) {
            Some(value) => json!({ "id": s.id, "value": value }),
            None => json!({ "id": s.id }),
        })
        .collect();

    let mut type_filters = Map::new();
    if let Some(c) = &filters.category {
        type_filters.insert("category".into(), json!({ "option": c }));
    }
    type_filters.insert(
        "rarity".into(),
        json!({ "option": filters.rarity.option() }),
    );
    for (key, range) in [("ilvl", filters.item_level), ("quality", filters.quality)] {
        if range.enabled
            && let Some(value) = bounds_json(range.min, range.max)
        {
            type_filters.insert(key.into(), value);
        }
    }

    let mut search_filters = Map::new();
    search_filters.insert(
        "type_filters".into(),
        json!({ "filters": Value::Object(type_filters) }),
    );
    if filters.corrupted.enabled {
        let option = if filters.corrupted.value {
            "true"
        } else {
            "false"
        };
        search_filters.insert(
            "misc_filters".into(),
            json!({ "filters": { "corrupted": { "option": option } } }),
        );
    }

    let mut query = json!({
        "status": { "option": "available" },
        "stats": [{ "type": "and", "filters": stats }],
        "filters": Value::Object(search_filters),
    });
    if let Some(base) = &filters.base_type {
        query["type"] = json!(base);
    }
    json!({ "query": query, "sort": { "price": "asc" } })
}

/// `{ "min": .., "max": .. }` with only the bounds that are set; `None` when neither is.
fn bounds_json(min: Option<f64>, max: Option<f64>) -> Option<Value> {
    let mut value = Map::new();
    if let Some(min) = min {
        value.insert("min".into(), json!(min));
    }
    if let Some(max) = max {
        value.insert("max".into(), json!(max));
    }
    (!value.is_empty()).then_some(Value::Object(value))
}

/// Lowercase, `+#` → `#`, single spaces.
pub(crate) fn normalize(text: &str) -> String {
    text.replace("+#", "#")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn flip_wording(text: &str) -> Option<String> {
    if text.contains(" reduced ") {
        Some(text.replacen(" reduced ", " increased ", 1))
    } else if text.contains(" increased ") {
        Some(text.replacen(" increased ", " reduced ", 1))
    } else {
        None
    }
}

/// Value searched for a line: the average for "Adds # to #", as the trade site does.
fn average(line: &ModLine) -> Option<f64> {
    if line.values.is_empty() {
        return None;
    }
    let sum: f64 = line.values.iter().map(|r| r.value).sum();
    Some(sum / line.values.len() as f64)
}

/// `value` ± `pct`%, widened outwards: whole numbers for whole values, else two decimals.
pub(crate) fn bounds(value: f64, pct: u8) -> (f64, f64) {
    let delta = value.abs() * f64::from(pct) / 100.0;
    let (lo, hi) = (value - delta, value + delta);
    if value.fract() == 0.0 {
        (lo.floor(), hi.ceil())
    } else {
        ((lo * 100.0).floor() / 100.0, (hi * 100.0).ceil() / 100.0)
    }
}

/// `Item Class:` header → trade category.
const CATEGORIES: &[(&str, &str)] = &[
    ("Claws", "weapon.claw"),
    ("Daggers", "weapon.dagger"),
    ("One Hand Swords", "weapon.onesword"),
    ("One Hand Axes", "weapon.oneaxe"),
    ("One Hand Maces", "weapon.onemace"),
    ("Spears", "weapon.spear"),
    ("Flails", "weapon.flail"),
    ("Two Hand Swords", "weapon.twosword"),
    ("Two Hand Axes", "weapon.twoaxe"),
    ("Two Hand Maces", "weapon.twomace"),
    ("Quarterstaves", "weapon.warstaff"),
    ("Talismans", "weapon.talisman"),
    ("Bows", "weapon.bow"),
    ("Crossbows", "weapon.crossbow"),
    ("Wands", "weapon.wand"),
    ("Sceptres", "weapon.sceptre"),
    ("Staves", "weapon.staff"),
    ("Helmets", "armour.helmet"),
    ("Body Armours", "armour.chest"),
    ("Gloves", "armour.gloves"),
    ("Boots", "armour.boots"),
    ("Quivers", "armour.quiver"),
    ("Shields", "armour.shield"),
    ("Foci", "armour.focus"),
    ("Bucklers", "armour.buckler"),
    ("Amulets", "accessory.amulet"),
    ("Belts", "accessory.belt"),
    ("Rings", "accessory.ring"),
    ("Jewels", "jewel"),
    ("Life Flasks", "flask.life"),
    ("Mana Flasks", "flask.mana"),
    ("Charms", "flask.charm"),
    ("Waystones", "map.waystone"),
    ("Tablet", "map.tablet"),
    ("Precursor Tablets", "map.tablet"),
    ("Relics", "sanctum.relic"),
];

/// Trade category for an `Item Class:` header. `None` searches every category.
pub(crate) fn category(item_class: Option<&str>) -> Option<&'static str> {
    let class = item_class?;
    CATEGORIES
        .iter()
        .find(|(c, _)| *c == class)
        .map(|(_, cat)| *cat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> StatIndex {
        let text = include_str!("../../tests/fixtures/trade_stats.json");
        StatIndex::from_response(serde_json::from_str(text).unwrap())
    }

    fn item(text: &str) -> Item {
        item_parser::parse(text).unwrap()
    }

    /// An identified item of `class`/`rarity` with the given explicit (or annotated) lines.
    fn with_mods(class: &str, rarity: &str, lines: &str) -> Item {
        let header = if rarity == "Magic" {
            format!("Item Class: {class}\nRarity: Magic\nMagic Thing of Stuff")
        } else {
            format!("Item Class: {class}\nRarity: {rarity}\nSome Name\nSome Base")
        };
        let it = item(&format!(
            "{header}\n--------\nItem Level: 80\n--------\n{lines}"
        ));
        assert!(!it.modifiers.is_empty(), "test item has no mods");
        it
    }

    fn fixture_item(name: &str) -> Item {
        let path = format!(
            "{}/../item_parser/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        item(&std::fs::read_to_string(path).unwrap())
    }

    /// Search body and skipped lines for the default search of an item.
    #[derive(Debug)]
    struct Built {
        body: Value,
        skipped: Vec<String>,
    }

    impl StatIndex {
        fn build(&self, item: &Item, options: RareOptions) -> Result<Built, Error> {
            let search = self.filters(item, options)?;
            Ok(Built {
                body: default_body(&search.filters),
                skipped: search.skipped,
            })
        }
    }

    fn filters(built: &Built) -> &Vec<Value> {
        built.body["query"]["stats"][0]["filters"]
            .as_array()
            .unwrap()
    }

    fn filter<'a>(built: &'a Built, id: &str) -> &'a Value {
        filters(built)
            .iter()
            .find(|f| f["id"] == id)
            .unwrap_or_else(|| panic!("no filter {id} in {:#}", built.body))
    }

    #[test]
    fn rare_ring_uses_pseudo_totals() {
        let built = index()
            .build(
                &fixture_item("rare_ring_simple.txt"),
                RareOptions::default(),
            )
            .unwrap();
        assert!(built.skipped.is_empty(), "{:?}", built.skipped);
        let q = &built.body["query"];
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["category"]["option"],
            "accessory.ring"
        );
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "nonunique"
        );
        assert_eq!(q["status"]["option"], "available");
        assert!(q.get("type").is_none());
        assert_eq!(built.body["sort"]["price"], "asc");

        // +68 life → 61..75 (±10%, widened to whole numbers).
        let life = filter(&built, "pseudo.pseudo_total_life");
        assert_eq!(life["value"]["min"], 61.0);
        assert_eq!(life["value"]["max"], 75.0);
        // Cold comes from the implicit.
        let cold = filter(&built, "pseudo.pseudo_total_cold_resistance");
        assert_eq!(cold["value"]["min"], 21.0);
        filter(&built, "pseudo.pseudo_total_fire_resistance");
        filter(&built, "pseudo.pseudo_total_lightning_resistance");
        filter(&built, "pseudo.pseudo_total_dexterity");
        assert_eq!(filters(&built).len(), 5);
    }

    #[test]
    fn all_elemental_resistances_add_to_each_element() {
        let built = index()
            .build(
                &with_mods(
                    "Amulets",
                    "Rare",
                    "+10% to Fire Resistance\n+8% to all Elemental Resistances",
                ),
                RareOptions {
                    range_pct: 0,
                    listings: 10,
                },
            )
            .unwrap();
        assert_eq!(
            filter(&built, "pseudo.pseudo_total_fire_resistance")["value"]["min"],
            18.0
        );
        assert_eq!(
            filter(&built, "pseudo.pseudo_total_cold_resistance")["value"]["min"],
            8.0
        );
        assert_eq!(
            filter(&built, "pseudo.pseudo_total_lightning_resistance")["value"]["max"],
            8.0
        );
    }

    #[test]
    fn weapon_prefers_local_stats_and_averages_ranges() {
        let built = index()
            .build(
                &fixture_item("rare_bow_advanced.txt"),
                RareOptions::default(),
            )
            .unwrap();
        // Local variants on a weapon.
        filter(&built, "explicit.stat_210067635"); // #% increased Attack Speed (Local)
        filter(&built, "explicit.stat_691932474"); // # to Accuracy Rating (Local)
        // Adds 18 to 31 Fire Damage → average 24.5 ± 10%.
        let fire = filters(&built)
            .iter()
            .find(|f| f["value"]["min"] == 22.05)
            .expect("averaged fire damage filter");
        assert_eq!(fire["value"]["max"], 26.95);
        assert_eq!(built.skipped, Vec::<String>::new());
    }

    #[test]
    fn non_weapon_uses_global_stat() {
        let built = index()
            .build(
                &with_mods("Gloves", "Rare", "10% increased Attack Speed (rune)"),
                RareOptions::default(),
            )
            .unwrap();
        // Gloves are armour, but the rune group has no local variant: the plain one is used.
        filter(&built, "rune.stat_681332047");
        let built = index()
            .build(
                &with_mods("Rings", "Rare", "7% increased Attack Speed"),
                RareOptions::default(),
            )
            .unwrap();
        filter(&built, "explicit.stat_681332047");
    }

    #[test]
    fn flips_increased_and_reduced_with_negated_value() {
        let built = index()
            .build(
                &with_mods("Belts", "Magic", "20% increased Flask Charges used"),
                RareOptions::default(),
            )
            .unwrap();
        let f = filter(&built, "explicit.stat_644456512");
        assert_eq!(f["value"]["min"], -22.0);
        assert_eq!(f["value"]["max"], -18.0);
        assert!(
            built.body["query"].get("type").is_none(),
            "magic base names are not types"
        );
    }

    #[test]
    fn skips_unknown_lines_and_reports_them() {
        let built = index()
            .build(
                &with_mods(
                    "Rings",
                    "Rare",
                    "+30 to maximum Life\nGrants a made up bonus of 3",
                ),
                RareOptions::default(),
            )
            .unwrap();
        assert_eq!(
            built.skipped,
            vec!["Grants a made up bonus of 3".to_string()]
        );
        assert_eq!(filters(&built).len(), 1);
    }

    #[test]
    fn all_lines_unknown_is_an_error() {
        let err = index()
            .build(
                &with_mods("Rings", "Rare", "Grants a made up bonus of 3"),
                RareOptions::default(),
            )
            .unwrap_err();
        match err {
            Error::NoMatchingMods { skipped } => assert_eq!(skipped.len(), 1),
            e => panic!("unexpected {e}"),
        }
    }

    #[test]
    fn normal_item_searches_by_base_type() {
        let built = index()
            .build(&fixture_item("normal_helmet.txt"), RareOptions::default())
            .unwrap();
        let q = &built.body["query"];
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "normal"
        );
        assert!(q["type"].is_string());
    }

    fn ring() -> Item {
        fixture_item("rare_ring_simple.txt")
    }

    fn default_filters(item: &Item) -> TradeFilters {
        index()
            .filters(item, RareOptions::default())
            .unwrap()
            .filters
    }

    fn stat_mut<'a>(f: &'a mut TradeFilters, id: &str) -> &'a mut StatFilter {
        f.stats.iter_mut().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn default_filters_are_editable_and_prefilled() {
        let f = default_filters(&ring());
        assert!(f.stats.iter().all(|s| s.enabled));
        let life = f
            .stats
            .iter()
            .find(|s| s.id == "pseudo.pseudo_total_life")
            .unwrap();
        assert_eq!(life.label, "+# total maximum Life");
        assert_eq!(
            (life.value, life.min, life.max),
            (Some(68.0), Some(61.0), Some(75.0))
        );
        // Item level, quality and corrupted are prefilled but off: the default search
        // does not use them.
        assert_eq!(
            f.item_level,
            RangeFilter {
                enabled: false,
                min: Some(81.0),
                max: None
            }
        );
        assert!(!f.quality.enabled);
        assert_eq!(
            f.corrupted,
            ToggleFilter {
                enabled: false,
                value: false
            }
        );
        assert_eq!(f.category.as_deref(), Some("accessory.ring"));
        assert_eq!(f.rarity, TradeRarity::Nonunique);
        assert_eq!(f.base_type, None);

        let body = body(&f).unwrap();
        let type_filters = &body["query"]["filters"]["type_filters"]["filters"];
        assert!(type_filters.get("ilvl").is_none());
        assert!(type_filters.get("quality").is_none());
        assert!(body["query"]["filters"].get("misc_filters").is_none());
    }

    #[test]
    fn explicit_labels_are_the_item_lines() {
        let f = default_filters(&with_mods(
            "Rings",
            "Rare",
            "7% increased Attack Speed\n+30 to maximum Life",
        ));
        let speed = f
            .stats
            .iter()
            .find(|s| s.id == "explicit.stat_681332047")
            .unwrap();
        assert_eq!(speed.label, "7% increased Attack Speed");
        assert_eq!(speed.value, Some(7.0));
    }

    #[test]
    fn same_stat_twice_joins_labels_and_sums() {
        let mut stats = Vec::new();
        merge(&mut stats, "explicit.a".into(), "+5 to X", Some(5.0));
        merge(&mut stats, "explicit.a".into(), "+3 to X", Some(3.0));
        merge(&mut stats, "explicit.b".into(), "Y", None);
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].labels.join(" / "), "+5 to X / +3 to X");
        assert_eq!(stats[0].value, Some(8.0));
        assert_eq!(stats[1].value, None);
    }

    #[test]
    fn edited_filters_change_the_body() {
        let mut f = default_filters(&ring());
        stat_mut(&mut f, "pseudo.pseudo_total_dexterity").enabled = false;
        let life = stat_mut(&mut f, "pseudo.pseudo_total_life");
        life.min = Some(80.0);
        life.max = None;
        let fire = stat_mut(&mut f, "pseudo.pseudo_total_fire_resistance");
        fire.min = None;
        fire.max = Some(40.0);
        let cold = stat_mut(&mut f, "pseudo.pseudo_total_cold_resistance");
        cold.min = None;
        cold.max = None;
        f.item_level = RangeFilter {
            enabled: true,
            min: Some(75.0),
            max: None,
        };
        f.quality = RangeFilter {
            enabled: true,
            min: Some(10.0),
            max: Some(20.0),
        };
        f.corrupted = ToggleFilter {
            enabled: true,
            value: false,
        };

        let built = Built {
            body: body(&f).unwrap(),
            skipped: Vec::new(),
        };
        assert_eq!(filters(&built).len(), 4, "dexterity was excluded");
        assert!(
            filters(&built)
                .iter()
                .all(|s| s["id"] != "pseudo.pseudo_total_dexterity")
        );
        assert_eq!(
            filter(&built, "pseudo.pseudo_total_life")["value"],
            json!({ "min": 80.0 })
        );
        assert_eq!(
            filter(&built, "pseudo.pseudo_total_fire_resistance")["value"],
            json!({ "max": 40.0 })
        );
        // No bounds left: the stat is required, at any value.
        assert_eq!(
            filter(&built, "pseudo.pseudo_total_cold_resistance"),
            &json!({ "id": "pseudo.pseudo_total_cold_resistance" })
        );
        let q = &built.body["query"];
        let type_filters = &q["filters"]["type_filters"]["filters"];
        assert_eq!(type_filters["ilvl"], json!({ "min": 75.0 }));
        assert_eq!(type_filters["quality"], json!({ "min": 10.0, "max": 20.0 }));
        assert_eq!(type_filters["category"]["option"], "accessory.ring");
        assert_eq!(
            q["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
    }

    #[test]
    fn enabled_item_filter_without_bounds_is_left_out() {
        let mut f = default_filters(&ring());
        f.quality = RangeFilter {
            enabled: true,
            min: None,
            max: None,
        };
        let body = body(&f).unwrap();
        assert!(
            body["query"]["filters"]["type_filters"]["filters"]
                .get("quality")
                .is_none()
        );
    }

    #[test]
    fn unchanged_filters_give_the_same_body_and_cache_key() {
        let f = default_filters(&ring());
        let again = f.clone();
        assert_eq!(
            body(&f).unwrap().to_string(),
            body(&again).unwrap().to_string()
        );
        // Labels and item values are not part of the search.
        let mut relabelled = f.clone();
        relabelled.stats[0].label = "something else".into();
        relabelled.stats[0].value = None;
        assert_eq!(
            body(&f).unwrap().to_string(),
            body(&relabelled).unwrap().to_string()
        );
    }

    #[test]
    fn invalid_edited_filters_are_rejected() {
        let mut f = default_filters(&ring());
        let life = stat_mut(&mut f, "pseudo.pseudo_total_life");
        life.min = Some(90.0);
        life.max = Some(10.0);
        assert!(matches!(body(&f), Err(Error::InvalidFilters(_))));

        let mut f = default_filters(&ring());
        f.stats.iter_mut().for_each(|s| s.enabled = false);
        assert!(matches!(body(&f), Err(Error::InvalidFilters(_))));

        let mut f = default_filters(&ring());
        f.category = Some("accessory.made_up".into());
        assert!(matches!(body(&f), Err(Error::InvalidFilters(_))));
    }

    #[test]
    fn corrupted_only_filter() {
        let mut f = default_filters(&fixture_item("normal_helmet.txt"));
        assert!(f.stats.is_empty());
        assert!(f.base_type.is_some());
        f.corrupted = ToggleFilter {
            enabled: true,
            value: true,
        };
        let body = body(&f).unwrap();
        assert_eq!(
            body["query"]["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "true"
        );
        assert!(body["query"]["type"].is_string());
    }

    #[test]
    fn stat_ids_the_edit_rules_reject_are_skipped_not_fatal() {
        let res: StatsResponse = serde_json::from_value(json!({ "result": [
            { "id": "explicit", "entries": [
                { "id": "explicit.Stat 1", "text": "#% increased Attack Speed" },
                { "id": "explicit.stat_3299347043", "text": "# to Maximum Energy Shield" },
            ] },
        ] }))
        .unwrap();
        let index = StatIndex::from_response(res);
        assert_eq!(index.len(), 1);
        let item = with_mods(
            "Rings",
            "Rare",
            "7% increased Attack Speed\n+30 to maximum Energy Shield",
        );
        let search = index.filters(&item, RareOptions::default()).unwrap();
        assert_eq!(
            search.skipped,
            vec!["7% increased Attack Speed".to_string()]
        );
        assert_eq!(search.filters.stats.len(), 1);
        // The default search passes the edit rules too.
        body(&search.filters).unwrap();
    }

    #[test]
    fn bounds_widen_outwards() {
        assert_eq!(bounds(68.0, 10), (61.0, 75.0));
        assert_eq!(bounds(-10.0, 10), (-11.0, -9.0));
        assert_eq!(bounds(1.5, 10), (1.35, 1.65));
        assert_eq!(bounds(40.0, 0), (40.0, 40.0));
    }

    #[test]
    fn normalizes_templates() {
        assert_eq!(normalize("+#% to Fire Resistance"), "#% to fire resistance");
        assert_eq!(
            normalize("Adds # to #  Lightning damage"),
            "adds # to # lightning damage"
        );
    }

    #[test]
    fn unknown_class_has_no_category() {
        assert_eq!(category(Some("Rings")), Some("accessory.ring"));
        assert_eq!(category(Some("Tablet")), Some("map.tablet"));
        assert_eq!(category(Some("Precursor Tablets")), Some("map.tablet"));
        assert_eq!(category(Some("Made Up")), None);
        assert_eq!(category(None), None);
    }
}
