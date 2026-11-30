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
        "Bucklers",
        "Foci",
        "Quivers",
    ];
    CLASSES.contains(&item_class)
}

#[cfg(test)]
mod tests {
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
