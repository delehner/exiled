//! The item class names of the PoE 2 1.0 client: the only values a generated filter may
//! write after `Class ==`. The game may refuse a whole filter over a class it does not know.
//!
//! Names only (no game art), copied from the `Name` column of the client's `ItemClasses`
//! table, patch 1.0.0.2.3 (GGG's patch CDN, exported 2026-12-11 with the pinned
//! `pathofexile-dat` of `xtask/dat`). 1.0 has no "Shields" class: it split it into
//! "Tower Shields", "Crest Shields" and "Targes".

/// The 1.0 client's item class names, sorted.
pub const POE2_ITEM_CLASSES: &[&str] = &[
    "Abyss Jewels",
    "Amulets",
    "Archnemesis Mods",
    "Atlas Upgrade Items",
    "Augment",
    "Belts",
    "Blueprints",
    "Body Armours",
    "Boots",
    "Bows",
    "Breachstones",
    "Bucklers",
    "Charms",
    "Claws",
    "Coin",
    "Contracts",
    "Crest Shields",
    "Crossbows",
    "Currency",
    "Daggers",
    "Delve Socketable Currency",
    "Delve Stackable Socketable Currency",
    "Divination Cards",
    "Expedition Logbook",
    "Expedition Logbooks",
    "Fishing Rods",
    "Flails",
    "Foci",
    "Gloves",
    "Heist Brooches",
    "Heist Cloaks",
    "Heist Gear",
    "Heist Targets",
    "Heist Tools",
    "Helmets",
    "Hidden Items",
    "Hideout Doodads",
    "Incubators",
    "Incursion Items",
    "Inscribed Ultimatum",
    "Instance Local Items",
    "Jewels",
    "Large Relics",
    "Leaguestones",
    "Life Flasks",
    "Mana Flasks",
    "Map Fragments",
    "Medium Relics",
    "Memories",
    "Microtransactions",
    "Misc Map Items",
    "Omen",
    "One Hand Axes",
    "One Hand Maces",
    "One Hand Swords",
    "Pantheon Souls",
    "Pieces",
    "Pinnacle Keys",
    "Quarterstaves",
    "Quest Items",
    "Quivers",
    "Relics",
    "Rings",
    "Sanctified Relics",
    "Sceptres",
    "Sentinels",
    "Shard Hearts",
    "Shards",
    "Skill Gems",
    "Small Relics",
    "Spears",
    "Stackable Currency",
    "Staves",
    "Support Gems",
    "Tablet",
    "Talismans",
    "Targes",
    "Tower Shields",
    "Transcendent Arm",
    "Transcendent Leg",
    "Traps",
    "Trial Coins",
    "Trinkets",
    "Two Hand Axes",
    "Two Hand Maces",
    "Two Hand Swords",
    "Uncut Skill Gems",
    "Uncut Spirit Gems",
    "Uncut Support Gems",
    "Vault Keys",
    "Wands",
    "Waystones",
    "Wombgifts",
];

/// The 1.0 spelling of `class` (case and surrounding spaces ignored), if it is a 1.0 class.
pub fn poe2_class(class: &str) -> Option<&'static str> {
    let class = class.trim();
    POE2_ITEM_CLASSES
        .iter()
        .copied()
        .find(|c| c.eq_ignore_ascii_case(class))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_1_0_list_has_the_three_shield_classes_and_no_shields() {
        for c in [
            "Tower Shields",
            "Crest Shields",
            "Targes",
            "Bucklers",
            "Foci",
        ] {
            assert_eq!(poe2_class(c), Some(c));
        }
        assert_eq!(poe2_class(" targes "), Some("Targes"));
        assert_eq!(poe2_class("Shields"), None);
        assert!(POE2_ITEM_CLASSES.windows(2).all(|w| w[0] < w[1]));
    }
}
