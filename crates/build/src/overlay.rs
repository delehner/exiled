//! The character's own gear on top of a build: items the player captured one by one
//! (`domain::capture`) replace the build's items in their slots, so everything that reads
//! a build (the Build view, its price, Upgrades, Craft, the guide) sees what the character
//! wears. Also a build made of the captured gear alone, for a player with no PoB code.

use item_parser::Item;

use crate::model::{Build, BuildItem, ItemSet, SlotItem};

/// Item ids of captured gear start here, far above the ids PoB writes.
const FIRST_GEAR_ID: u32 = 1_000_000;

impl Build {
    /// A build with a class and level and no items, to put captured gear on.
    pub fn from_character(class_name: &str, level: Option<u32>) -> Self {
        Self {
            level,
            class_name: Some(class_name.to_string()),
            ascendancy: None,
            target_version: None,
            main_socket_group: None,
            tree: crate::model::Tree::default(),
            skills: crate::model::Skills::default(),
            items: crate::model::Items::default(),
            config: crate::model::Config::default(),
        }
    }

    /// The build with `gear` in its slots (replacing the item that was there) and `empty`
    /// slots cleared. The build's own items elsewhere stay. The active item set is the one
    /// changed; it is created when the build has none.
    pub fn with_equipment(mut self, gear: &[(String, Item)], empty: &[String]) -> Self {
        let set_id = match self.items.active_set() {
            Some(set) => set.id,
            None => {
                let id = 1;
                self.items.sets.push(ItemSet {
                    id,
                    title: None,
                    slots: Vec::new(),
                });
                self.items.active_item_set = Some(id);
                id
            }
        };
        let first = self
            .items
            .items
            .keys()
            .next_back()
            .copied()
            .map_or(FIRST_GEAR_ID, |max| max.max(FIRST_GEAR_ID - 1) + 1);
        let mut put = Vec::new();
        for (next, (slot, item)) in (first..).zip(gear) {
            let name = item.name.clone().unwrap_or_else(|| item.base_type.clone());
            let raw = if item.name.is_some() {
                format!("{name}\n{}", item.base_type)
            } else {
                name
            };
            self.items.items.insert(
                next,
                BuildItem {
                    id: next,
                    raw,
                    parsed: Some(item.clone()),
                },
            );
            put.push(SlotItem {
                name: slot.clone(),
                item_id: next,
            });
        }
        if let Some(set) = self.items.sets.iter_mut().find(|s| s.id == set_id) {
            set.slots.retain(|s| {
                !gear.iter().any(|(slot, _)| *slot == s.name) && !empty.contains(&s.name)
            });
            set.slots.extend(put);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(class: &str, name: &str) -> Item {
        item_parser::parse(&format!(
            "Item Class: {class}\nRarity: Rare\n{name}\nSome Base\n--------\nItem Level: 80\n"
        ))
        .unwrap()
    }

    #[test]
    fn captured_gear_alone_makes_a_build() {
        let build = Build::from_character("Witch", Some(90)).with_equipment(
            &[
                ("Helmet".into(), item("Helmets", "Hat")),
                ("Ring 1".into(), item("Rings", "Band")),
            ],
            &[],
        );
        let summary = build.summary();
        assert_eq!(summary.class_name.as_deref(), Some("Witch"));
        assert_eq!(summary.level, Some(90));
        let slots: Vec<_> = summary
            .equipment
            .iter()
            .map(|e| e.slots[0].as_str())
            .collect();
        assert_eq!(slots, ["Helmet", "Ring 1"]);
        assert_eq!(build.profile().slots.len(), 2);
    }

    #[test]
    fn captured_items_replace_the_builds_and_empty_slots_are_cleared() {
        let base = Build::from_character("Witch", None).with_equipment(
            &[
                ("Helmet".into(), item("Helmets", "Old Hat")),
                ("Boots".into(), item("Boots", "Old Boots")),
                ("Belt".into(), item("Belts", "Old Belt")),
            ],
            &[],
        );
        let ids: Vec<u32> = base.items.items.keys().copied().collect();
        let over = base.with_equipment(
            &[("Helmet".into(), item("Helmets", "New Hat"))],
            &["Belt".to_string()],
        );
        let eq = over.equipped_items();
        let names: Vec<_> = eq
            .iter()
            .map(|e| (e.slots[0].as_str(), e.name.as_str()))
            .collect();
        assert_eq!(names, [("Helmet", "New Hat"), ("Boots", "Old Boots")]);
        assert!(over.items.items.keys().all(|id| *id >= 1_000_000));
        assert!(ids.iter().all(|id| *id >= 1_000_000));
    }
}
