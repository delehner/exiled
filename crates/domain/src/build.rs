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
    /// The profile as the AI provider may see it. A header that came from the game log
    /// (a build made of captured gear alone: class and level the log or the player gave)
    /// is level and class progress data: without the `ProgressPermit` it is dropped.
    /// A header from an imported build is the player's own export and stays.
    pub fn for_provider(mut self, header_from_log: bool, permit: bool) -> Self {
        if header_from_log && !permit {
            self.class_name = None;
            self.ascendancy = None;
            self.level = None;
        }
        self
    }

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
    /// Item level of the PoB item, when it has one (crafting starts from a base of this
    /// level).
    #[serde(default)]
    pub item_level: Option<u32>,
    /// The PoB item is corrupted (a crafted copy never is).
    #[serde(default)]
    pub corrupted: bool,
    /// What its runes, enchants and implicits do to what the item can hold (more affixes,
    /// mod families that roll on it): fixed on the item, so a crafted copy has them too.
    #[serde(default)]
    pub effects: Vec<ItemEffect>,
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
            .enumerate()
            .flat_map(|(i, m)| m.lines.iter().map(move |l| (i, m, l)))
            .filter(|(_, _, line)| !line.template.is_empty())
            .map(|(i, m, line)| StatTarget {
                template: line.template.clone(),
                min: line.values.first().map(|r| r.value),
                values: line.values.iter().map(|r| r.value).collect(),
                max_tier: m.tier,
                kind: StatKind::from(m.kind),
                origin: StatOrigin::of(m),
                weight: 1.0,
                // The lines of one modifier share its position on the item. Only advanced text
                // says where a modifier ends; simple text (and PoB) leave it to the planner.
                hybrid: item.advanced.then_some(i as u32),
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
            item_level: item.item_level,
            corrupted: item.corrupted,
            effects: ItemEffect::of_item(item),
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

/// A side of the item an affix cap is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AffixSide {
    Prefix,
    Suffix,
}

/// What a rune, soul core, enchant or implicit does to what the item can hold. The effect is
/// fixed on the item: crafting keeps it and no currency removes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemEffect {
    /// "+1 Suffix Modifier allowed": the cap of that side changes by `delta` (negative for
    /// "-1 Suffix Modifier allowed").
    AffixAllowed { side: AffixSide, delta: i32 },
    /// "Can roll Marksman modifiers": the mods of that family roll on the item.
    CanRoll { family: String },
}

impl ItemEffect {
    /// The effect of a mod line as the game words it, `None` for any other line.
    pub fn parse(line: &str) -> Option<Self> {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if let Some(family) = lower
            .strip_prefix("can roll ")
            .and_then(|r| r.strip_suffix(" modifiers"))
        {
            let start = "can roll ".len();
            let family = line[start..start + family.len()].trim();
            return (!family.is_empty()).then(|| Self::CanRoll {
                family: family.to_string(),
            });
        }
        let mut words = lower.split_whitespace();
        let delta: i32 = words.next()?.trim_start_matches('+').parse().ok()?;
        let side = match words.next()? {
            "prefix" => AffixSide::Prefix,
            "suffix" => AffixSide::Suffix,
            _ => return None,
        };
        let rest: Vec<&str> = words.collect();
        matches!(rest[..], ["modifier", "allowed"] | ["modifiers", "allowed"])
            .then_some(Self::AffixAllowed { side, delta })
    }

    /// The effects of an item's runes, enchants and implicits, in the order of the text.
    pub fn of_item(item: &Item) -> Vec<Self> {
        item.modifiers
            .iter()
            .filter(|m| matches!(m.kind, ModKind::Rune | ModKind::Enchant | ModKind::Implicit))
            .flat_map(|m| m.lines.iter())
            .filter_map(|l| Self::parse(&l.text))
            .collect()
    }
}

/// One stat the build wants in a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatTarget {
    /// The mod line with each number as `#` (`item_parser::ModLine::template`), e.g.
    /// "+#% to Fire Resistance": the key every feature matches stats by.
    pub template: String,
    /// Minimum wanted value (first number of the line, the exact PoB roll); `None` for
    /// lines without a number.
    pub min: Option<f64>,
    /// Worst acceptable mod tier (1 = best), when the item text shows tiers (advanced
    /// Ctrl+Alt+C text; PoB exports usually don't). Crafting prefers it over `min`, which
    /// is usually too strict to craft for (see [`crate::CraftTarget::from_slot`]).
    pub max_tier: Option<u32>,
    pub kind: StatKind,
    /// Every number on the line, in order (`min` is the first): both ends of "Adds 9 to
    /// 313 Lightning Damage". Crafting maps a roll to its tier with all of them. Empty when
    /// unknown.
    #[serde(default)]
    pub values: Vec<f64>,
    /// How the line got on the item: crafting plans a fractured or desecrated mod in its
    /// own way and never targets a crafted one.
    #[serde(default)]
    pub origin: StatOrigin,
    /// Relative importance for comparisons and ranking; 1.0 until the upgrades feature
    /// derives weights (e.g. from PoB's stat sort or the build's main skill).
    pub weight: f64,
    /// The modifier the line belongs to, when the item text says so (advanced text, with a
    /// header per modifier): the lines of one modifier share the number, which is its position
    /// on the source item. A hybrid ("#% increased Evasion Rating" and "+# to maximum Life" are
    /// one mod) is several lines with one number: crafting plans it as one mod (one affix, one
    /// tier) and the view shows one row. `None` when the text doesn't say (simple text, PoB):
    /// the planner then groups adjacent lines that only a hybrid of the data explains.
    #[serde(default)]
    pub hybrid: Option<u32>,
}

