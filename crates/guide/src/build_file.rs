//! The in-game Build Planner's `.build` file for a build's passive tree.
//!
//! Path of Exile 2 has an in-game Build Planner that loads `.build` files (JSON) from
//! `Documents\My Games\Path of Exile 2\BuildPlanner`. The format here follows what Path of
//! Building 2 writes in its "Export to in-game build planner" (`src/Modules/BuildExportPoE2.lua`
//! in `PathOfBuildingCommunity/PathOfBuilding-PoE2`, added 2026-08-27, #2432; it cites
//! GGG's `https://www.pathofexile.com/developer/docs/game#buildplanner`, which we could not
//! open to confirm). Only the fields we can fill from the PoB export and GGG's tree data
//! are written; nothing here is PoB code or data:
//!
//! - `name`, and `ascendancy` (GGG's ascendancy id, e.g. "Mercenary3", from the
//!   ascendancy of the allocated ascendancy nodes in the tree data);
//! - `passives`: `{ "id": <GGG's node string id>, "weapon_set": 0 | 1 | 2 }` for every
//!   allocated node the tree data knows (PoB writes the same pair, `weapon_set` from its
//!   weapon set allocation);
//! - `skills` and `inventory_slots` empty: PoB fills `skills` with each gem's game id,
//!   which the PoB export does not carry (its `gemId` is PoB's own key), and
//!   `inventory_slots` with item notes from a slot map in PoB's data; neither is ours to
//!   copy, so the file carries the tree only.
//!
//! Pure: the shell writes the text only after the player confirms a native Save dialog.

use std::collections::BTreeSet;

use build::Build;
use serde::Serialize;

use crate::tree::TreeData;

/// File extension of the in-game Build Planner files.
pub const EXTENSION: &str = "build";

/// The `.build` JSON (see the module docs).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildFile {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ascendancy: Option<String>,
    pub passives: Vec<Passive>,
    /// Always empty (see the module docs).
    pub skills: Vec<serde_json::Value>,
    /// Always empty (see the module docs).
    pub inventory_slots: Vec<serde_json::Value>,
}

/// One allocated passive.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Passive {
    /// GGG's string id of the node ([`crate::tree::Node::game_id`]).
    pub id: String,
    /// 0 = main tree, 1 or 2 = allocated to that weapon set.
    pub weapon_set: u32,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum BuildFileError {
    #[error("the build has no passive tree")]
    NoTree,
    #[error("the passive tree data has no game ids for the build's passives")]
    NoGameIds,
}

impl BuildFile {
    /// The `.build` for the build's selected tree spec. Nodes the tree data does not know
    /// (or knows without a game id) are left out.
    pub fn from_build(build: &Build, tree: &TreeData) -> Result<Self, BuildFileError> {
        let spec = build.active_tree_spec().ok_or(BuildFileError::NoTree)?;
        let mut ascendancies = BTreeSet::new();
        let mut passives = Vec::new();
        let mut nodes: Vec<u32> = spec.nodes.clone();
        nodes.sort_unstable();
        nodes.dedup();
        for id in nodes {
            let Some(node) = tree.node(id) else { continue };
            // The ascendancy counts even when the node itself can't be written.
            if let Some(asc) = &node.ascendancy {
                ascendancies.insert(asc.clone());
            }
            if node.game_id.is_empty() {
                continue;
            }
            let weapon_set = spec
                .weapon_sets
                .iter()
                .find(|(_, ids)| ids.contains(&id))
                .map(|(set, _)| *set)
                .unwrap_or(0);
            passives.push(Passive {
                id: node.game_id.clone(),
                weapon_set,
            });
        }
        if passives.is_empty() {
            return Err(BuildFileError::NoGameIds);
        }
        Ok(BuildFile {
            name: build_name(build),
            ascendancy: ascendancies.into_iter().next(),
            passives,
            skills: Vec::new(),
            inventory_slots: Vec::new(),
        })
    }

    /// The file's text: pretty JSON, as PoB writes it (indented).
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        text.push('\n');
        text
    }

    /// File name for the Save dialog: the build name without characters Windows refuses,
    /// plus `.build`.
    pub fn file_name(&self) -> String {
        format!("{}.{EXTENSION}", safe_file_stem(&self.name))
    }
}

/// "Witchhunter Sorcery Ward": ascendancy (else class) and main skill; PoB codes carry no
/// build name.
fn build_name(build: &Build) -> String {
    let summary = build.summary();
    let who = summary.ascendancy.or(summary.class_name);
    let parts: Vec<String> = [who, summary.main_skill]
        .into_iter()
        .flatten()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        "exiled build".into()
    } else {
        parts.join(" ")
    }
}

/// Replaces `\ / : * ? " < > |` and control characters with `-` (as PoB's exporter does),
/// trims dots and spaces at the ends, and caps the length.
pub fn safe_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem: String = trimmed.chars().take(100).collect();
    if stem.is_empty() {
        "Unnamed".into()
    } else {
        stem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_names() {
        assert_eq!(safe_file_stem("Witch: Fire/Ice?"), "Witch- Fire-Ice-");
        assert_eq!(safe_file_stem("  ..  "), "Unnamed");
        assert_eq!(safe_file_stem("a\tb"), "a-b");
        assert_eq!(safe_file_stem(&"x".repeat(300)).len(), 100);
    }

    #[test]
    fn ascendancy_from_a_node_without_game_id() {
        use crate::tree::{Node, NodeKind};
        let node = |game_id: &str, ascendancy: Option<&str>| Node {
            name: "n".into(),
            kind: NodeKind::Small,
            ascendancy: ascendancy.map(str::to_string),
            class_start: Vec::new(),
            links: Vec::new(),
            tags: Vec::new(),
            game_id: game_id.into(),
        };
        let tree = TreeData {
            schema: crate::tree::SCHEMA_VERSION,
            game_version: "test".into(),
            source: "test".into(),
            classes: Vec::new(),
            nodes: [(1, node("a", None)), (2, node("", Some("Tester1")))]
                .into_iter()
                .collect(),
        };
        let xml = r#"<PathOfBuilding2><Build level="10" className="Tester"/>
            <Tree><Spec classId="0" nodes="1,2"/></Tree></PathOfBuilding2>"#;
        let build = build::parse_xml(xml).unwrap();
        let file = BuildFile::from_build(&build, &tree).unwrap();
        assert_eq!(file.ascendancy.as_deref(), Some("Tester1"));
        assert_eq!(file.passives.len(), 1);
    }
}
