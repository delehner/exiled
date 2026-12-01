//! Custom craft targets: the bases and mods the crafting data knows, and the checks that a
//! target a player builds by hand can be crafted at all (affix caps, mod groups that exclude
//! each other, tiers the item level allows). The planner still maps and plans it as any
//! other target.

use std::collections::{BTreeMap, BTreeSet};

use ::domain::{CraftIssue, CraftTarget, ItemEffect, StatOrigin};
use serde::Serialize;

use crate::data::{Affix, ModDef, ModKind, Rarity};
use crate::domain::EnginePlanner;
use crate::engine::Engine;
use crate::from_parsed::normalize;
use crate::strategies::{Tiers, rollable};
use crate::target::Requirement;

/// Highest item level of a base.
pub const MAX_ITEM_LEVEL: u32 = 100;
/// Most mods a custom target may list (a rare holds at most a handful: this only bounds
/// what a caller can send).
pub const MAX_STATS: usize = 16;
/// Longest text (base type, mod line) a custom target may carry.
pub const MAX_TEXT: usize = 200;
/// Most members one broadened group may list.
pub const MAX_MEMBERS: usize = 64;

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
    /// The mod families a rune can let roll on an item ("Can roll <family> modifiers"), read
    /// from the data. The data doesn't say which item class each rune goes in.
    pub families: Vec<String>,
}

