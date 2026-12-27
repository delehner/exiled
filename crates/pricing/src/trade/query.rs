//! Item → trade search body.
//!
//! Mod lines are matched to trade stat ids through the public `data/stats` list by their
//! `template` ("+#% to Fire Resistance"). Matching ignores case and the `+` sign before a
//! number, prefers the "(Local)" variant on weapons and for the defences of armour, and
//! falls back to the opposite wording ("reduced" ↔ "increased", "fewer" ↔ "additional",
//! "less" ↔ "more") with the value negated, to the literal line for stats stored with a fixed number, and
//! to plurals folded ("2 Charm Slots" ↔ "# Charm Slot"). Stats whose text spans several
//! lines (tablet implicits with their uses remaining) are matched on the lines of one
//! modifier joined. Resistances, life, mana and attributes are summed into the pseudo
//! totals the trade site computes, so an implicit and an explicit of the same stat count
//! together. Lines with no match are skipped and reported.

use std::collections::HashMap;

use domain::{CraftTarget, StatTarget};
use item_parser::{Item, ModKind, ModLine, Rarity};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::filters::{
    GroupFilter, RangeFilter, StatFilter, ToggleFilter, TradeFilters, TradeRarity, valid_id,
};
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
    /// Ids by (group, [`singular`] text), for "Has 2 Charm Slots" ↔ "Has # Charm Slot".
    /// `None` when two different ids share the key: an ambiguous match is no match.
    by_singular: HashMap<(String, String), Option<String>>,
    /// Display text by stat id, for the labels of pseudo filters.
    text_by_id: HashMap<String, String>,
    /// Most lines in one stat text ("Adds Irradiated to a Map \n# use remaining" is two).
    max_lines: usize,
}

