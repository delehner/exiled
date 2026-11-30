//! Custom craft targets: the bases and mods the crafting data knows, and the checks that a
//! target a player builds by hand can be crafted at all (affix caps, mod groups that exclude
//! each other, tiers the item level allows). The planner still maps and plans it as any
//! other target.

use std::collections::{BTreeMap, BTreeSet};

use ::domain::{CraftTarget, StatOrigin};
use serde::Serialize;

use crate::data::{Affix, ModDef, ModKind, Rarity};
use crate::domain::EnginePlanner;
use crate::engine::Engine;
use crate::from_parsed::normalize;
use crate::strategies::{Tiers, rollable};

/// Highest item level of a base.
pub const MAX_ITEM_LEVEL: u32 = 100;

/// A base type the data has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatalogBase {
    pub name: String,
    pub class: String,
}

/// Item classes and base types to pick from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Catalog {
    pub classes: Vec<String>,
    pub bases: Vec<CatalogBase>,
}

/// A mod group a base can roll at an item level, as one line the player can ask for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PoolMod {
    /// The mod's text with `#` for numbers, what a target stat is matched by.
    pub template: String,
    pub group: String,
    pub affix: Affix,
    /// Tiers of the group on this base (T1 is the best): the selector goes up to this.
    pub tiers: u32,
    /// The best tier the item level allows.
    pub best_tier: u32,
    /// Only desecration gives it.
    pub desecrated: bool,
}

/// Why a custom target can't be crafted, as codes for the overlay's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CustomIssue {
    UnknownBase,
    ItemLevel { min: u32, max: u32 },
    NoStats,
    TooMany { affix: Affix, max: u32, have: u32 },
    SameGroup { a: String, b: String },
    NotInPool { template: String },
    TierUnreachable { template: String, best: u32 },
    TooManyOrigin { origin: String, max: u32 },
}

impl EnginePlanner {
    /// The classes and base types of the data, by name.
    pub fn catalog(&self) -> Catalog {
        let data = self.engine().data();
        let name_of = |id: &str| {
            data.classes
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.name.clone())
        };
        let mut bases: Vec<CatalogBase> = data
            .bases
            .iter()
            .filter_map(|b| {
                Some(CatalogBase {
                    name: b.name.clone(),
                    class: name_of(&b.class)?,
                })
            })
            .collect();
        bases.sort_by(|a, b| (&a.class, &a.name).cmp(&(&b.class, &b.name)));
        let classes: BTreeSet<String> = bases.iter().map(|b| b.class.clone()).collect();
        Catalog {
            classes: classes.into_iter().collect(),
            bases,
        }
    }

    /// The mod groups `base` can roll at `item_level`, one line each (hybrids and mods only
    /// an essence gives are not listed), by name.
    pub fn mod_pool(&self, base: &str, item_level: u32) -> Option<Vec<PoolMod>> {
        let engine = self.engine();
        let b = engine.data().bases.iter().find(|b| b.name == base)?;
        let tags = engine.base_tags(&b.id).ok()?;
        let tiers = engine.base_tiers(&b.id).ok()?;
        Some(pool(engine, tags, &tiers, item_level))
    }

    /// What is wrong with a custom target, empty when it can be planned.
    pub fn validate_custom(&self, target: &CraftTarget) -> Vec<CustomIssue> {
        let engine = self.engine();
        let mut issues = Vec::new();
        let base = target
            .base_type
            .as_deref()
            .and_then(|n| engine.data().bases.iter().find(|b| b.name == n));
        let Some(base) = base else {
            return vec![CustomIssue::UnknownBase];
        };
        let level = target.min_item_level.unwrap_or(MAX_ITEM_LEVEL);
        if !(1..=MAX_ITEM_LEVEL).contains(&level) {
            issues.push(CustomIssue::ItemLevel {
                min: 1,
                max: MAX_ITEM_LEVEL,
            });
        }
        if target.stats.is_empty() {
            issues.push(CustomIssue::NoStats);
            return issues;
        }
        let (Ok(tags), Ok(tiers), Ok(caps)) = (
            engine.base_tags(&base.id),
            engine.base_tiers(&base.id),
            engine.caps(&base.id),
        ) else {
            return vec![CustomIssue::UnknownBase];
        };
        let pool = pool(engine, tags, &tiers, level.clamp(1, MAX_ITEM_LEVEL));
        let mut counts: BTreeMap<Affix, u32> = BTreeMap::new();
        let mut seen: Vec<(&str, &str)> = Vec::new();
        for stat in &target.stats {
            let want = normalize(&stat.template);
            let desecrated = stat.origin == StatOrigin::Desecrated;
            let found = pool
                .iter()
                .find(|m| normalize(&m.template) == want && m.desecrated == desecrated)
                .or_else(|| {
                    pool.iter()
                        .find(|m| normalize(&m.template) == want && !m.desecrated)
                });
            let Some(m) = found else {
                issues.push(CustomIssue::NotInPool {
                    template: stat.template.clone(),
                });
                continue;
            };
            if let Some((other, _)) = seen.iter().find(|(_, g)| *g == m.group) {
                issues.push(CustomIssue::SameGroup {
                    a: (*other).to_string(),
                    b: stat.template.clone(),
                });
                continue;
            }
            seen.push((&stat.template, &m.group));
            *counts.entry(m.affix).or_default() += 1;
            if let Some(t) = stat.max_tier
                && t < m.best_tier
            {
                issues.push(CustomIssue::TierUnreachable {
                    template: stat.template.clone(),
                    best: m.best_tier,
                });
            }
        }
        let rare = caps.get(Rarity::Rare);
        for affix in [Affix::Prefix, Affix::Suffix] {
            let have = counts.get(&affix).copied().unwrap_or(0);
            if have > rare.of(affix) {
                issues.push(CustomIssue::TooMany {
                    affix,
                    max: rare.of(affix),
                    have,
                });
            }
        }
        let fractured = target
            .stats
            .iter()
            .filter(|s| s.origin == StatOrigin::Fractured)
            .count() as u32;
        if fractured > 1 {
            issues.push(CustomIssue::TooManyOrigin {
                origin: "fractured".into(),
                max: 1,
            });
        }
        let desecrated = target
            .stats
            .iter()
            .filter(|s| s.origin == StatOrigin::Desecrated)
            .count() as u32;
        let max = engine
            .data()
            .limits
            .of(ModKind::Desecrated)
            .unwrap_or(1)
            .max(1);
        if desecrated > max {
            issues.push(CustomIssue::TooManyOrigin {
                origin: "desecrated".into(),
                max,
            });
        }
        issues
    }
}