/// Where a stat line sits on the item (mirrors `item_parser::ModKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatKind {
    Implicit,
    Prefix,
    Suffix,
    /// Explicit line whose affix type is unknown (simple text, PoB exports).
    Explicit,
    Rune,
    Enchant,
    Unique,
}

impl StatKind {
    /// Lines a craft rolls (prefixes, suffixes and explicit lines of unknown affix).
    pub fn is_craftable(self) -> bool {
        matches!(
            self,
            StatKind::Prefix | StatKind::Suffix | StatKind::Explicit
        )
    }
}

/// How a stat line got on the item (`item_parser::Modifier` flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatOrigin {
    /// Rolled by currency (or a line without a marker).
    #[default]
    Rolled,
    /// Fractured: locked on the item; a craft starts from a base that already has it.
    Fractured,
    /// Added by desecration (bones), revealed at the Well of Souls.
    Desecrated,
    /// Marked crafted (PoB marks essence and alloy mods so): planned through the essence
    /// that gives it when the crafting data has one.
    Crafted,
}

impl StatOrigin {
    pub fn of(m: &item_parser::Modifier) -> Self {
        if m.fractured {
            StatOrigin::Fractured
        } else if m.desecrated {
            StatOrigin::Desecrated
        } else if m.crafted {
            StatOrigin::Crafted
        } else {
            StatOrigin::Rolled
        }
    }
}

impl From<ModKind> for StatKind {
    fn from(kind: ModKind) -> Self {
        match kind {
            ModKind::Implicit => StatKind::Implicit,
            ModKind::Prefix => StatKind::Prefix,
            ModKind::Suffix => StatKind::Suffix,
            ModKind::Unique => StatKind::Unique,
            ModKind::Explicit => StatKind::Explicit,
            ModKind::Rune => StatKind::Rune,
            ModKind::Enchant => StatKind::Enchant,
        }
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
    fn rune_effects_are_read_from_the_lines() {
        assert_eq!(
            ItemEffect::parse("+1 Suffix Modifier allowed"),
            Some(ItemEffect::AffixAllowed {
                side: AffixSide::Suffix,
                delta: 1
            })
        );
        assert_eq!(
            ItemEffect::parse("-1 Suffix Modifier allowed"),
            Some(ItemEffect::AffixAllowed {
                side: AffixSide::Suffix,
                delta: -1
            })
        );
        assert_eq!(
            ItemEffect::parse("+2 Prefix Modifiers allowed"),
            Some(ItemEffect::AffixAllowed {
                side: AffixSide::Prefix,
                delta: 2
            })
        );
        assert_eq!(
            ItemEffect::parse("Can roll Marksman modifiers"),
            Some(ItemEffect::CanRoll {
                family: "Marksman".into()
            })
        );
        assert_eq!(ItemEffect::parse("+40% to Fire Resistance"), None);
        assert_eq!(ItemEffect::parse("Can roll modifiers"), None);
        assert_eq!(ItemEffect::parse("+1 Gem Modifier allowed"), None);
    }

    #[test]
    fn effects_come_from_runes_in_advanced_and_simple_text() {
        let advanced = "Item Class: Gloves\nRarity: Rare\nBlood Talons\nStalking Bracers\n--------\nItem Level: 81\n--------\n+1 Suffix Modifier allowed (rune)\nCan roll Marksman modifiers (rune)\n--------\n{ Prefix Modifier \"Stag's\" (Tier: 1) - Life }\n+47(42-49) to maximum Life\n";
        let simple = "Item Class: Gloves\nRarity: Rare\nBlood Talons\nStalking Bracers\n--------\nItem Level: 81\n--------\n+1 Suffix Modifier allowed (rune)\nCan roll Marksman modifiers (rune)\n--------\n+47 to maximum Life\n";
        for text in [advanced, simple] {
            let item = item_parser::parse(text).unwrap();
            let target = SlotTarget::from_item(vec![], &item);
            assert_eq!(target.effects.len(), 2, "{text}");
            assert!(matches!(
                target.effects[1],
                ItemEffect::CanRoll { ref family } if family == "Marksman"
            ));
        }
        // Without runes: nothing, and an old saved target without the field still reads.
        let item = item_parser::parse(RARE_BOOTS).unwrap();
        assert!(SlotTarget::from_item(vec![], &item).effects.is_empty());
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

    #[test]
    fn a_header_from_the_log_reaches_the_provider_only_with_the_permit() {
        let profile = BuildProfile {
            class_name: Some("Witch".into()),
            ascendancy: Some("Infernalist".into()),
            level: Some(90),
            main_skill: Some("Fireball".into()),
            slots: Vec::new(),
        };
        let none = profile.clone().for_provider(true, false);
        assert_eq!(
            (none.class_name, none.ascendancy, none.level),
            (None, None, None)
        );
        assert_eq!(none.main_skill.as_deref(), Some("Fireball"));
        assert_eq!(profile.clone().for_provider(true, true), profile);
        assert_eq!(profile.clone().for_provider(false, false), profile);
    }
}