impl StatIndex {
    pub(crate) fn from_response(res: StatsResponse) -> Self {
        let mut by_text = HashMap::new();
        let mut by_singular: HashMap<(String, String), Option<String>> = HashMap::new();
        let mut text_by_id = HashMap::new();
        let mut max_lines = 1;
        for group in res.result {
            // An id the edited-search validation would reject is dropped here, so the
            // default search never fails on it: lines that would match it are skipped
            // and shown to the player as "not searched".
            for entry in group.entries.into_iter().filter(|e| valid_id(&e.id)) {
                max_lines = max_lines.max(entry.text.lines().count());
                text_by_id
                    .entry(entry.id.clone())
                    .or_insert_with(|| entry.text.clone());
                let text = normalize(&entry.text);
                by_singular
                    .entry((group.id.clone(), singular(&text)))
                    .and_modify(|id| {
                        if id.as_deref() != Some(entry.id.as_str()) {
                            *id = None;
                        }
                    })
                    .or_insert_with(|| Some(entry.id.clone()));
                // Duplicated texts exist (e.g. "# to Spirit"); the first one wins.
                by_text.entry((group.id.clone(), text)).or_insert(entry.id);
            }
        }
        Self {
            by_text,
            by_singular,
            text_by_id,
            max_lines,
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

    fn get_singular(&self, group: &str, text: &str) -> Option<&str> {
        self.by_singular
            .get(&(group.to_string(), singular(text)))?
            .as_deref()
    }

    /// Stat id and the value to search for one or more lines of one modifier, read as a
    /// single stat text. Tried in order: the template as is (the "(Local)" variant first
    /// where [`Local`] says so), the opposite wording with the value negated ("10% reduced
    /// X" is stored as "#% increased X" with -10, "4 fewer" as "# additional" with -4),
    /// the literal text for stats stored with a fixed number ("... for 60 seconds"), and
    /// last the same templates with plurals folded ("2 Charm Slots" ↔ "# Charm Slot").
    fn match_lines(
        &self,
        group: &str,
        lines: &[&ModLine],
        local: Local,
    ) -> Option<(String, Option<f64>)> {
        let join = |f: fn(&ModLine) -> &str| {
            normalize(&lines.iter().map(|l| f(l)).collect::<Vec<_>>().join(" "))
        };
        let text = join(|l| &l.template);
        let literal = join(|l| &l.text);
        let value = average(lines);
        let flipped = flip_wording(&text);
        let negated = value.map(|v| -v);
        let local_of = |t: &str| local.applies(t).then(|| format!("{t} (local)"));
        let templates = [
            (local_of(&text), value),
            (Some(text.clone()), value),
            (flipped.as_deref().and_then(local_of), negated),
            (flipped.clone(), negated),
        ];
        let exact = templates
            .iter()
            .chain([&(Some(literal), None)])
            .find_map(|(t, v)| Some((self.get(group, t.as_deref()?)?, *v)));
        let found = exact.or_else(|| {
            templates
                .iter()
                .find_map(|(t, v)| Some((self.get_singular(group, t.as_deref()?)?, *v)))
        });
        found.map(|(id, v)| (id.to_string(), v))
    }

    /// The default search for an item, as editable filters: every matched stat enabled,
    /// searched within ±`range_pct`; item level, quality and corrupted off. Errors when
    /// the item has mods but none of them match.
    pub(crate) fn filters(&self, item: &Item, options: RareOptions) -> Result<Search, Error> {
        self.search(item, options, false)
    }

    /// [`StatIndex::filters`] for the player to edit: the search can always be edited
    /// (R-F2-005), so an item whose mods all fail to match still gets one, by its base type
    /// and category with no stat, and the mods left out in `skipped`. Never used to price.
    pub(crate) fn editable(&self, item: &Item, options: RareOptions) -> Result<Search, Error> {
        self.search(item, options, true)
    }

    fn search(&self, item: &Item, options: RareOptions, editable: bool) -> Result<Search, Error> {
        let category = category(item.item_class.as_deref());
        let local = Local::of(category);

        let unique = item.rarity == Rarity::Unique;
        let mut pseudo: Vec<(String, f64)> = Vec::new();
        let mut stats: Vec<Matched> = Vec::new();
        let mut skipped = Vec::new();
        let mut lines = 0;

        // Desecrated lines: the trade list keeps them in their own `desecrated` group,
        // so they are not summed into an explicit filter (see [`merge`]).
        let desecrated = |line: &ModLine| {
            item.modifiers
                .iter()
                .filter(|m| m.desecrated)
                .any(|m| m.lines.iter().any(|l| std::ptr::eq(l, line)))
        };
        for block in blocks(item) {
            let group = block.group;
            lines += block.lines.len();
            let mut i = 0;
            while i < block.lines.len() {
                // A stat whose text spans several lines (tablet implicits) is matched on
                // the lines joined, longest first.
                let longest = self.max_lines.min(block.lines.len() - i);
                let joined = (2..=longest).rev().find_map(|n| {
                    let run = &block.lines[i..i + n];
                    self.match_lines(group, run, local).map(|m| (n, m))
                });
                if let Some((n, (id, value))) = joined {
                    let label = block.lines[i..i + n]
                        .iter()
                        .map(|l| l.text.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let state = block.lines[i..i + n].iter().all(|l| desecrated(l));
                    merge(&mut stats, id, &label, value, state);
                    i += n;
                    continue;
                }

                let line = block.lines[i];
                i += 1;
                if group != "enchant" && self.add_pseudo(line, &mut pseudo) {
                    continue;
                }
                match self.match_lines(group, &[line], local) {
                    Some((id, value)) => merge(&mut stats, id, &line.text, value, desecrated(line)),
                    None => skipped.push(line.text.clone()),
                }
            }
        }

        // A unique is found by its name, so none of its lines matching is no reason to fail.
        let unmatched = lines > 0 && pseudo.is_empty() && stats.is_empty() && !unique;
        if unmatched && !editable {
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
                // A rare is searched within ±slack of each value. A unique asks for the rolls
                // it has or better (the minimum with the slack, no maximum), and only the lines
                // that roll: a fixed line is in every copy, so it stays off.
                let (min, max) = match value {
                    Some(v) if unique => (Some(bounds(v, options.range_pct).0), None),
                    Some(v) => {
                        let (min, max) = bounds(v, options.range_pct);
                        (Some(min), Some(max))
                    }
                    None => (None, None),
                };
                StatFilter {
                    id,
                    label,
                    enabled: !unique || value.is_some(),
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
                required_level: crate::filters::RangeFilter::default(),
                // A unique is searched in its own state: corrupted copies are not priced as
                // clean ones, and clean ones are not priced as corrupted.
                corrupted: ToggleFilter {
                    enabled: unique,
                    value: item.corrupted,
                },
                category: category.map(str::to_string),
                rarity: match item.rarity {
                    Rarity::Normal => TradeRarity::Normal,
                    Rarity::Unique => TradeRarity::Unique,
                    // Rares with the same mods and more would price a cheap magic item.
                    Rarity::Magic if explicit_count(item) <= 2 => TradeRarity::Magic,
                    _ => TradeRarity::Nonunique,
                },
                name: if unique { item.name.clone() } else { None },
                // Without mods to search on, the base type is what sets the price; so it
                // does for normal and magic jewels, flasks, charms and waystones (a Ruby is
                // not a Sapphire, a tier 15 waystone not a tier 1). Gear is searched by
                // category and mods. A magic base is only searched once known: from simple
                // text without the base list its line still carries the affix names.
                base_type: ((lines == 0
                    || unmatched
                    || unique
                    || (typed_by_base(category)
                        && matches!(item.rarity, Rarity::Normal | Rarity::Magic)))
                    && (item.rarity != Rarity::Magic || item.name.is_some()))
                .then(|| item.base_type.clone()),
                groups: Vec::new(),
            },
            skipped,
        })
    }

    /// The search for a base with the item's fractured mod (crafting's "fractured base"):
    /// the item's base type, at least its item level, not corrupted, and each fractured
    /// line in the trade list's `fractured` group with a minimum of the rolled value less
    /// `range_pct`, no maximum. Errors when the item has no fractured mod or none matches.
    pub(crate) fn fractured_base(
        &self,
        item: &Item,
        options: RareOptions,
    ) -> Result<Search, Error> {
        let category = category(item.item_class.as_deref());
        let local = Local::of(category);
        let mut stats = Vec::new();
        let mut skipped = Vec::new();
        for line in item
            .modifiers
            .iter()
            .filter(|m| m.fractured)
            .flat_map(|m| &m.lines)
        {
            match self.match_lines("explicit", &[line], local) {
                Some((id, value)) => {
                    let id = match id.strip_prefix("explicit.") {
                        Some(rest) => format!("fractured.{rest}"),
                        None => id,
                    };
                    stats.push(StatFilter {
                        id,
                        label: line.text.clone(),
                        enabled: true,
                        value,
                        min: value.map(|v| bounds(v, options.range_pct).0),
                        max: None,
                    });
                }
                None => skipped.push(line.text.clone()),
            }
        }
        if stats.is_empty() {
            return Err(Error::NoMatchingMods { skipped });
        }
        Ok(Search {
            filters: TradeFilters {
                stats,
                item_level: RangeFilter {
                    enabled: item.item_level.is_some(),
                    min: item.item_level.map(f64::from),
                    max: None,
                },
                quality: RangeFilter::default(),
                required_level: RangeFilter::default(),
                corrupted: ToggleFilter {
                    enabled: true,
                    value: false,
                },
                category: category.map(str::to_string),
                rarity: TradeRarity::Nonunique,
                name: None,
                base_type: Some(item.base_type.clone()),
                groups: Vec::new(),
            },
            skipped,
        })
    }

    /// The stat id of a mod template ("+#% to Fire Resistance") in the `explicit` list, the
    /// "(Local)" variant first where [`Local`] says the item has one.
    fn explicit_id(&self, template: &str, local: Local) -> Option<String> {
        let text = normalize(template);
        let local_text = local.applies(&text).then(|| format!("{text} (local)"));
        local_text
            .iter()
            .chain([&text])
            .find_map(|t| self.get("explicit", t))
            .or_else(|| self.get_singular("explicit", &text))
            .map(str::to_string)
    }

    /// The search for the finished item of a craft target (crafting's "Buy" price for a
    /// broadened target): the base type, each wanted stat that is a plain mod as a filter, and
    /// each broadened group as a trade `count` group with the group's `count` as minimum, so
    /// a listing matches when the craft would have been accepted. A stat with a tier asks
    /// for the stat only (the trade site has no tiers here); one with a minimum value asks
    /// for it less `range_pct`. Errors when nothing in the target matches the stat list.
    pub(crate) fn craft_target(
        &self,
        target: &CraftTarget,
        options: RareOptions,
    ) -> Result<Search, Error> {
        let category = category(target.item_class.as_deref());
        let local = Local::of(category);
        let mut skipped = Vec::new();
        let mut filter = |stat: &StatTarget| -> Option<StatFilter> {
            let Some(id) = self.explicit_id(&stat.template, local) else {
                skipped.push(stat.template.clone());
                return None;
            };
            let min = match (stat.max_tier, stat.min) {
                (None, Some(v)) if v.is_finite() => Some(bounds(v, options.range_pct).0),
                _ => None,
            };
            Some(StatFilter {
                id,
                label: stat.template.clone(),
                enabled: true,
                value: stat.min,
                min,
                max: None,
            })
        };
        let mut stats: Vec<StatFilter> = Vec::new();
        for stat in target.stats.iter().filter(|s| s.kind.is_craftable()) {
            if let Some(f) = filter(stat)
                && !stats.iter().any(|s| s.id == f.id)
            {
                stats.push(f);
            }
        }
        let mut groups = Vec::new();
        for group in &target.groups {
            let mut members: Vec<StatFilter> = Vec::new();
            for m in &group.members {
                if let Some(f) = filter(m)
                    && !members.iter().any(|s| s.id == f.id)
                {
                    members.push(f);
                }
            }
            if members.is_empty() {
                continue;
            }
            let label = group.label.clone().unwrap_or_else(|| {
                members
                    .iter()
                    .map(|m| m.label.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ")
            });
            groups.push(GroupFilter {
                label,
                enabled: true,
                min_count: group.count.clamp(1, members.len() as u32),
                stats: members,
            });
        }
        if stats.is_empty() && groups.is_empty() {
            return Err(Error::NoMatchingMods { skipped });
        }
        Ok(Search {
            filters: TradeFilters {
                stats,
                item_level: RangeFilter::default(),
                quality: RangeFilter::default(),
                required_level: RangeFilter::default(),
                corrupted: ToggleFilter {
                    enabled: false,
                    value: false,
                },
                category: category.map(str::to_string),
                rarity: TradeRarity::Nonunique,
                name: None,
                base_type: target.base_type.clone(),
                groups,
            },
            skipped,
        })
    }

    /// Adds a resistance/life/mana/attribute line to the pseudo totals. `false` when the
    /// line is not one of those (or the stat list lacks the pseudo stat).
    fn add_pseudo(&self, line: &ModLine, pseudo: &mut Vec<(String, f64)>) -> bool {
        let Some(value) = average(&[line]) else {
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
            // Tablets: the uses left, when the line is not part of a matched implicit.
            "# uses remaining" | "# use remaining" => &["# uses remaining (tablets)"],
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

/// Consecutive mod lines searched in one stat group, where a multi-line stat may span
/// several of them.
struct Block<'a> {
    group: &'static str,
    lines: Vec<&'a ModLine>,
}

/// The item's mod lines by modifier. Advanced text marks where each modifier starts, so
/// a block is one modifier; simple text has one modifier per line, so consecutive
/// modifiers of the same group form one block.
///
/// Fractured, desecrated and crafted mods are searched in `explicit`: the trade list's
/// `fractured`, `desecrated` and `crafted` groups hold the same stats, and searching them
/// would only return items where the mod has that state.
fn blocks(item: &Item) -> Vec<Block<'_>> {
    let mut blocks: Vec<Block> = Vec::new();
    for m in &item.modifiers {
        let group = match m.kind {
            ModKind::Implicit => "implicit",
            ModKind::Rune => "rune",
            ModKind::Enchant => "enchant",
            ModKind::Prefix | ModKind::Suffix | ModKind::Explicit | ModKind::Unique => "explicit",
        };
        match blocks.last_mut() {
            Some(last) if !item.advanced && last.group == group => last.lines.extend(&m.lines),
            _ => blocks.push(Block {
                group,
                lines: m.lines.iter().collect(),
            }),
        }
    }
    blocks
}

/// Categories priced by their base as much as by their mods: jewels, flasks, charms and
/// waystones.
fn typed_by_base(category: Option<&str>) -> bool {
    category.is_some_and(|c| c == "jewel" || c.starts_with("flask.") || c == "map.waystone")
}

/// Prefixes and suffixes (or explicit lines of simple text) of the item.
fn explicit_count(item: &Item) -> usize {
    item.modifiers
        .iter()
        .filter(|m| {
            matches!(
                m.kind,
                ModKind::Prefix | ModKind::Suffix | ModKind::Explicit
            )
        })
        .count()
}

/// Which stats of an item are local, so their "(Local)" trade variant is searched first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Local {
    /// Jewellery, jewels, flasks, quivers...: every stat is global.
    None,
    /// Weapons: their attack speed, accuracy and damage are the weapon's own.
    Weapon,
    /// Armour: only the defences are the item's own. Attack speed or accuracy on gloves
    /// and helmets is global, though the trade list has a "(Local)" variant of both (the
    /// weapon's); searching that one finds no gloves at all.
    Armour,
}

impl Local {
    fn of(category: Option<&str>) -> Self {
        match category {
            Some(c) if c.starts_with("weapon") => Self::Weapon,
            Some(c) if c.starts_with("armour") && c != "armour.quiver" => Self::Armour,
            _ => Self::None,
        }
    }

    /// The "(Local)" variant of this normalized stat text is the one to try first.
    fn applies(self, text: &str) -> bool {
        match self {
            Self::None => false,
            Self::Weapon => true,
            Self::Armour => ["armour", "evasion", "energy shield", "block"]
                .iter()
                .any(|w| text.contains(w)),
        }
    }
}

/// A matched stat while building: the item lines behind it and their summed value.
struct Matched {
    id: String,
    labels: Vec<String>,
    value: Option<f64>,
    /// Every line behind `value` is desecrated.
    desecrated: bool,
}

/// Same stat twice (e.g. two lines of one hybrid): one filter with the summed value.
///
/// A desecrated line is not summed with plain lines of the same stat: the trade list keeps
/// desecrated mods in their own group (`desecrated.stat_…`), and whether an explicit
/// filter counts them is not known, so a summed minimum could miss the very same item.
/// The filter keeps the plain lines' value (the desecrated line stays in the label);
/// a stat with only desecrated lines keeps theirs.
fn merge(stats: &mut Vec<Matched>, id: String, label: &str, value: Option<f64>, desecrated: bool) {
    match stats.iter_mut().find(|m| m.id == id) {
        Some(existing) => {
            existing.labels.push(label.to_string());
            existing.value = match (existing.desecrated, desecrated) {
                // A desecrated line next to plain ones: left out of the value.
                (false, true) => existing.value,
                // The first plain line replaces the desecrated value.
                (true, false) => value,
                _ => match (existing.value, value) {
                    (Some(a), Some(b)) => Some(a + b),
                    (a, b) => a.or(b),
                },
            };
            existing.desecrated &= desecrated;
        }
        None => stats.push(Matched {
            id,
            labels: vec![label.to_string()],
            value,
            desecrated,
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
    // The trade API's `count` group: at least `min` of its stats.
    let mut stat_groups: Vec<Value> = vec![json!({ "type": "and", "filters": stats })];
    stat_groups.extend(filters.groups.iter().filter(|g| g.enabled).filter_map(|g| {
        let members: Vec<Value> = g
            .stats
            .iter()
            .filter(|s| s.enabled)
            .map(|s| match bounds_json(s.min, s.max) {
                Some(value) => json!({ "id": s.id, "value": value }),
                None => json!({ "id": s.id }),
            })
            .collect();
        (!members.is_empty()).then(|| {
            let min = g.min_count.clamp(1, members.len() as u32);
            json!({ "type": "count", "value": { "min": min }, "filters": members })
        })
    }));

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
    if filters.required_level.enabled
        && let Some(value) = bounds_json(filters.required_level.min, filters.required_level.max)
    {
        search_filters.insert("req_filters".into(), json!({ "filters": { "lvl": value } }));
    }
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
        "stats": stat_groups,
        "filters": Value::Object(search_filters),
    });
    if let Some(base) = &filters.base_type {
        query["type"] = json!(base);
    }
    if let Some(name) = &filters.name {
        query["name"] = json!(name);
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

/// Wordings the game shows for a negative value of a stat stored with the other one.
const OPPOSITES: [(&str, &str); 3] = [
    ("reduced", "increased"),
    ("fewer", "additional"),
    ("less", "more"),
];

/// The text with its first opposite-able word swapped ("reduced" → "increased",
/// "fewer" → "additional"...).
fn flip_wording(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(' ').collect();
    words.iter().enumerate().find_map(|(i, word)| {
        let other = OPPOSITES.iter().find_map(|&(a, b)| match *word {
            w if w == a => Some(b),
            w if w == b => Some(a),
            _ => None,
        })?;
        let mut flipped = words.clone();
        flipped[i] = other;
        Some(flipped.join(" "))
    })
}

/// Plurals folded for matching: a trailing "s" dropped from every word, so "has # charm
/// slots" and "has # charm slot" share a key. Used only when nothing matches exactly.
fn singular(text: &str) -> String {
    text.split(' ')
        .map(|w| w.strip_suffix('s').unwrap_or(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Value searched for one or more lines: the average for "Adds # to #", as the trade
/// site does.
fn average(lines: &[&ModLine]) -> Option<f64> {
    let values: Vec<f64> = lines
        .iter()
        .flat_map(|l| &l.values)
        .map(|r| r.value)
        .collect();
    if values.is_empty() {
        return None;
    }
    Some(values.iter().sum::<f64>() / values.len() as f64)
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
pub(crate) const CATEGORIES: &[(&str, &str)] = &[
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
    // PoE 2 1.0 split shields into three classes; the trade category stays one.
    ("Tower Shields", "armour.shield"),
    ("Crest Shields", "armour.shield"),
    ("Targes", "armour.shield"),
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

    /// The bug report's item: magic gloves with added physical damage and attack speed.
    /// Both are global on gloves; the "(Local)" attack speed is a weapon's and would find
    /// no gloves at all.
    #[test]
    fn magic_gloves_search_global_attack_stats() {
        for fixture in ["magic_gloves_advanced.txt", "magic_gloves_simple.txt"] {
            let built = index()
                .build(&fixture_item(fixture), RareOptions::default())
                .unwrap();
            assert!(built.skipped.is_empty(), "{fixture}: {:?}", built.skipped);
            let q = &built.body["query"];
            assert_eq!(
                q["filters"]["type_filters"]["filters"]["category"]["option"],
                "armour.gloves"
            );
            // Magic with two mods: magic listings, not rares that have them and more.
            assert_eq!(
                q["filters"]["type_filters"]["filters"]["rarity"]["option"],
                "magic"
            );
            // Gear is searched by its mods: no type, no item level.
            assert!(q.get("type").is_none(), "{fixture}");
            assert!(
                q["filters"]["type_filters"]["filters"]
                    .get("ilvl")
                    .is_none(),
                "{fixture}"
            );
            let speed = filter(&built, "explicit.stat_681332047");
            assert_eq!(speed["value"]["min"], 5.0);
            assert_eq!(speed["value"]["max"], 7.0);
            // Adds 2 to 3 → 2.5 ± 10%.
            let phys = filter(&built, "explicit.stat_3032590688");
            assert_eq!(phys["value"]["min"], 2.25);
            assert_eq!(phys["value"]["max"], 2.75);
            assert_eq!(filters(&built).len(), 2, "{fixture}");
        }
    }

    #[test]
    fn armour_keeps_local_defences_only() {
        let built = index()
            .build(
                &with_mods(
                    "Helmets",
                    "Rare",
                    "+50 to Accuracy Rating\n20% increased Evasion Rating\n+30 to maximum Energy Shield",
                ),
                RareOptions::default(),
            )
            .unwrap();
        filter(&built, "explicit.stat_803737631"); // # to Accuracy Rating (global)
        filter(&built, "explicit.stat_124859000"); // #% increased Evasion Rating (Local)
        filter(&built, "explicit.stat_4052037485"); // # to maximum Energy Shield (Local)
        // A weapon still takes the local attack stats.
        let built = index()
            .build(
                &with_mods("Bows", "Magic", "10% increased Attack Speed"),
                RareOptions::default(),
            )
            .unwrap();
        filter(&built, "explicit.stat_210067635");
        // A quiver is not armour here: global.
        let built = index()
            .build(
                &with_mods("Quivers", "Magic", "10% increased Attack Speed"),
                RareOptions::default(),
            )
            .unwrap();
        filter(&built, "explicit.stat_681332047");
    }

    /// Jewels, flasks, charms and waystones are searched with their base as type once it
    /// is known; a magic one from simple text without the base list is not.
    #[test]
    fn jewels_flasks_and_waystones_search_their_base() {
        for (fixture, base) in [
            ("magic_jewel_ruby.txt", "Ruby"),
            ("magic_life_flask.txt", "Ultimate Life Flask"),
            ("magic_waystone.txt", "Waystone (Tier 6)"),
        ] {
            let built = real_index()
                .filters(&fixture_item(fixture), RareOptions::default())
                .unwrap();
            assert_eq!(built.filters.base_type.as_deref(), Some(base), "{fixture}");
            assert_eq!(built.filters.rarity, TradeRarity::Magic, "{fixture}");
            assert_eq!(default_body(&built.filters)["query"]["type"], base);
            // The same search passes the edit rules ("Search again" with magic rarity).
            let edited = body(&built.filters).unwrap();
            assert_eq!(
                edited["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
                "magic"
            );
        }
        let simple = with_mods("Jewels", "Magic", "10% increased Physical Damage");
        let built = index().build(&simple, RareOptions::default()).unwrap();
        assert!(built.body["query"].get("type").is_none());
        let mut known = simple.clone();
        assert!(item_parser::resolve_magic_base(&mut known, |b| b == "Thing"));
        let built = index().build(&known, RareOptions::default()).unwrap();
        assert_eq!(built.body["query"]["type"], "Thing");
        // A rare jewel is still searched by its mods only.
        let built = index()
            .build(
                &with_mods("Jewels", "Rare", "10% increased Physical Damage"),
                RareOptions::default(),
            )
            .unwrap();
        assert!(built.body["query"].get("type").is_none());
        assert_eq!(
            built.body["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "nonunique"
        );
    }

    /// A normal item has no mods: it is searched by its base type and the normal rarity.
    #[test]
    fn normal_items_search_their_base() {
        let built = index()
            .build(&fixture_item("normal_gloves.txt"), RareOptions::default())
            .unwrap();
        let q = &built.body["query"];
        assert_eq!(q["type"], "Gauze Wraps");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "normal"
        );
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["category"]["option"],
            "armour.gloves"
        );
        assert!(filters(&built).is_empty());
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

    /// R-F2-005: the search can always be edited, even when no mod matched a trade stat.
    #[test]
    fn all_lines_unknown_still_gives_an_editable_search() {
        let item = with_mods("Rings", "Rare", "Grants a made up bonus of 3");
        let built = index().editable(&item, RareOptions::default()).unwrap();
        assert!(built.filters.stats.is_empty());
        assert_eq!(
            built.skipped,
            vec!["Grants a made up bonus of 3".to_string()]
        );
        assert_eq!(built.filters.base_type, Some(item.base_type.clone()));
        assert_eq!(built.filters.category.as_deref(), Some("accessory.ring"));
        // Pricing still refuses it: a rare is never priced by its base alone.
        assert!(matches!(
            index().filters(&item, RareOptions::default()),
            Err(Error::NoMatchingMods { .. })
        ));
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
        merge(&mut stats, "explicit.a".into(), "+5 to X", Some(5.0), false);
        merge(&mut stats, "explicit.a".into(), "+3 to X", Some(3.0), false);
        merge(&mut stats, "explicit.b".into(), "Y", None, false);
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].labels.join(" / "), "+5 to X / +3 to X");
        assert_eq!(stats[0].value, Some(8.0));
        assert_eq!(stats[1].value, None);
    }

    #[test]
    fn a_desecrated_line_is_not_summed_with_plain_ones() {
        // Either order: the plain lines' value, both labels.
        for order in [[false, true], [true, false]] {
            let mut stats = Vec::new();
            for desecrated in order {
                let (label, v) = if desecrated {
                    ("94% desecrated", 94.0)
                } else {
                    ("41%", 41.0)
                };
                merge(&mut stats, "explicit.ev".into(), label, Some(v), desecrated);
            }
            assert_eq!(stats.len(), 1);
            assert_eq!(stats[0].value, Some(41.0), "{order:?}");
            assert_eq!(stats[0].labels.len(), 2);
            assert!(!stats[0].desecrated);
        }
        // Only desecrated lines: their own (summed) value.
        let mut stats = Vec::new();
        merge(&mut stats, "explicit.ev".into(), "a", Some(10.0), true);
        merge(&mut stats, "explicit.ev".into(), "b", Some(5.0), true);
        assert_eq!(stats[0].value, Some(15.0));
        assert!(stats[0].desecrated);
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

    /// The trade stats every real capture needs, taken from the live list (all groups
    /// but `skill` and `sanctum`, only the entries the captures match plus the other
    /// "Charm Slot" stats).
    fn real_index() -> StatIndex {
        let text = include_str!("../../tests/fixtures/trade_stats_real_captures.json");
        StatIndex::from_response(serde_json::from_str(text).unwrap())
    }

    /// Every capture in `item_parser/tests/fixtures` that has mods.
    fn captures_with_mods() -> Vec<(String, Item)> {
        let dir = format!(
            "{}/../item_parser/tests/fixtures",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "txt"))
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|p| {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                (name, item(&std::fs::read_to_string(&p).unwrap()))
            })
            .filter(|(_, it)| !it.modifiers.is_empty())
            .collect()
    }

    fn assert_every_line_matches(index: &StatIndex) {
        let captures = captures_with_mods();
        assert!(captures.len() >= 30, "captures found: {}", captures.len());
        for (name, it) in captures {
            let search = index
                .filters(&it, RareOptions::default())
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert!(search.skipped.is_empty(), "{name}: {:?}", search.skipped);
        }
    }

    #[test]
    fn every_real_capture_line_matches() {
        assert_every_line_matches(&real_index());
    }

    /// Run with `cargo test -p pricing -- --ignored`: the same check against the live
    /// stat list, which has every stat (and so every chance of an ambiguous plural).
    #[tokio::test]
    #[ignore]
    async fn every_real_capture_line_matches_live_stats() {
        let config = crate::Config::default();
        let res: StatsResponse = reqwest::Client::builder()
            .user_agent(&config.user_agent)
            .build()
            .unwrap()
            .get(format!("{}/api/trade2/data/stats", config.trade_url))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_every_line_matches(&StatIndex::from_response(res));
    }

    fn stat<'a>(search: &'a Search, id: &str) -> &'a StatFilter {
        search
            .filters
            .stats
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("no stat {id} in {:#?}", search.filters.stats))
    }

    #[test]
    fn tablet_implicit_spans_two_lines() {
        for (file, id, uses) in [
            ("normal_tablet.txt", "implicit.stat_4041853756", 10.0),
            (
                "magic_tablet_empty_affix_name.txt",
                "implicit.stat_3035440454",
                10.0,
            ),
            ("unique_tablet.txt", "implicit.stat_3376302538", 5.0),
            (
                "unique_tablet_unidentified.txt",
                "implicit.stat_3376302538",
                5.0,
            ),
        ] {
            let search = real_index()
                .filters(&fixture_item(file), RareOptions::default())
                .unwrap_or_else(|e| panic!("{file}: {e:?}"));
            assert!(search.skipped.is_empty(), "{file}: {:?}", search.skipped);
            let implicit = stat(&search, id);
            assert_eq!(implicit.value, Some(uses), "{file}");
            assert!(implicit.label.ends_with(" uses remaining"), "{file}");
            // One filter for both lines, not a second one for the uses.
            assert!(
                search
                    .filters
                    .stats
                    .iter()
                    .all(|s| s.id != "pseudo.pseudo_number_of_uses_remaining"),
                "{file}"
            );
        }
        let search = real_index()
            .filters(&fixture_item("normal_tablet.txt"), RareOptions::default())
            .unwrap();
        assert_eq!(
            stat(&search, "implicit.stat_4041853756").label,
            "Adds Irradiated to a Map, 10 uses remaining"
        );
    }

    #[test]
    fn simple_text_tablet_joins_consecutive_lines() {
        let it = item(
            "Item Class: Tablet\nRarity: Normal\nIrradiated Tablet\n--------\n\
             Item Level: 79\n--------\n\
             Adds Irradiated to a Map (implicit)\n10 uses remaining (implicit)",
        );
        assert_eq!(it.modifiers.len(), 2);
        let search = real_index().filters(&it, RareOptions::default()).unwrap();
        assert_eq!(search.filters.stats.len(), 1);
        assert_eq!(stat(&search, "implicit.stat_4041853756").value, Some(10.0));
    }

    #[test]
    fn uses_remaining_alone_is_the_pseudo_stat() {
        let it = item(
            "Item Class: Tablet\nRarity: Normal\nMade Up Tablet\n--------\n\
             Item Level: 79\n--------\n\
             { Implicit Modifier }\nAdds Made Up Things to a Map\n7 uses remaining",
        );
        let search = real_index().filters(&it, RareOptions::default()).unwrap();
        assert_eq!(
            stat(&search, "pseudo.pseudo_number_of_uses_remaining").value,
            Some(7.0)
        );
        assert_eq!(search.skipped, ["Adds Made Up Things to a Map"]);
    }

    #[test]
    fn hybrid_mod_lines_stay_separate_stats() {
        // Two lines under one advanced header that are not one multi-line stat.
        let search = real_index()
            .filters(
                &fixture_item("rare_gloves_fractured.txt"),
                RareOptions::default(),
            )
            .unwrap();
        assert!(search.skipped.is_empty(), "{:?}", search.skipped);
        assert!(search.filters.stats.iter().all(|s| !s.label.contains(", ")));
    }

    #[test]
    fn plural_count_matches_singular_stat() {
        let search = real_index()
            .filters(
                &fixture_item("unique_belt_implicits.txt"),
                RareOptions::default(),
            )
            .unwrap();
        assert!(search.skipped.is_empty(), "{:?}", search.skipped);
        // Implicit "Has # Charm Slot", not the explicit one nor "# Charm Slot".
        let slots = stat(&search, "implicit.stat_1416292992");
        assert_eq!(slots.label, "Has 2 Charm Slots");
        assert_eq!(slots.value, Some(2.0));
    }

    #[test]
    fn ambiguous_plural_is_no_match() {
        let res: StatsResponse = serde_json::from_value(json!({ "result": [
            { "id": "explicit", "entries": [
                { "id": "explicit.stat_1", "text": "# Made Up Slot" },
                { "id": "explicit.stat_2", "text": "# Made Up Slots Total" },
                { "id": "explicit.stat_3", "text": "# Made Up Slot Total" },
                { "id": "explicit.stat_4", "text": "+# to maximum Life" },
            ] },
        ] }))
        .unwrap();
        let index = StatIndex::from_response(res);
        let it = with_mods(
            "Rings",
            "Rare",
            "+30 to maximum Life\n2 Made Up Slots\n2 Made Up Slots Totals",
        );
        let search = index.filters(&it, RareOptions::default()).unwrap();
        // "Slots" folds to the one "Slot" stat; "Slots Totals" folds to two ids.
        assert_eq!(stat(&search, "explicit.stat_1").value, Some(2.0));
        assert_eq!(search.skipped, ["2 Made Up Slots Totals"]);
        // An exact text wins over the folded one.
        let it = with_mods("Rings", "Rare", "2 Made Up Slots Total");
        let search = index.filters(&it, RareOptions::default()).unwrap();
        stat(&search, "explicit.stat_2");
    }

    #[test]
    fn literal_number_stat_matches_the_raw_line() {
        let search = real_index()
            .filters(
                &fixture_item("unique_belt_implicits.txt"),
                RareOptions::default(),
            )
            .unwrap();
        let rare = stat(&search, "explicit.stat_2913235441");
        assert_eq!(
            rare.label,
            "When you kill a Rare monster, you gain its Modifiers for 60 seconds"
        );
        // The number is part of the stat, not a value to search.
        assert_eq!((rare.value, rare.min, rare.max), (None, None, None));
    }

    #[test]
    fn fewer_flips_to_additional_with_negated_value() {
        let search = real_index()
            .filters(&fixture_item("unique_helmet.txt"), RareOptions::default())
            .unwrap();
        assert!(search.skipped.is_empty(), "{:?}", search.skipped);
        let surrounded = stat(&search, "explicit.stat_2267564181");
        assert_eq!(surrounded.label, "Require 4 fewer enemies to be Surrounded");
        assert_eq!(
            (surrounded.value, surrounded.min, surrounded.max),
            (Some(-4.0), Some(-5.0), None),
            "a unique asks for its rolls or better: a minimum only"
        );
    }

    #[test]
    fn fractured_desecrated_and_crafted_mods_search_explicit() {
        let search = real_index()
            .filters(
                &fixture_item("rare_crossbow_fractured_corrupted.txt"),
                RareOptions::default(),
            )
            .unwrap();
        assert!(search.skipped.is_empty(), "{:?}", search.skipped);
        assert!(search.filters.stats.iter().all(|s| {
            !["fractured.", "desecrated.", "crafted."]
                .iter()
                .any(|g| s.id.starts_with(g))
        }));
    }

    #[test]
    fn fractured_base_searches_the_fractured_mod_on_the_base() {
        let item = fixture_item("rare_crossbow_fractured_corrupted.txt");
        let search = real_index()
            .fractured_base(&item, RareOptions::default())
            .unwrap();
        let f = &search.filters;
        assert_eq!(f.stats.len(), 1, "{:?}", f.stats);
        let s = &f.stats[0];
        assert!(s.id.starts_with("fractured."), "{}", s.id);
        assert!(s.label.contains("Elemental Damage with Attacks"));
        assert_eq!(s.value, Some(135.0));
        assert!(s.min.is_some_and(|m| m < 135.0) && s.max.is_none());
        assert_eq!(f.base_type.as_deref(), Some("Gemini Crossbow"));
        assert!(f.item_level.enabled && f.item_level.min == Some(86.0));
        assert!(f.corrupted.enabled && !f.corrupted.value);
        let body = default_body(f).to_string();
        assert!(body.contains("\"type\":\"Gemini Crossbow\""), "{body}");
        assert!(body.contains("fractured."), "{body}");

        // An item without a fractured mod has nothing to search.
        let plain = fixture_item("rare_bow_advanced.txt");
        assert!(
            real_index()
                .fractured_base(&plain, RareOptions::default())
                .is_err()
        );
    }

    #[test]
    fn flips_the_first_opposite_word() {
        assert_eq!(
            flip_wording("#% reduced attack speed").as_deref(),
            Some("#% increased attack speed")
        );
        assert_eq!(
            flip_wording("require # fewer enemies to be surrounded").as_deref(),
            Some("require # additional enemies to be surrounded")
        );
        assert_eq!(
            flip_wording("#% more damage").as_deref(),
            Some("#% less damage")
        );
        // Whole words only.
        assert_eq!(flip_wording("# to maximum life"), None);
        assert_eq!(flip_wording("#% to lessened things"), None);
    }

    #[test]
    fn singular_folds_plurals() {
        assert_eq!(singular("has # charm slots"), singular("has # charm slot"));
        assert_eq!(
            singular("adds irradiated to a map # uses remaining"),
            singular("adds irradiated to a map # use remaining")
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

    /// PoE 2 1.0's three shield classes (synthetic captures, to confirm on launch day)
    /// parse and search the shield category, like plain "Shields".
    #[test]
    fn the_three_shield_classes_of_1_0_search_shields() {
        let fixtures = [
            include_str!("../../../item_parser/tests/fixtures/rare_tower_shield_1_0.txt"),
            include_str!("../../../item_parser/tests/fixtures/rare_crest_shield_1_0.txt"),
            include_str!("../../../item_parser/tests/fixtures/rare_targe_1_0.txt"),
        ];
        for text in fixtures {
            let parsed = item(text);
            assert_eq!(
                category(parsed.item_class.as_deref()),
                Some("armour.shield"),
                "{:?}",
                parsed.item_class
            );
        }
        assert_eq!(category(Some("Shields")), Some("armour.shield"));
    }

    // ---- broadened craft targets: the trade API's `count` group ----

    fn craft_stat(template: &str) -> StatTarget {
        StatTarget {
            template: template.into(),
            min: None,
            max_tier: Some(2),
            kind: domain::StatKind::Explicit,
            values: Vec::new(),
            origin: domain::StatOrigin::Rolled,
            weight: 1.0,
            hybrid: None,
        }
    }

    fn craft_target(stats: Vec<StatTarget>, groups: Vec<domain::CraftGroup>) -> CraftTarget {
        CraftTarget {
            slot: None,
            item_class: Some("Rings".into()),
            base_type: Some("Sapphire Ring".into()),
            min_item_level: Some(82),
            stats,
            groups,
            notes: Vec::new(),
            effects: Vec::new(),
        }
    }

    #[test]
    fn a_broadened_group_is_a_count_group_with_the_wanted_minimum() {
        let target = craft_target(
            vec![craft_stat("+# to maximum Life")],
            vec![domain::CraftGroup {
                count: 2,
                members: vec![
                    craft_stat("+#% to Fire Resistance"),
                    craft_stat("+#% to Cold Resistance"),
                    craft_stat("+#% to Lightning Resistance"),
                ],
                preset: Some("elemental_resistance".into()),
                label: None,
            }],
        );
        let search = index()
            .craft_target(&target, RareOptions::default())
            .unwrap();
        assert!(search.skipped.is_empty(), "{:?}", search.skipped);
        let body = default_body(&search.filters);
        let stats = body["query"]["stats"].as_array().unwrap();
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0]["type"], "and");
        assert_eq!(stats[0]["filters"].as_array().unwrap().len(), 1);
        assert_eq!(stats[1]["type"], "count");
        assert_eq!(stats[1]["value"], json!({ "min": 2 }));
        let members = stats[1]["filters"].as_array().unwrap();
        assert_eq!(members.len(), 3);
        assert!(members.iter().all(|m| valid_id(m["id"].as_str().unwrap())));
        // The base type is searched too, and the whole search validates as edited filters.
        assert_eq!(body["query"]["type"], "Sapphire Ring");
        super::body(&search.filters).unwrap();
    }

    #[test]
    fn members_missing_from_the_stat_list_are_skipped_and_the_count_follows() {
        let target = craft_target(
            Vec::new(),
            vec![domain::CraftGroup {
                count: 3,
                members: vec![
                    craft_stat("+#% to Fire Resistance"),
                    craft_stat("+#% to Cold Resistance"),
                    craft_stat("+# to a mod nobody has"),
                ],
                preset: None,
                label: Some("resistances".into()),
            }],
        );
        let search = index()
            .craft_target(&target, RareOptions::default())
            .unwrap();
        assert_eq!(search.skipped, ["+# to a mod nobody has"]);
        let group = &search.filters.groups[0];
        assert_eq!(
            (group.label.as_str(), group.min_count, group.stats.len()),
            ("resistances", 2, 2)
        );
        // No plain stats: the `and` group is empty and the count group does the work.
        let nothing = craft_target(Vec::new(), Vec::new());
        assert!(matches!(
            index().craft_target(&nothing, RareOptions::default()),
            Err(Error::NoMatchingMods { .. })
        ));
    }

    #[test]
    fn a_disabled_group_and_an_empty_one_send_nothing() {
        let mut search = index()
            .craft_target(
                &craft_target(
                    vec![craft_stat("+# to maximum Life")],
                    vec![domain::CraftGroup {
                        count: 1,
                        members: vec![craft_stat("+#% to Fire Resistance")],
                        preset: None,
                        label: None,
                    }],
                ),
                RareOptions::default(),
            )
            .unwrap();
        search.filters.groups[0].enabled = false;
        let body = default_body(&search.filters);
        assert_eq!(body["query"]["stats"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn edited_groups_are_validated() {
        let search = index()
            .craft_target(
                &craft_target(
                    Vec::new(),
                    vec![domain::CraftGroup {
                        count: 1,
                        members: vec![craft_stat("+#% to Fire Resistance")],
                        preset: None,
                        label: None,
                    }],
                ),
                RareOptions::default(),
            )
            .unwrap();
        let mut f = search.filters.clone();
        f.groups[0].min_count = 2;
        assert!(super::body(&f).is_err(), "more than the stats it has");
        f.groups[0].min_count = 0;
        assert!(super::body(&f).is_err(), "at least one");
        let mut f = search.filters;
        f.groups[0].stats[0].id = "not an id".into();
        assert!(super::body(&f).is_err());
    }

    #[test]
    fn filters_from_older_uis_have_no_groups() {
        let search = index()
            .craft_target(
                &craft_target(vec![craft_stat("+# to maximum Life")], Vec::new()),
                RareOptions::default(),
            )
            .unwrap();
        let mut json = serde_json::to_value(&search.filters).unwrap();
        json.as_object_mut().unwrap().remove("groups");
        let back: TradeFilters = serde_json::from_value(json).unwrap();
        assert!(back.groups.is_empty());
    }

    /// A corrupted unique with rolled lines (synthetic).
    fn corrupted_unique() -> Item {
        item(
            "Item Class: Helmets\nRarity: Unique\nConstricting Command\nRunemastered Viper Cap\n--------\nItem Level: 80\n--------\n+36% to Fire Resistance\n+98 to maximum Life\n--------\nCorrupted",
        )
    }

    #[test]
    fn a_unique_is_searched_by_name_and_base_with_its_rolls_as_minimums() {
        let built = index()
            .build(&corrupted_unique(), RareOptions::default())
            .unwrap();
        let q = &built.body["query"];
        assert_eq!(q["name"], "Constricting Command");
        assert_eq!(q["type"], "Runemastered Viper Cap");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "unique"
        );
        assert_eq!(
            q["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "true"
        );
        let stats = filters(&built);
        assert!(!stats.is_empty());
        for f in stats {
            assert!(f["value"].get("min").is_some(), "{f}");
            assert!(
                f["value"].get("max").is_none(),
                "no maximum for a unique: {f}"
            );
        }
    }

    #[test]
    fn a_clean_unique_is_searched_as_not_corrupted() {
        let it = item(
            "Item Class: Helmets\nRarity: Unique\nConstricting Command\nRunemastered Viper Cap\n--------\nItem Level: 80\n--------\n+98 to maximum Life",
        );
        let search = index().filters(&it, RareOptions::default()).unwrap();
        assert_eq!(search.filters.rarity, TradeRarity::Unique);
        assert!(search.filters.corrupted.enabled && !search.filters.corrupted.value);
        assert_eq!(search.filters.name.as_deref(), Some("Constricting Command"));
        let json = serde_json::to_string(&search.filters).unwrap();
        let back: TradeFilters = serde_json::from_str(&json).unwrap();
        assert_eq!(back, search.filters);
    }
}
