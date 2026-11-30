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
use serde_json::{Value, json};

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
}

impl StatIndex {
    pub(crate) fn from_response(res: StatsResponse) -> Self {
        let mut by_text = HashMap::new();
        for group in res.result {
            for entry in group.entries {
                // Duplicated texts exist (e.g. "# to Spirit"); the first one wins.
                by_text
                    .entry((group.id.clone(), normalize(&entry.text)))
                    .or_insert(entry.id);
            }
        }
        Self { by_text }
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

    /// Builds the search body. Errors when the item has mods but none of them match.
    pub(crate) fn build(&self, item: &Item, options: RareOptions) -> Result<Built, Error> {
        let category = category(item.item_class.as_deref());
        let local = category.is_some_and(|c| {
            (c.starts_with("weapon") || c.starts_with("armour")) && c != "armour.quiver"
        });

        let mut pseudo: Vec<(String, f64)> = Vec::new();
        let mut stats: Vec<(String, Option<f64>)> = Vec::new();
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
                    Some((id, value)) => merge(&mut stats, id, value),
                    None => skipped.push(line.text.clone()),
                }
            }
        }

        if lines > 0 && pseudo.is_empty() && stats.is_empty() {
            return Err(Error::NoMatchingMods { skipped });
        }

        let filters: Vec<Value> = pseudo
            .into_iter()
            .map(|(id, v)| (id, Some(v)))
            .chain(stats)
            .map(|(id, value)| match value {
                Some(v) => {
                    let (min, max) = bounds(v, options.range_pct);
                    json!({ "id": id, "value": { "min": min, "max": max } })
                }
                None => json!({ "id": id }),
            })
            .collect();

        let mut type_filters = serde_json::Map::new();
        if let Some(c) = category {
            type_filters.insert("category".into(), json!({ "option": c }));
        }
        let rarity = if item.rarity == Rarity::Normal {
            "normal"
        } else {
            "nonunique"
        };
        type_filters.insert("rarity".into(), json!({ "option": rarity }));

        let mut query = json!({
            "status": { "option": "available" },
            "stats": [{ "type": "and", "filters": filters }],
            "filters": { "type_filters": { "filters": type_filters } },
        });
        // Without mods to search on, the base type is what sets the price. Magic base
        // lines still carry the affix names, so they can't be used as a type.
        if lines == 0 && item.rarity != Rarity::Magic {
            query["type"] = json!(item.base_type);
        }

        Ok(Built {
            body: json!({ "query": query, "sort": { "price": "asc" } }),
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

#[derive(Debug)]
pub(crate) struct Built {
    pub body: Value,
    pub skipped: Vec<String>,
}

/// Same stat twice (e.g. two lines of one hybrid): one filter with the summed value.
fn merge(stats: &mut Vec<(String, Option<f64>)>, id: String, value: Option<f64>) {
    match stats.iter_mut().find(|(i, _)| *i == id) {
        Some((_, existing)) => {
            *existing = match (*existing, value) {
                (Some(a), Some(b)) => Some(a + b),
                (a, b) => a.or(b),
            }
        }
        None => stats.push((id, value)),
    }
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

/// Trade category for an `Item Class:` header. `None` searches every category.
pub(crate) fn category(item_class: Option<&str>) -> Option<&'static str> {
    Some(match item_class? {
        "Claws" => "weapon.claw",
        "Daggers" => "weapon.dagger",
        "One Hand Swords" => "weapon.onesword",
        "One Hand Axes" => "weapon.oneaxe",
        "One Hand Maces" => "weapon.onemace",
        "Spears" => "weapon.spear",
        "Flails" => "weapon.flail",
        "Two Hand Swords" => "weapon.twosword",
        "Two Hand Axes" => "weapon.twoaxe",
        "Two Hand Maces" => "weapon.twomace",
        "Quarterstaves" => "weapon.warstaff",
        "Talismans" => "weapon.talisman",
        "Bows" => "weapon.bow",
        "Crossbows" => "weapon.crossbow",
        "Wands" => "weapon.wand",
        "Sceptres" => "weapon.sceptre",
        "Staves" => "weapon.staff",
        "Helmets" => "armour.helmet",
        "Body Armours" => "armour.chest",
        "Gloves" => "armour.gloves",
        "Boots" => "armour.boots",
        "Quivers" => "armour.quiver",
        "Shields" => "armour.shield",
        "Foci" => "armour.focus",
        "Bucklers" => "armour.buckler",
        "Amulets" => "accessory.amulet",
        "Belts" => "accessory.belt",
        "Rings" => "accessory.ring",
        "Jewels" => "jewel",
        "Life Flasks" => "flask.life",
        "Mana Flasks" => "flask.mana",
        "Charms" => "flask.charm",
        "Waystones" => "map.waystone",
        "Tablet" | "Precursor Tablets" => "map.tablet",
        "Relics" => "sanctum.relic",
        _ => return None,
    })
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
        assert_eq!(category(Some("Made Up")), None);
        assert_eq!(category(None), None);
    }
}