/// A mod group a base can roll at an item level, as one line the player can ask for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PoolMod {
    /// The mod's text with `#` for numbers, what a target stat is matched by.
    pub template: String,
    pub group: String,
    /// Every group of the mod: two mods sharing any of them exclude each other.
    pub groups: Vec<String>,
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
    ItemLevel {
        min: u32,
        max: u32,
    },
    NoStats,
    TooMany {
        affix: Affix,
        max: u32,
        have: u32,
    },
    SameGroup {
        a: String,
        b: String,
    },
    NotInPool {
        template: String,
    },
    TierUnreachable {
        template: String,
        best: u32,
    },
    TooManyOrigin {
        origin: String,
        max: u32,
    },
    TooManyStats {
        max: u32,
    },
    TooLong {
        max: u32,
    },
    /// A broadened group asks for more mods than its members have mod groups to give.
    GroupTooFew {
        count: u32,
        available: u32,
    },
    /// A group's count is 0 or above `max`.
    GroupCount {
        count: u32,
        max: u32,
    },
    /// The target's slots can't all be filled by different mods: `slots` slots, `mods` fillable.
    GroupsShortage {
        slots: u32,
        mods: u32,
    },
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
            families: self.engine().influence_families(),
        }
    }

    /// The mod groups `base` can roll at `item_level`, one line each (hybrids and mods only
    /// an essence gives are not listed), by name.
    pub fn mod_pool(
        &self,
        base: &str,
        item_level: u32,
        effects: &[ItemEffect],
    ) -> Option<Vec<PoolMod>> {
        let probe = CraftTarget {
            slot: None,
            item_class: None,
            base_type: Some(base.to_string()),
            min_item_level: None,
            stats: Vec::new(),
            groups: Vec::new(),
            notes: Vec::new(),
            effects: effects.to_vec(),
        };
        let (effective, _) = self.with_effects(&probe).ok()?;
        let engine = effective.as_ref().unwrap_or(self).engine();
        let b = engine.data().bases.iter().find(|b| b.name == base)?;
        let tags = engine.base_tags(&b.id).ok()?;
        let tiers = engine.base_tiers(&b.id).ok()?;
        Some(pool(engine, tags, &tiers, item_level))
    }

    /// What is wrong with a custom target, empty when it can be planned.
    pub fn validate_custom(&self, target: &CraftTarget) -> Vec<CustomIssue> {
        // The item's runes change its caps and its pool.
        let effective = self.with_effects(target).ok().and_then(|(p, _)| p);
        let engine = effective.as_ref().unwrap_or(self).engine();
        if target.stats.len() + target.groups.len() > MAX_STATS
            || target.groups.iter().any(|g| g.members.len() > MAX_MEMBERS)
        {
            return vec![CustomIssue::TooManyStats {
                max: MAX_STATS as u32,
            }];
        }
        if target
            .base_type
            .as_deref()
            .is_some_and(|b| b.len() > MAX_TEXT)
            || target.stats.iter().any(|s| s.template.len() > MAX_TEXT)
            || target
                .groups
                .iter()
                .flat_map(|g| g.members.iter())
                .any(|s| s.template.len() > MAX_TEXT)
        {
            return vec![CustomIssue::TooLong {
                max: MAX_TEXT as u32,
            }];
        }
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
        if target.stats.is_empty() && target.groups.is_empty() {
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
        let mut seen: Vec<(&str, &[String])> = Vec::new();
        let mut found_singles: Vec<&PoolMod> = Vec::new();
        for stat in &target.stats {
            let want = normalize(&stat.template);
            let desecrated = stat.origin == StatOrigin::Desecrated;
            // A desecrated mod must be one only desecration gives; a regular line must roll.
            let found = pool
                .iter()
                .find(|m| normalize(&m.template) == want && m.desecrated == desecrated);
            let Some(m) = found else {
                issues.push(CustomIssue::NotInPool {
                    template: stat.template.clone(),
                });
                continue;
            };
            if let Some((other, _)) = seen
                .iter()
                .find(|(_, g)| g.iter().any(|x| m.groups.contains(x)))
            {
                issues.push(CustomIssue::SameGroup {
                    a: (*other).to_string(),
                    b: stat.template.clone(),
                });
                continue;
            }
            seen.push((&stat.template, &m.groups));
            found_singles.push(m);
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
        // Slots of the target as mod-group options, for the Hall check below.
        let mut slots: Vec<Requirement> = Vec::new();
        for m in &found_singles {
            slots.push(Requirement::group(m.group.clone()));
        }
        let mut group_reqs: Vec<(usize, usize)> = Vec::new();
        for (gi, group) in target.groups.iter().enumerate() {
            if group.members.is_empty() {
                issues.push(CustomIssue::NoStats);
                continue;
            }
            if group.count == 0 || group.count > crate::domain::MAX_GROUP_COUNT {
                issues.push(CustomIssue::GroupCount {
                    count: group.count,
                    max: crate::domain::MAX_GROUP_COUNT,
                });
                continue;
            }
            // Members the base can't roll are left out, as the planner does.
            let found: Vec<&PoolMod> = group
                .members
                .iter()
                .filter_map(|member| {
                    let want = normalize(&member.template);
                    let desecrated = member.origin == StatOrigin::Desecrated;
                    pool.iter()
                        .find(|m| normalize(&m.template) == want && m.desecrated == desecrated)
                })
                .collect();
            let distinct: BTreeSet<&str> = found.iter().map(|m| m.group.as_str()).collect();
            let count = group.count;
            if count as usize > distinct.len() {
                issues.push(CustomIssue::GroupTooFew {
                    count,
                    available: distinct.len() as u32,
                });
                continue;
            }
            let alts: Vec<crate::target::Alternative> = distinct
                .iter()
                .map(|g| crate::target::Alternative {
                    group: (*g).to_string(),
                    max_tier: None,
                    stat: None,
                    min_value: None,
                })
                .collect();
            if let Some(slot) = Requirement::any_of(alts, None) {
                for _ in 0..count {
                    group_reqs.push((slots.len(), gi));
                    slots.push(slot.clone());
                }
            }
            // The slots take affixes of one side only when every member is on it.
            let sides: BTreeSet<Affix> = found.iter().map(|m| m.affix).collect();
            if let (1, Some(side)) = (sides.len(), sides.iter().next()) {
                *counts.entry(*side).or_default() += count;
            }
        }
        if issues.is_empty()
            && !group_reqs.is_empty()
            && let Some(CraftIssue::GroupsShortage { slots, mods, .. }) =
                crate::domain::shortage(&slots, &group_reqs, &[])
        {
            issues.push(CustomIssue::GroupsShortage { slots, mods });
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

/// (text, affix, worst tier, best tier at the item level, every group) of one mod group.
type Acc = (String, Affix, u32, u32, BTreeSet<String>);

fn pool(engine: &Engine, tags: &[String], tiers: &Tiers, item_level: u32) -> Vec<PoolMod> {
    let tier = |d: &ModDef| tiers.get(&d.id).copied().unwrap_or(d.tier);
    // (group, desecrated) -> (text, affix, worst tier, best tier at the item level)
    let mut groups: BTreeMap<(String, bool), Acc> = BTreeMap::new();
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
            BTreeSet::new(),
        ));
        e.4.extend(d.groups.iter().cloned());
        e.2 = e.2.max(tier(d));
        if rollable(d, tags, item_level, d.kind) {
            e.3 = e.3.min(tier(d));
        }
    }
    let mut out: Vec<PoolMod> = groups
        .into_iter()
        .filter(|(_, (_, _, _, best, _))| *best != u32::MAX)
        .map(
            |((group, desecrated), (template, affix, tiers, best_tier, all))| PoolMod {
                template,
                group,
                groups: all.into_iter().collect(),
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
