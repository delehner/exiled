//! What kind of thing a copied item is, and what the item view offers for it.
//!
//! F2 is one Ctrl+C and the clipboard: it only ever identifies items (skills on the bar,
//! passive nodes, NPCs and the atlas cannot be copied, and the screen and memory are never
//! read). The kind comes from the `Item Class:` line and the item the parser read; each kind
//! has its own set of actions, so the item view only offers what makes sense for it.

use item_parser::{Item, Rarity};
use serde::{Deserialize, Serialize};

use crate::slot;

/// A copyable kind of item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// Weapons, off-hands, armour, rings, amulets and belts.
    Gear,
    Flask,
    Charm,
    Jewel,
    /// Stackable currency, essences, catalysts and the like.
    Currency,
    Omen,
    Rune,
    SoulCore,
    SkillGem,
    SupportGem,
    Waystone,
    Tablet,
    Relic,
    /// Keys, fragments, coins and other things that open or start content.
    Key,
    Logbook,
    Quest,
    /// Anything else the parser read.
    Unknown,
}

/// What the item view can offer. The view shows only the ones its kind lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HubAction {
    Filters,
    Price,
    Listings,
    Buy,
    Craft,
    /// Put the item in a slot of the character's current gear.
    UseAsCurrent,
    /// Make the item the build's wanted item for a slot (a local override of the PoB one).
    SetBuildTarget,
    UpdateWealth,
    /// Level and quality of a gem.
    GemInfo,
    /// Whether the imported build uses the gem.
    GemInBuild,
    /// Add the gem to the build as a local skill entry.
    AddGemToBuild,
    /// What the item does, from the text the game gave.
    WhatItDoes,
    /// "This is not a copyable item" note; F2 only identifies items.
    NotCopyable,
}

impl ItemKind {
    /// The actions the item view shows for this kind, in order.
    pub fn actions(self) -> &'static [HubAction] {
        use HubAction::*;
        match self {
            Self::Gear => &[
                Filters,
                Price,
                Listings,
                Craft,
                Buy,
                UseAsCurrent,
                SetBuildTarget,
            ],
            Self::Flask | Self::Charm => &[Filters, Price, Listings, Craft, Buy, UseAsCurrent],
            Self::Jewel => &[Filters, Price, Listings, Buy],
            Self::Currency => &[Price, UpdateWealth],
            Self::Omen => &[Price, UpdateWealth, WhatItDoes],
            Self::Rune | Self::SoulCore => &[Price, UpdateWealth, WhatItDoes],
            Self::SkillGem | Self::SupportGem => &[Price, GemInfo, GemInBuild, AddGemToBuild],
            Self::Waystone | Self::Tablet => &[Filters, Price, Listings, Craft, Buy],
            Self::Relic | Self::Key | Self::Logbook => &[Price],
            Self::Quest => &[],
            Self::Unknown => &[NotCopyable],
        }
    }

    /// Whether the kind is stackable currency-like stock (the wealth count applies).
    pub fn is_stock(self) -> bool {
        matches!(
            self,
            Self::Currency | Self::Omen | Self::Rune | Self::SoulCore
        )
    }
}

/// The kind of `item`, and whether it is an uncut gem.
pub fn classify(item: &Item) -> ItemKind {
    let class = item.item_class.as_deref().unwrap_or("");
    let name = item.name.as_deref().unwrap_or("");
    let text = format!("{name} {}", item.base_type).to_lowercase();
    let class_lc = class.to_lowercase();
    if item.rarity == Rarity::QuestItem || class_lc.starts_with("quest") {
        return ItemKind::Quest;
    }
    match class {
        "Life Flasks" | "Mana Flasks" | "Utility Flasks" | "Flasks" => return ItemKind::Flask,
        "Charms" => return ItemKind::Charm,
        "Waystones" => return ItemKind::Waystone,
        "Tablet" | "Tablets" => return ItemKind::Tablet,
        "Omen" | "Omens" => return ItemKind::Omen,
        "Relics" | "Relic" => return ItemKind::Relic,
        "Support Gems" | "Uncut Support Gems" => return ItemKind::SupportGem,
        "Skill Gems" | "Uncut Skill Gems" | "Uncut Spirit Gems" | "Spirit Gems" => {
            return ItemKind::SkillGem;
        }
        "Soul Cores" | "Soul Core" => return ItemKind::SoulCore,
        "Runes" | "Rune" => return ItemKind::Rune,
        "Stackable Currency" => return ItemKind::Currency,
        _ => {}
    }
    if class_lc.contains("logbook") {
        return ItemKind::Logbook;
    }
    if class_lc.contains("jewel") {
        return ItemKind::Jewel;
    }
    if class_lc == "augment" || class_lc == "augments" {
        return if text.contains("soul core") {
            ItemKind::SoulCore
        } else {
            ItemKind::Rune
        };
    }
    if class_lc.contains("key")
        || class_lc.contains("fragment")
        || class_lc.contains("coin")
        || class_lc.contains("ultimatum")
    {
        return ItemKind::Key;
    }
    if !slot::slots_for_item_class(class).is_empty() {
        return ItemKind::Gear;
    }
    if item.rarity == Rarity::Currency {
        return ItemKind::Currency;
    }
    if item.rarity == Rarity::Gem {
        return ItemKind::SkillGem;
    }
    ItemKind::Unknown
}

