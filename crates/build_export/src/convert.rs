//! The converter: [`build::Build`] → [`BuildFile`], with a [`Report`] of what was left out.
//!
//! Ported from PoB's `BuildExportPoE2.lua` (MIT; see the crate docs and `NOTICE`):
//! `buildPassives`, `buildSkills`/`gemAdditionalText`, `buildItems`/`ItemAdditionalText`,
//! `buildAscendancy` and `data.buildFileInventorySlotMap`. Differences, all on the side of
//! never writing an id the game does not have: an entry whose id is not in the game's data
//! is left out and counted; skills granted by an item, the tree or a config (no gem) are left
//! out (PoB skips them too: no `gameId`); the item hint is plain text plus a coloured bold header.

use build::{Build, BuildItem, Gem, SkillGroup};
use item_parser::{ModKind, Rarity};
use serde::Serialize;

use crate::data::{ExportData, Index};

/// Highest node id of the base tree; PoB skips the cluster jewels' synthetic nodes above it
/// (they are not in `PassiveSkills`).
const MAX_TREE_NODE: u32 = 65_535;

/// PoB slot → (inventory id, `slot_x`), PoB's `Data/InventorySlots.lua` (generated there
/// from GGG's tables). Every id is checked against the game's `Inventories` too.
const SLOT_MAP: [(&str, &str, u32); 21] = [
    ("Weapon 1", "Weapon1", 0),
    ("Weapon 2", "Offhand1", 0),
    ("Helmet", "Helm1", 0),
    ("Amulet", "Amulet1", 0),
    ("Ring 1", "Ring1", 0),
    ("Ring 2", "Ring2", 0),
    ("Gloves", "Gloves1", 0),
    ("Boots", "Boots1", 0),
    ("Belt", "Belt1", 0),
    ("Flask 1", "Flask1", 0),
    ("Flask 2", "Flask1", 1),
    ("Charm 1", "Flask1", 2),
    ("Charm 2", "Flask1", 3),
    ("Charm 3", "Flask1", 4),
    ("Weapon 1 Swap", "Weapon2", 0),
    ("Weapon 2 Swap", "Offhand2", 0),
    ("Trinket", "Trinket1", 0),
    ("Ring 3", "Ring3", 0),
    ("Weapon 1 Set 3", "Weapon3", 0),
    ("Weapon 2 Set 3", "Offhand3", 0),
    ("Body Armour", "BodyArmour1", 0),
];

/// The inventory ids the converter may write.
pub fn slot_inventory_ids() -> impl Iterator<Item = &'static str> {
    SLOT_MAP.iter().map(|(_, id, _)| *id)
}

/// What the passive tree data knows about a node (the shell reads it from the guide's
/// tree data, GGG's export).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreePassive {
    /// GGG's string id (`PassiveSkills.Id`), e.g. "strength89"; empty when unknown.
    pub game_id: String,
    /// Ascendancy id for ascendancy nodes, e.g. "Mercenary2".
    pub ascendancy: Option<String>,
}

/// The `.build` JSON (GGG's `Build`, version 1).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildFile {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ascendancy: Option<String>,
    pub passives: Vec<FilePassive>,
    pub skills: Vec<FileSkill>,
    pub inventory_slots: Vec<FileSlot>,
}

/// GGG's `BuildPassive`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilePassive {
    /// `PassiveSkills.Id`.
    pub id: String,
    /// 0 = main tree, 1 or 2 = allocated to that weapon set.
    pub weapon_set: u32,
}

/// GGG's `BuildSkill`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileSkill {
    /// `BaseItemTypes.Id` of the gem.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_text: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub support_skills: Vec<FileSupport>,
}

/// GGG's `BuildSupport`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileSupport {
    /// `BaseItemTypes.Id` of the support gem.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_text: Option<String>,
}

/// GGG's `BuildInventorySlot`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileSlot {
    /// `Inventories.Id`, e.g. "Weapon1".
    pub inventory_id: String,
    pub slot_x: u32,
    pub slot_y: u32,
    /// The unique's name, only when the game's unique names have it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_text: Option<String>,
}

/// What went into the file and what was left out (no id in the game's data).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub passives: u32,
    pub passives_skipped: u32,
    /// Skills plus their supports.
    pub gems: u32,
    pub gems_skipped: u32,
    /// Skills an item, the passive tree or a PoB config grants (no gem): never written.
    pub granted: u32,
    pub slots: u32,
    pub slots_skipped: u32,
    /// The build has an ascendancy, but its id is not known.
    pub ascendancy_skipped: bool,
    /// Without the game's data no gem or slot can be checked, so none is written.
    pub no_game_data: bool,
}

impl Report {
    pub fn skipped(&self) -> u32 {
        self.passives_skipped
            + self.gems_skipped
            + self.slots_skipped
            + u32::from(self.ascendancy_skipped)
    }
}

/// The file and its report.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub file: BuildFile,
    pub report: Report,
}

