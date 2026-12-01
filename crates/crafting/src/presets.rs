//! Presets for broadened craft targets: groups of mods that usually serve the same purpose
//! ("any elemental resistance"), found in the mod pool by their tags and stat ids, never
//! from a list of mod names. A preset lists exactly the mods of the pool it includes, per
//! base and item level; the player can untick members.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::data::ModKind;
use crate::domain::EnginePlanner;
use crate::strategies::rollable;

/// A preset on one base: the pool lines (`PoolMod::template`) it includes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Preset {
    /// Stable id, the key of the UI's name for it (`craft.preset.<id>`).
    pub id: &'static str,
    pub members: Vec<String>,
}

/// What a mod group is made of, for the rules.
struct Facts {
    tags: BTreeSet<String>,
    stats: BTreeSet<String>,
}

impl Facts {
    fn tag(&self, t: &str) -> bool {
        self.tags.contains(t)
    }

    fn stat(&self, f: impl Fn(&str) -> bool) -> bool {
        self.stats.iter().any(|s| f(s))
    }

    /// Adds flat damage ("Adds # to # Fire Damage"): the stat ids say "added" and "damage".
    fn flat_damage(&self) -> bool {
        self.stat(|s| s.contains("minimum") && s.contains("added") && s.ends_with("_damage"))
    }

    /// A percentage increase of some damage.
    fn damage_percent(&self) -> bool {
        self.stat(|s| s.ends_with("damage_+%") || s.contains("damage_with_") && s.ends_with("_+%"))
    }
}

type Rule = fn(&Facts) -> bool;

/// The presets, in the order the UI lists them. Each is a rule over tags and stat ids.
const RULES: &[(&str, Rule)] = &[
    ("elemental_resistance", |f| f.tag("elemental_resistance")),
    ("resistance", |f| f.tag("resistance")),
    ("attribute", |f| f.tag("attribute")),
    ("flat_elemental_damage", |f| {
        f.flat_damage() && f.tag("elemental")
    }),
    ("flat_damage", |f| f.flat_damage()),
    ("skill_levels", |f| {
        f.stat(|s| s.ends_with("skill_gem_level_+"))
    }),
    ("elemental_damage_percent", |f| {
        f.tag("elemental_damage") && !f.flat_damage() && f.damage_percent()
    }),
    ("damage_percent", |f| f.damage_percent() && !f.flat_damage()),
    ("life_and_energy_shield", |f| {
        f.stat(|s| s == "base_maximum_life" || s == "base_maximum_energy_shield")
    }),
    ("defences", |f| f.tag("defences")),
    ("critical", |f| f.tag("critical")),
];

impl EnginePlanner {
    /// The presets with at least two mods on `base` at `item_level` (by name), each with
    /// the pool lines it includes.
    pub fn presets(
        &self,
        base: &str,
        item_level: u32,
        effects: &[::domain::ItemEffect],
    ) -> Option<Vec<Preset>> {
        // The item's runes change what its base rolls.
        let pool = self.mod_pool(base, item_level, effects)?;
        let probe = ::domain::CraftTarget {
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
        // Facts per first mod group, over every regular single-line mod the base rolls.
        let mut facts: BTreeMap<&str, Facts> = BTreeMap::new();
        for d in &engine.data().mods {
            if d.text.contains('\n')
                || !rollable(d, tags, crate::custom::MAX_ITEM_LEVEL, ModKind::Regular)
            {
                continue;
            }
            let Some(g) = d.groups.first() else { continue };
            let f = facts.entry(g).or_insert_with(|| Facts {
                tags: BTreeSet::new(),
                stats: BTreeSet::new(),
            });
            f.tags.extend(d.tags.iter().cloned());
            f.stats.extend(d.stats.iter().map(|s| s.id.clone()));
        }
        let out = RULES
            .iter()
            .filter_map(|(id, rule)| {
                let members: Vec<String> = pool
                    .iter()
                    .filter(|m| !m.desecrated)
                    .filter(|m| facts.get(m.group.as_str()).is_some_and(rule))
                    .map(|m| m.template.clone())
                    .collect();
                (members.len() >= 2).then_some(Preset { id, members })
            })
            .collect();
        Some(out)
    }
}
