//! Equipment slots, by their Path of Building names ("Body Armour", "Ring 1"...).
//!
//! Slots stay strings, as in `build` and `pricing`, so a PoB slot this list does not know
//! (weapon swaps, limb slots) still flows through; the helpers here only add order and the
//! slot ↔ item class mapping the features share.

/// Canonical slot order for display, pricing and ranking; unknown slots come after these.
/// Same order as `build::Build::equipped_items`.
pub const SLOT_ORDER: &[&str] = &[
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Charm 1",
    "Charm 2",
    "Charm 3",
];

/// Position of `slot` in [`SLOT_ORDER`], or `SLOT_ORDER.len()` for an unknown slot.
pub fn slot_rank(slot: &str) -> usize {
    SLOT_ORDER
        .iter()
        .position(|s| *s == slot)
        .unwrap_or(SLOT_ORDER.len())
}

/// The game's `Item Class:` for a non-weapon slot (PoB items carry no item class).
/// `None` for weapon slots and unknown slots: their class depends on the base type.
pub fn item_class_for_slot(slot: &str) -> Option<&'static str> {
    match slot {
        "Helmet" => Some("Helmets"),
        "Body Armour" => Some("Body Armours"),
        "Gloves" => Some("Gloves"),
        "Boots" => Some("Boots"),
        "Amulet" => Some("Amulets"),
        "Belt" => Some("Belts"),
        "Flask 1" => Some("Life Flasks"),
        "Flask 2" => Some("Mana Flasks"),
        s if s.starts_with("Ring ") => Some("Rings"),
        s if s.starts_with("Charm ") => Some("Charms"),
        _ => None,
    }
}

/// The `Item Class:` values of a shield: PoE 2 1.0 split "Shields" into Tower Shields, Crest
/// Shields and Targes ("Shields" stays for items captured before 1.0).
pub const SHIELD_CLASSES: &[&str] = &["Shields", "Tower Shields", "Crest Shields", "Targes"];

/// Whether `item_class` is one of [`SHIELD_CLASSES`] (case ignored).
pub fn is_shield_class(item_class: &str) -> bool {
    SHIELD_CLASSES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(item_class.trim()))
}

/// The `Item Class:` values a base type can have, from the words in its name, for items
/// that carry no class line (PoB's) in a weapon or off-hand slot. Several classes when the
/// name does not tell one from the other (maces, swords and axes come in one and two hand
/// kinds; shields and bucklers share names); empty when no word is known.
pub fn item_classes_for_base(base_type: &str) -> &'static [&'static str] {
    const BY_WORD: &[(&str, &[&str])] = &[
        ("crossbow", &["Crossbows"]),
        ("quarterstaff", &["Quarterstaves"]),
        ("staff", &["Staves"]),
        ("bow", &["Bows"]),
        ("quiver", &["Quivers"]),
        ("wand", &["Wands"]),
        ("sceptre", &["Sceptres"]),
        ("spear", &["Spears"]),
        ("flail", &["Flails"]),
        ("dagger", &["Daggers"]),
        ("claw", &["Claws"]),
        ("talisman", &["Talismans"]),
        ("focus", &["Foci"]),
        ("buckler", &["Bucklers", "Shields"]),
        // PoE 2 1.0 split shields into Tower Shields, Crest Shields and Targes; "Shields"
        // stays for items captured before.
        (
            "shield",
            &["Shields", "Tower Shields", "Crest Shields", "Bucklers"],
        ),
        ("targe", &["Shields", "Targes", "Bucklers"]),
        ("mace", &["One Hand Maces", "Two Hand Maces"]),
        ("club", &["One Hand Maces", "Two Hand Maces"]),
        ("hammer", &["One Hand Maces", "Two Hand Maces"]),
        ("sword", &["One Hand Swords", "Two Hand Swords"]),
        ("axe", &["One Hand Axes", "Two Hand Axes"]),
    ];
    let lower = base_type.to_lowercase();
    // A whole word (`Bow` is not in `Crossbow`, `Axe` is not in `Waxen`); the plural too.
    let has = |word: &str| {
        lower
            .split(|c: char| !c.is_alphabetic())
            .any(|w| w == word || w.strip_suffix('s') == Some(word))
    };
    BY_WORD
        .iter()
        .find(|(word, _)| has(word))
        .map_or(&[], |(_, classes)| *classes)
}

