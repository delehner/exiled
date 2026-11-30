//! The build as the other features need it: who the character is and what each slot
//! should hold. Produced from a Path of Building import by the `build` crate
//! (`Build::profile`); read by build cost, upgrades, crafting, the guide and the agent.

use item_parser::{Item, ModKind, Rarity};
use serde::{Deserialize, Serialize};

use crate::slot;

/// An imported build reduced to what the features share. PoB's raw data (tree, gems,
/// config) stays in `build::Build`; the guide reads that directly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildProfile {
    pub class_name: Option<String>,
    pub ascendancy: Option<String>,
    /// Level the build was exported at (PoB's `<Build level>`), not the character's level.
    pub level: Option<u32>,
    pub main_skill: Option<String>,
    /// One target per equipped item of the active item set, in canonical slot order.
    pub slots: Vec<SlotTarget>,
}

impl BuildProfile {
    /// The target for `slot` (a PoB slot name), also when the item fills several slots.
    pub fn slot(&self, slot: &str) -> Option<&SlotTarget> {
        self.slots
            .iter()
            .find(|t| t.slots.iter().any(|s| s == slot))
    }
}

/// What the build asks of one slot: the item PoB has there, as a target.
///
/// Upgrades compare a candidate item against it, crafting turns it into a
/// [`crate::CraftTarget`], and build cost prices it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotTarget {
    /// PoB slot names, canonical first (e.g. `["Weapon 1", "Weapon 1 Swap"]`).
    pub slots: Vec<String>,
    /// Item name, else base type (what the UI shows).
    pub name: String,
    /// `Item Class:` when known (from the item, else from the slot).
    pub item_class: Option<String>,
    pub base_type: Option<String>,
    /// Rarity of the PoB item. A unique target is bought, never crafted.
    pub rarity: Option<String>,
    /// Unique name, for uniques (priced by poe2scout).
    pub unique_name: Option<String>,
    /// The stats the build wants, from the PoB item's mod lines.
    pub stats: Vec<StatTarget>,
}

impl SlotTarget {
    /// The target for an equipped PoB item: every implicit, explicit, rune and enchant
    /// line with a template becomes a [`StatTarget`] whose minimum is the line's first
    /// value (the item as PoB has it). Lines without a number keep `min: None`.
    pub fn from_item(slots: Vec<String>, item: &Item) -> Self {
        let item_class = item.item_class.clone().or_else(|| {
            slots
                .first()
                .and_then(|s| slot::item_class_for_slot(s))
                .map(str::to_string)
        });
        let unique = item.rarity == Rarity::Unique;
        let stats = item
            .modifiers
            .iter()
            .flat_map(|m| m.lines.iter().map(move |l| (m.kind, l)))
            .filter(|(_, line)| !line.template.is_empty())
            .map(|(kind, line)| StatTarget {
                template: line.template.clone(),
                min: line.values.first().map(|r| r.value),
                kind: mod_kind_name(kind).to_string(),
                weight: 1.0,
            })
            .collect();
        Self {
            slots,
            name: item.name.clone().unwrap_or_else(|| item.base_type.clone()),
            item_class,
            base_type: Some(item.base_type.clone()),
            rarity: Some(rarity_name(item.rarity).to_string()),
            unique_name: if unique { item.name.clone() } else { None },
            stats,
        }
    }

    /// The canonical slot (the first one).
    pub fn slot(&self) -> Option<&str> {
        self.slots.first().map(String::as_str)
    }

    pub fn is_unique(&self) -> bool {
        self.unique_name.is_some()
    }
}

/// One stat the build wants in a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatTarget {
    /// The mod line with each number as `#` (`item_parser::ModLine::template`), e.g.
    /// "+#% to Fire Resistance": the key every feature matches stats by.
    pub template: String,
    /// Minimum wanted value (first number of the line); `None` for lines without a number.
    pub min: Option<f64>,
    /// "implicit", "prefix", "suffix", "explicit", "rune", "enchant" or "unique".
    pub kind: String,
    /// Relative importance for comparisons and ranking; 1.0 until the upgrades feature
    /// derives weights (e.g. from PoB's stat sort or the build's main skill).
    pub weight: f64,
}

fn mod_kind_name(kind: ModKind) -> &'static str {
    match kind {
        ModKind::Implicit => "implicit",
        ModKind::Prefix => "prefix",
        ModKind::Suffix => "suffix",
        ModKind::Unique => "unique",
        ModKind::Explicit => "explicit",
        ModKind::Rune => "rune",
        ModKind::Enchant => "enchant",
    }
}

fn rarity_name(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Normal => "normal",
        Rarity::Magic => "magic",
        Rarity::Rare => "rare",
        Rarity::Unique => "unique",
        Rarity::Currency => "currency",
        Rarity::Gem => "gem",
        Rarity::QuestItem => "quest_item",
        Rarity::Other => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RARE_BOOTS: &str = "\
Item Class: Boots
Rarity: Rare
Storm Track
Sandsworn Sandals
--------
Item Level: 80
--------
+32% to Fire Resistance
30% increased Movement Speed
+85 to maximum Life
";

    #[test]
    fn rare_item_becomes_a_target_with_minimums() {
        let item = item_parser::parse(RARE_BOOTS).unwrap();
        let target = SlotTarget::from_item(vec!["Boots".into()], &item);
        assert_eq!(target.slot(), Some("Boots"));
        assert_eq!(target.name, "Storm Track");
        assert_eq!(target.item_class.as_deref(), Some("Boots"));
        assert!(!target.is_unique());
        let fire = target
            .stats
            .iter()
            .find(|s| s.template == "+#% to Fire Resistance")
            .unwrap();
        assert_eq!(fire.min, Some(32.0));
        assert_eq!(target.stats.len(), 3);
    }

    #[test]
    fn item_class_falls_back_to_the_slot() {
        let mut item = item_parser::parse(RARE_BOOTS).unwrap();
        item.item_class = None;
        let target = SlotTarget::from_item(vec!["Boots".into()], &item);
        assert_eq!(target.item_class.as_deref(), Some("Boots"));
    }

    #[test]
    fn profile_finds_a_target_by_any_of_its_slots() {
        let item = item_parser::parse(RARE_BOOTS).unwrap();
        let profile = BuildProfile {
            slots: vec![SlotTarget::from_item(
                vec!["Weapon 1".into(), "Weapon 1 Swap".into()],
                &item,
            )],
            ..BuildProfile::default()
        };
        assert!(profile.slot("Weapon 1 Swap").is_some());
        assert!(profile.slot("Helmet").is_none());
    }
}