impl Export {
    /// The file's text: indented JSON, as PoB writes it.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(&self.file).unwrap_or_else(|_| "{}".into());
        text.push('\n');
        text
    }
}

/// Converts the build's active tree spec, skill set and item set (one file per build:
/// exiled does not know PoB's loadouts). `tree` gives a node's game id; `data` is the game's
/// tables (`None` when not downloaded: gems and slots are then left out and counted).
pub fn export(
    build: &Build,
    name: &str,
    tree: impl Fn(u32) -> Option<TreePassive>,
    data: Option<&ExportData>,
) -> Export {
    let index = data.map(ExportData::index);
    let mut report = Report {
        no_game_data: data.is_none(),
        ..Report::default()
    };
    let (passives, tree_ascendancy) = passives(build, &tree, &mut report);
    let ascendancy = ascendancy(build, tree_ascendancy, index.as_ref(), &mut report);
    let skills = skills(build, index.as_ref(), &mut report);
    let inventory_slots = slots(build, index.as_ref(), &mut report);
    let name = name.trim();
    Export {
        file: BuildFile {
            name: if name.is_empty() {
                "Unnamed".into()
            } else {
                name.to_string()
            },
            author: None,
            link: None,
            description: Some("Exported by exiled from a Path of Building code.".into()),
            ascendancy,
            passives,
            skills,
            inventory_slots,
        },
        report,
    }
}

/// PoB's `buildPassives`: every allocated node of the base tree with its weapon set.
fn passives(
    build: &Build,
    tree: &impl Fn(u32) -> Option<TreePassive>,
    report: &mut Report,
) -> (Vec<FilePassive>, Option<String>) {
    let Some(spec) = build.active_tree_spec() else {
        return (Vec::new(), None);
    };
    let mut nodes = spec.nodes.clone();
    nodes.sort_unstable();
    nodes.dedup();
    let mut out = Vec::new();
    let mut ascendancy = None;
    for id in nodes {
        if id > MAX_TREE_NODE {
            continue;
        }
        let node = tree(id);
        if let Some(asc) = node.as_ref().and_then(|n| n.ascendancy.clone()) {
            ascendancy.get_or_insert(asc);
        }
        let Some(game_id) = node.map(|n| n.game_id).filter(|g| !g.is_empty()) else {
            report.passives_skipped += 1;
            continue;
        };
        let weapon_set = spec
            .weapon_sets
            .iter()
            .find(|(_, ids)| ids.contains(&id))
            .map_or(0, |(set, _)| *set);
        out.push(FilePassive {
            id: game_id,
            weapon_set,
        });
        report.passives += 1;
    }
    (out, ascendancy)
}

/// PoB's `buildAscendancy`: the ascendancy's game id. By the build's ascendancy name in
/// the game's table, else the ascendancy of the allocated ascendancy nodes (GGG's tree
/// export), checked against the table when it is there.
fn ascendancy(
    build: &Build,
    from_tree: Option<String>,
    index: Option<&Index<'_>>,
    report: &mut Report,
) -> Option<String> {
    let by_name = build
        .ascendancy
        .as_deref()
        .and_then(|n| index.and_then(|i| i.ascendancy_by_name(n)))
        .map(str::to_string);
    let found =
        by_name.or_else(|| from_tree.filter(|id| index.is_none_or(|i| i.has_ascendancy(id))));
    if found.is_none() && build.ascendancy.is_some() {
        report.ascendancy_skipped = true;
    }
    found
}

/// PoB's `buildSkills`: per enabled socket group of the active skill set, its main active
/// gem with the group's enabled supports.
fn skills(build: &Build, index: Option<&Index<'_>>, report: &mut Report) -> Vec<FileSkill> {
    let Some(set) = build.active_skill_set() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for group in &set.groups {
        if !group.enabled || group.gems.is_empty() {
            continue;
        }
        let Some(active) = active_gem(group) else {
            // Only supports (or a disabled active gem): nothing to write them on.
            report.gems_skipped += count(group.gems.iter().filter(|g| g.enabled).count());
            continue;
        };
        let supports: Vec<&Gem> = group
            .gems
            .iter()
            .filter(|g| g.enabled && g.support && !std::ptr::eq(*g, active))
            .collect();
        // A skill an item, the tree or a config grants has no gem to cut (PoB has no
        // `gameId` for it either): left out, counted apart.
        if group.source.is_some() {
            report.granted += 1;
            continue;
        }
        let Some(id) = index.and_then(|i| i.gem_id(active)) else {
            report.gems_skipped += 1 + count(supports.len());
            continue;
        };
        report.gems += 1;
        let mut support_skills = Vec::new();
        for gem in supports {
            match index.and_then(|i| i.gem_id(gem)) {
                Some(id) => {
                    report.gems += 1;
                    support_skills.push(FileSupport {
                        id: id.to_string(),
                        additional_text: gem_text(gem, true),
                    });
                }
                None => report.gems_skipped += 1,
            }
        }
        out.push(FileSkill {
            id: id.to_string(),
            additional_text: gem_text(active, false),
            support_skills,
        });
    }
    out
}