/// Whether the item is an uncut gem (not yet a skill).
pub fn is_uncut(item: &Item) -> bool {
    item.item_class
        .as_deref()
        .is_some_and(|c| c.starts_with("Uncut"))
}

/// The slots a gear item can be used in: what its class fits, both rings, both weapon sets.
/// Empty for kinds that do not go in a slot.
pub fn use_slots(item: &Item) -> Vec<&'static str> {
    let class = item.item_class.as_deref();
    crate::capture::CAPTURE_SLOTS
        .iter()
        .copied()
        .filter(|s| crate::capture::slot_fits(s, class))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(class: &str, rarity: &str, name: &str, base: Option<&str>) -> Item {
        let mut text = format!("Item Class: {class}\nRarity: {rarity}\n{name}\n");
        if let Some(b) = base {
            text.push_str(&format!("{b}\n"));
        }
        text.push_str("--------\nItem Level: 80\n");
        item_parser::parse(&text).expect("synthetic fixture parses")
    }

    #[test]
    fn every_copyable_kind_is_recognised() {
        use ItemKind::*;
        let cases: &[(&str, &str, &str, Option<&str>, ItemKind)] = &[
            (
                "Crossbows",
                "Rare",
                "Doom Bow",
                Some("Siege Crossbow"),
                Gear,
            ),
            (
                "Body Armours",
                "Unique",
                "Made Up Coat",
                Some("Silk Robe"),
                Gear,
            ),
            ("Rings", "Rare", "Doom Loop", Some("Ruby Ring"), Gear),
            ("Foci", "Rare", "Doom Focus", Some("Twig Focus"), Gear),
            ("Life Flasks", "Magic", "Made Up Life Flask", None, Flask),
            ("Charms", "Rare", "Made Up Charm", Some("Ruby Charm"), Charm),
            ("Jewels", "Rare", "Made Up Jewel", Some("Ruby"), Jewel),
            (
                "Stackable Currency",
                "Currency",
                "Divine Orb",
                None,
                Currency,
            ),
            ("Omen", "Currency", "Made Up Omen", None, Omen),
            ("Augment", "Currency", "Made Up Rune of Testing", None, Rune),
            (
                "Augment",
                "Currency",
                "Made Up Soul Core of Testing",
                None,
                SoulCore,
            ),
            ("Skill Gems", "Gem", "Made Up Skill", None, SkillGem),
            (
                "Uncut Skill Gems",
                "Currency",
                "Uncut Skill Gem (Level 19)",
                None,
                SkillGem,
            ),
            (
                "Uncut Spirit Gems",
                "Currency",
                "Uncut Spirit Gem (Level 5)",
                None,
                SkillGem,
            ),
            ("Support Gems", "Gem", "Made Up Support", None, SupportGem),
            (
                "Uncut Support Gems",
                "Currency",
                "Uncut Support Gem (Level 3)",
                None,
                SupportGem,
            ),
            (
                "Waystones",
                "Rare",
                "Made Up Waystone",
                Some("Waystone (Tier 6)"),
                Waystone,
            ),
            ("Tablet", "Normal", "Made Up Tablet", None, Tablet),
            ("Relics", "Rare", "Made Up Relic", Some("Old Relic"), Relic),
            ("Vault Keys", "Currency", "Made Up Vault Key", None, Key),
            (
                "Pinnacle Keys",
                "Currency",
                "Made Up Pinnacle Key",
                None,
                Key,
            ),
            ("Map Fragments", "Normal", "Made Up Fragment", None, Key),
            ("Trial Coins", "Currency", "Made Up Coin", None, Key),
            (
                "Inscribed Ultimatum",
                "Currency",
                "Inscribed Ultimatum",
                None,
                Key,
            ),
            (
                "Expedition Logbooks",
                "Rare",
                "Made Up Logbook",
                Some("Logbook"),
                Logbook,
            ),
            ("Quest Items", "Quest", "Made Up Quest Item", None, Quest),
            ("Pieces of Cheese", "Normal", "Made Up Thing", None, Unknown),
        ];
        for (class, rarity, name, base, want) in cases {
            let item = parse(class, rarity, name, *base);
            assert_eq!(classify(&item), *want, "{class} / {name}");
        }
    }

    #[test]
    fn real_fixtures_classify() {
        let read = |t: &str| item_parser::parse(t).unwrap();
        use ItemKind::*;
        let cases = [
            (
                include_str!("../../item_parser/tests/fixtures/augment_rune.txt"),
                Rune,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/omen_logbook.txt"),
                Omen,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/gem_skill_max_level.txt"),
                SkillGem,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/uncut_skill_gem.txt"),
                SkillGem,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/pinnacle_key.txt"),
                Key,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/normal_map_fragment.txt"),
                Key,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/currency_divine_orb.txt"),
                Currency,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/normal_tablet.txt"),
                Tablet,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/magic_waystone.txt"),
                Waystone,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/magic_life_flask.txt"),
                Flask,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/unique_charm.txt"),
                Charm,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/rare_jewel_corrupted.txt"),
                Jewel,
            ),
            (
                include_str!("../../item_parser/tests/fixtures/rare_ring_simple.txt"),
                Gear,
            ),
        ];
        for (text, want) in cases {
            assert_eq!(classify(&read(text)), want);
        }
        assert!(is_uncut(&read(include_str!(
            "../../item_parser/tests/fixtures/uncut_skill_gem.txt"
        ))));
        assert!(!is_uncut(&read(include_str!(
            "../../item_parser/tests/fixtures/gem_skill_max_level.txt"
        ))));
    }

    #[test]
    fn each_kind_offers_only_its_own_actions() {
        use HubAction::*;
        use ItemKind::*;
        assert!(Gear.actions().contains(&UseAsCurrent) && Gear.actions().contains(&SetBuildTarget));
        assert!(Gear.actions().contains(&Craft) && Gear.actions().contains(&Listings));
        assert!(
            Flask.actions().contains(&UseAsCurrent) && !Flask.actions().contains(&SetBuildTarget)
        );
        assert_eq!(Currency.actions(), [Price, UpdateWealth]);
        for kind in [SkillGem, SupportGem] {
            assert!(
                kind.actions().contains(&GemInBuild) && kind.actions().contains(&AddGemToBuild)
            );
            assert!(!kind.actions().contains(&Craft) && !kind.actions().contains(&UseAsCurrent));
        }
        for kind in [Waystone, Tablet] {
            assert!(kind.actions().contains(&Craft) && kind.actions().contains(&Price));
            assert!(!kind.actions().contains(&UseAsCurrent));
        }
        for kind in [Rune, SoulCore, Omen] {
            assert!(kind.actions().contains(&WhatItDoes) && !kind.actions().contains(&Craft));
        }
        assert_eq!(Unknown.actions(), [NotCopyable]);
        assert!(Quest.actions().is_empty());
        assert!(!Jewel.actions().contains(&UseAsCurrent));
        // Only gear-like kinds can be used in a slot or become a build target.
        for kind in [
            Currency, Omen, Rune, SoulCore, SkillGem, SupportGem, Waystone, Tablet, Relic, Key,
            Logbook, Quest, Unknown, Jewel,
        ] {
            assert!(!kind.actions().contains(&UseAsCurrent), "{kind:?}");
            assert!(!kind.actions().contains(&SetBuildTarget), "{kind:?}");
        }
    }

    #[test]
    fn slot_choices_follow_the_class() {
        let ring = parse("Rings", "Rare", "Doom Loop", Some("Ruby Ring"));
        assert_eq!(use_slots(&ring), ["Ring 1", "Ring 2"]);
        let bow = parse("Bows", "Rare", "Doom Bow", Some("Short Bow"));
        assert_eq!(use_slots(&bow), ["Weapon 1", "Weapon 1 Swap"]);
        let dagger = parse("Daggers", "Rare", "Doom Edge", Some("Glass Shank"));
        assert_eq!(
            use_slots(&dagger),
            ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"]
        );
        let shield = parse("Shields", "Rare", "Doom Guard", Some("Tower Shield"));
        assert_eq!(use_slots(&shield), ["Weapon 2", "Weapon 2 Swap"]);
        let helm = parse("Helmets", "Rare", "Doom Crown", Some("Iron Hat"));
        assert_eq!(use_slots(&helm), ["Helmet"]);
        assert!(use_slots(&parse("Stackable Currency", "Currency", "Divine Orb", None)).is_empty());
    }
}
