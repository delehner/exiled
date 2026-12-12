//! What the overlay shows for an imported build: header, skill groups and the equipped
//! items per slot. Pure data, no Tauri.

use item_parser::Item;
use serde::Serialize;

use crate::model::{Build, SkillGroup};

/// Canonical slot order for display and pricing; other slot names (weapon swaps, PoB's
/// limb slots) follow in alphabetical order.
const SLOT_ORDER: &[&str] = &[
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

/// A build as the overlay shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildSummary {
    pub class_name: Option<String>,
    pub ascendancy: Option<String>,
    pub level: Option<u32>,
    /// Main active skill of the main skill group, when PoB marked one.
    pub main_skill: Option<String>,
    /// Skill groups of the active skill set, in PoB's order.
    pub skill_groups: Vec<SkillGroupSummary>,
    /// Items of the active item set, one entry per item (an item in two slots, such as a
    /// weapon also used as the swap weapon, is listed once with both slots).
    pub equipment: Vec<EquippedItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillGroupSummary {
    pub label: Option<String>,
    /// Item slot that grants the group, when it comes from an item.
    pub slot: Option<String>,
    pub enabled: bool,
    /// This is the build's main skill group.
    pub main: bool,
    /// Active skills (non-support gems), by display name.
    pub skills: Vec<String>,
    /// Support gems, by display name.
    pub supports: Vec<String>,
}

/// One equipped item of the active item set.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EquippedItem {
    /// PoB slot names, canonical slot first (e.g. `["Weapon 1", "Weapon 1 Swap"]`).
    pub slots: Vec<String>,
    /// PoB item id.
    pub item_id: u32,
    /// Display name: the item name, else its base type, else the first name line of PoB's
    /// text.
    pub name: String,
    /// The parsed item; `None` when PoB's text could not be converted.
    pub item: Option<Item>,
}

/// A skill group of the build that uses a gem.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GemUse {
    pub label: Option<String>,
    /// The group's skills (active gems), to show where the gem is used.
    pub skills: Vec<String>,
    pub main: bool,
    /// The gem is a support in this group (otherwise it is the active skill).
    pub support: bool,
}

impl BuildSummary {
    /// A short label for the saved-build picker (change `build-per-character`): the
    /// ascendancy (else the class), the level and the main skill, as the export has them;
    /// no words to translate.
    pub fn label(&self) -> String {
        let who = self.ascendancy.clone().or_else(|| self.class_name.clone());
        let parts: Vec<String> = [
            who,
            self.level.map(|l| l.to_string()),
            self.main_skill.clone(),
        ]
        .into_iter()
        .flatten()
        .filter(|p| !p.trim().is_empty())
        .collect();
        if parts.is_empty() {
            "?".into()
        } else {
            parts.join(" · ")
        }
    }

    /// The skill groups that use the gem `name` (case-insensitive), as a skill or a
    /// support.
    pub fn gem_uses(&self, name: &str) -> Vec<GemUse> {
        let want = name.trim().to_lowercase();
        self.skill_groups
            .iter()
            .filter_map(|g| {
                let skill = g.skills.iter().any(|s| s.to_lowercase() == want);
                let support = g.supports.iter().any(|s| s.to_lowercase() == want);
                (skill || support).then(|| GemUse {
                    label: g.label.clone(),
                    skills: g.skills.clone(),
                    main: g.main,
                    support: support && !skill,
                })
            })
            .collect()
    }
}

impl Build {
    /// The overlay's view of the build.
    pub fn summary(&self) -> BuildSummary {
        let main_index = self.main_socket_group.and_then(|i| i.checked_sub(1));
        let groups = self
            .active_skill_set()
            .map(|set| set.groups.as_slice())
            .unwrap_or_default();
        let skill_groups = groups
            .iter()
            .enumerate()
            .map(|(i, g)| SkillGroupSummary {
                label: g.label.clone(),
                slot: g.slot.clone(),
                enabled: g.enabled,
                main: Some(i) == main_index,
                skills: g
                    .gems
                    .iter()
                    .filter(|gem| !gem.support)
                    .map(|gem| gem.name.clone())
                    .collect(),
                supports: g
                    .gems
                    .iter()
                    .filter(|gem| gem.support)
                    .map(|gem| gem.name.clone())
                    .collect(),
            })
            .collect();
        BuildSummary {
            class_name: self.class_name.clone(),
            ascendancy: self.ascendancy.clone(),
            level: self.level,
            main_skill: main_index
                .and_then(|i| groups.get(i))
                .and_then(main_active_skill),
            skill_groups,
            equipment: self.equipped_items(),
        }
    }