fn pool(engine: &Engine, tags: &[String], tiers: &Tiers, item_level: u32) -> Vec<PoolMod> {
    let tier = |d: &ModDef| tiers.get(&d.id).copied().unwrap_or(d.tier);
    // (group, desecrated) -> (text, affix, worst tier, best tier at the item level)
    let mut groups: BTreeMap<(String, bool), (String, Affix, u32, u32)> = BTreeMap::new();
    for d in &engine.data().mods {
        let desecrated = match d.kind {
            ModKind::Regular => false,
            ModKind::Desecrated => true,
            ModKind::Crafted => continue,
        };
        if d.text.contains('\n') || !rollable(d, tags, MAX_ITEM_LEVEL, d.kind) {
            continue;
        }
        let Some(group) = d.groups.first() else {
            continue;
        };
        let e = groups.entry((group.clone(), desecrated)).or_insert((
            d.text.clone(),
            d.affix,
            0,
            u32::MAX,
        ));
        e.2 = e.2.max(tier(d));
        if rollable(d, tags, item_level, d.kind) {
            e.3 = e.3.min(tier(d));
        }
    }
    let mut out: Vec<PoolMod> = groups
        .into_iter()
        .filter(|(_, (_, _, _, best))| *best != u32::MAX)
        .map(
            |((group, desecrated), (template, affix, tiers, best_tier))| PoolMod {
                template,
                group,
                affix,
                tiers,
                best_tier,
                desecrated,
            },
        )
        .collect();
    out.sort_by(|a, b| (a.affix, &a.template).cmp(&(b.affix, &b.template)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_codes_are_snake_case() {
        let json = serde_json::to_value(CustomIssue::TooMany {
            affix: Affix::Prefix,
            max: 3,
            have: 4,
        })
        .unwrap();
        assert_eq!(json["code"], "too_many");
        assert_eq!(json["affix"], "prefix");
    }
}