/// Slots an item of this `Item Class:` can go in, in canonical order: what "compare to my
/// slot" offers for a price-checked item. Weapon and off-hand classes map to both weapon
/// slots; unknown classes to none.
pub fn slots_for_item_class(item_class: &str) -> Vec<&'static str> {
    let fixed: Vec<&'static str> = SLOT_ORDER
        .iter()
        .copied()
        .filter(|slot| item_class_for_slot(slot) == Some(item_class))
        .collect();
    if !fixed.is_empty() {
        return fixed;
    }
    if is_weapon_or_offhand_class(item_class) {
        return vec!["Weapon 1", "Weapon 2"];
    }
    Vec::new()
}

fn is_weapon_or_offhand_class(item_class: &str) -> bool {
    const CLASSES: &[&str] = &[
        "Bows",
        "Crossbows",
        "Quarterstaves",
        "Staves",
        "Wands",
        "Sceptres",
        "One Hand Maces",
        "Two Hand Maces",
        "One Hand Swords",
        "Two Hand Swords",
        "One Hand Axes",
        "Two Hand Axes",
        "Daggers",
        "Claws",
        "Spears",
        "Flails",
        "Talismans",
        "Shields",
        "Tower Shields",
        "Crest Shields",
        "Targes",
        "Bucklers",
        "Foci",
        "Quivers",
    ];
    CLASSES.contains(&item_class)
}

#[cfg(test)]
mod tests {
    #[test]
    fn base_names_tell_the_item_class() {
        use super::item_classes_for_base as classes;
        assert_eq!(classes("Gemini Crossbow"), ["Crossbows"]);
        assert_eq!(classes("Short Bow"), ["Bows"]);
        assert_eq!(classes("Gothic Quarterstaff"), ["Quarterstaves"]);
        assert_eq!(classes("Ashen Staff"), ["Staves"]);
        assert_eq!(
            classes("Tower Shield"),
            ["Shields", "Tower Shields", "Crest Shields", "Bucklers"]
        );
        assert_eq!(classes("Painted Targe"), ["Shields", "Targes", "Bucklers"]);
        assert_eq!(classes("Twig Focus"), ["Foci"]);
        assert_eq!(classes("Fine Quiver"), ["Quivers"]);
        assert_eq!(classes("Driftwood Wand"), ["Wands"]);
        assert_eq!(classes("Hardwood Spear"), ["Spears"]);
        assert_eq!(classes("Smithing Hammer").len(), 2);
        assert!(classes("Mystery Thing").is_empty());
        // Whole words only.
        assert!(classes("Waxen Rebow").is_empty());
    }

    use super::*;

    #[test]
    fn rings_fit_every_ring_slot_in_order() {
        assert_eq!(
            slots_for_item_class("Rings"),
            ["Ring 1", "Ring 2", "Ring 3"]
        );
    }

    #[test]
    fn body_armour_fits_one_slot() {
        assert_eq!(slots_for_item_class("Body Armours"), ["Body Armour"]);
    }

    #[test]
    fn weapons_and_offhands_fit_both_weapon_slots() {
        assert_eq!(slots_for_item_class("Wands"), ["Weapon 1", "Weapon 2"]);
        assert_eq!(slots_for_item_class("Foci"), ["Weapon 1", "Weapon 2"]);
    }

    #[test]
    fn the_three_shield_classes_of_1_0_fit_the_weapon_slots() {
        for class in ["Shields", "Tower Shields", "Crest Shields", "Targes"] {
            assert!(is_shield_class(class), "{class}");
            assert_eq!(
                slots_for_item_class(class),
                ["Weapon 1", "Weapon 2"],
                "{class}"
            );
        }
        assert!(!is_shield_class("Bucklers"));
    }

    #[test]
    fn unknown_classes_fit_nothing() {
        assert!(slots_for_item_class("Stackable Currency").is_empty());
        assert!(slots_for_item_class("").is_empty());
    }

    #[test]
    fn unknown_slots_rank_last() {
        assert!(slot_rank("Weapon 1") < slot_rank("Helmet"));
        assert_eq!(slot_rank("Weapon 1 Swap"), SLOT_ORDER.len());
    }
}