/// The group's main active gem: PoB's `mainActiveSkill` (1-based) among its enabled
/// active gems, else the first.
fn active_gem(group: &SkillGroup) -> Option<&Gem> {
    let actives: Vec<&Gem> = group
        .gems
        .iter()
        .filter(|g| g.enabled && !g.support)
        .collect();
    let index = group
        .main_active_skill
        .and_then(|i| usize::try_from(i).ok())
        .and_then(|i| i.checked_sub(1))
        .unwrap_or(0);
    actives.get(index).or_else(|| actives.first()).copied()
}

/// PoB's `gemAdditionalText` (without notes, which the code does not carry):
/// "Level N[, Q% Quality]"; nothing for a support at level 1 without quality.
fn gem_text(gem: &Gem, support: bool) -> Option<String> {
    let level = gem.level.filter(|l| *l > 0)?;
    let quality = gem.quality.unwrap_or(0);
    if support && level == 1 && quality == 0 {
        return None;
    }
    Some(if quality > 0 {
        format!("Level {level}, {quality}% Quality")
    } else {
        format!("Level {level}")
    })
}

/// PoB's `buildItems`: one hint per equipped slot of the slot map, with the item's text.
/// Uniques also get `unique_name` when the game's unique names have it.
fn slots(build: &Build, index: Option<&Index<'_>>, report: &mut Report) -> Vec<FileSlot> {
    let Some(set) = build.active_item_set() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (pob_slot, inventory_id, slot_x) in SLOT_MAP {
        let Some(item) = build.items.in_slot(set, pob_slot) else {
            continue;
        };
        let Some(index) = index.filter(|i| i.has_inventory(inventory_id)) else {
            report.slots_skipped += 1;
            continue;
        };
        let Some(text) = item_text(item) else {
            report.slots_skipped += 1;
            continue;
        };
        let unique_name = item
            .parsed
            .as_ref()
            .filter(|p| p.rarity == Rarity::Unique)
            .and_then(|p| p.name.clone())
            .filter(|n| index.has_unique(n));
        out.push(FileSlot {
            inventory_id: inventory_id.to_string(),
            slot_x,
            slot_y: 0,
            unique_name,
            additional_text: Some(text),
        });
        report.slots += 1;
    }
    out
}

/// PoB's `ItemAdditionalText`: the item's name (and base) in bold in its rarity's colour,
/// then its enchant, rune, implicit and explicit lines. GGG's markup uses `{ }` as
/// delimiters, so braces in the text are dropped.
fn item_text(item: &BuildItem) -> Option<String> {
    let parsed = item.parsed.as_ref()?;
    let (r, g, b) = match parsed.rarity {
        Rarity::Magic => (136, 136, 255),
        Rarity::Rare => (255, 255, 119),
        Rarity::Unique => (175, 96, 37),
        _ => (200, 200, 200),
    };
    let title: Vec<String> = [parsed.name.as_deref(), Some(parsed.base_type.as_str())]
        .into_iter()
        .flatten()
        .map(strip_braces)
        .filter(|s| !s.is_empty())
        .collect();
    let mut lines = vec![format!("<rgb({r},{g},{b})>{{<b>{{{}}}}}", title.join("\n"))];
    let order = |kind: ModKind| match kind {
        ModKind::Enchant => 0,
        ModKind::Rune => 1,
        ModKind::Implicit => 2,
        _ => 3,
    };
    let mut mods: Vec<_> = parsed.modifiers.iter().collect();
    mods.sort_by_key(|m| order(m.kind));
    for m in mods {
        for line in &m.lines {
            let text = strip_braces(&line.text);
            if !text.is_empty() {
                lines.push(text);
            }
        }
    }
    Some(lines.join("\n"))
}

fn strip_braces(text: &str) -> String {
    text.chars()
        .filter(|c| *c != '{' && *c != '}')
        .collect::<String>()
        .trim()
        .to_string()
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gem(level: Option<u32>, quality: Option<u32>) -> Gem {
        Gem {
            level,
            quality,
            ..Gem::default()
        }
    }

    #[test]
    fn gem_hint_like_pob() {
        assert_eq!(
            gem_text(&gem(Some(20), Some(0)), false).as_deref(),
            Some("Level 20")
        );
        assert_eq!(
            gem_text(&gem(Some(20), Some(15)), false).as_deref(),
            Some("Level 20, 15% Quality")
        );
        assert_eq!(gem_text(&gem(Some(1), None), true), None);
        assert_eq!(
            gem_text(&gem(Some(1), None), false).as_deref(),
            Some("Level 1")
        );
        assert_eq!(gem_text(&gem(None, Some(10)), false), None);
    }

    #[test]
    fn braces_are_dropped() {
        assert_eq!(strip_braces(" {a} b }"), "a b");
    }
}