    /// Items of the active item set, deduplicated by item id, in canonical slot order.
    pub fn equipped_items(&self) -> Vec<EquippedItem> {
        let Some(set) = self.active_item_set() else {
            return Vec::new();
        };
        let mut slots: Vec<(&str, u32)> = set
            .slots
            .iter()
            .map(|s| (s.name.as_str(), s.item_id))
            .collect();
        slots.sort_by(|a, b| slot_rank(a.0).cmp(&slot_rank(b.0)).then(a.0.cmp(b.0)));

        let mut out: Vec<EquippedItem> = Vec::new();
        for (slot, item_id) in slots {
            if let Some(existing) = out.iter_mut().find(|e| e.item_id == item_id) {
                existing.slots.push(slot.to_string());
                continue;
            }
            let Some(item) = self.items.items.get(&item_id) else {
                continue;
            };
            let name = item
                .parsed
                .as_ref()
                .map(|p| p.name.clone().unwrap_or_else(|| p.base_type.clone()))
                .or_else(|| item.raw.lines().nth(1).map(str::to_string))
                .unwrap_or_else(|| format!("Item {item_id}"));
            out.push(EquippedItem {
                slots: vec![slot.to_string()],
                item_id,
                name,
                item: item.parsed.clone(),
            });
        }
        out
    }
}

fn slot_rank(slot: &str) -> usize {
    SLOT_ORDER
        .iter()
        .position(|s| *s == slot)
        .unwrap_or(SLOT_ORDER.len())
}

/// The `main_active_skill`-th active gem of a group (1-based), else its first active gem.
fn main_active_skill(group: &SkillGroup) -> Option<String> {
    let active: Vec<&str> = group
        .gems
        .iter()
        .filter(|g| !g.support)
        .map(|g| g.name.as_str())
        .collect();
    let index = group
        .main_active_skill
        .and_then(|i| usize::try_from(i).ok())
        .and_then(|i| i.checked_sub(1))
        .unwrap_or(0);
    active
        .get(index)
        .or_else(|| active.first())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gems_are_found_in_the_skill_groups_as_skill_or_support() {
        let summary = BuildSummary {
            class_name: None,
            ascendancy: None,
            level: None,
            main_skill: None,
            skill_groups: vec![SkillGroupSummary {
                label: None,
                slot: None,
                enabled: true,
                main: true,
                skills: vec!["Lightning Arrow".into()],
                supports: vec!["Chain".into()],
            }],
            equipment: Vec::new(),
        };
        let skill = summary.gem_uses("lightning arrow");
        assert_eq!(skill.len(), 1);
        assert!(!skill[0].support && skill[0].main);
        assert!(summary.gem_uses("Chain")[0].support);
        assert!(summary.gem_uses("Fireball").is_empty());
        assert_eq!(summary.label(), "?");
        let named = BuildSummary {
            class_name: Some("Ranger".into()),
            ascendancy: Some("Deadeye".into()),
            level: Some(92),
            main_skill: Some("Lightning Arrow".into()),
            ..summary
        };
        assert_eq!(named.label(), "Deadeye · 92 · Lightning Arrow");
    }

    #[test]
    fn slot_order_puts_known_slots_first() {
        assert!(slot_rank("Weapon 1") < slot_rank("Helmet"));
        assert!(slot_rank("Charm 3") < slot_rank("Weapon 1 Swap"));
        assert_eq!(slot_rank("Arm 1"), SLOT_ORDER.len());
    }
}
