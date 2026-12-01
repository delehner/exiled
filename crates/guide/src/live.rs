//! Telling the passive ids of the game log apart (`passive-tree-from-log`): the log writes
//! the same line for the character tree and the atlas tree, and the passive tree data of
//! the guide has the character tree only, with GGG's string ids ([`Node::game_id`]).

use std::collections::HashMap;

use build::{Change, Kind};

use crate::tree::TreeData;

/// Maps log passive ids to PoB node ids.
pub struct Classifier {
    by_id: HashMap<String, u32>,
    /// Names that belong to exactly one node (for an id the data does not know).
    by_name: HashMap<String, u32>,
    has_tree: bool,
}

impl Classifier {
    /// Without tree data only the atlas ids can be told apart.
    pub fn new(tree: Option<&TreeData>) -> Self {
        let mut by_id = HashMap::new();
        let mut names: HashMap<String, Option<u32>> = HashMap::new();
        for (id, node) in tree.iter().flat_map(|t| t.nodes.iter()) {
            if !node.game_id.is_empty() {
                by_id.insert(node.game_id.clone(), *id);
            }
            names
                .entry(node.name.trim().to_owned())
                .and_modify(|n| *n = None)
                .or_insert(Some(*id));
        }
        Self {
            by_id,
            by_name: names
                .into_iter()
                .filter_map(|(name, id)| Some((name, id?)))
                .collect(),
            has_tree: tree.is_some(),
        }
    }

    /// Whether the log's passive is a node of the character tree.
    ///
    /// The id decides. An id the data does not have is an atlas passive (the atlas ids
    /// start with `Atlas`), or, when the name belongs to exactly one character node, that
    /// node under an id the data renamed. Anything else with tree data is not in the
    /// character tree; without tree data it stays [`Kind::Unknown`].
    pub fn kind(&self, change: &Change) -> Kind {
        if let Some(id) = self.by_id.get(&change.id) {
            return Kind::Node(*id);
        }
        if change.id.starts_with("Atlas") {
            return Kind::Atlas;
        }
        if !self.has_tree {
            return Kind::Unknown;
        }
        self.by_name
            .get(change.name.trim())
            .map_or(Kind::Atlas, |id| Kind::Node(*id))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::tree::{Node, NodeKind};

    fn node(name: &str, game_id: &str) -> Node {
        Node {
            name: name.into(),
            kind: NodeKind::Small,
            ascendancy: None,
            class_start: Vec::new(),
            links: Vec::new(),
            tags: Vec::new(),
            game_id: game_id.into(),
        }
    }

    fn tree() -> TreeData {
        TreeData {
            schema: crate::tree::SCHEMA_VERSION,
            game_version: "0.0.0".into(),
            source: "synthetic".into(),
            classes: Vec::new(),
            nodes: BTreeMap::from([
                (10, node("Careful Aim", "ranged31")),
                (11, node("Attribute", "dex1")),
                (12, node("Attribute", "dex2")),
            ]),
        }
    }

    fn change(id: &str, name: &str) -> Change {
        Change {
            allocate: true,
            id: id.into(),
            name: name.into(),
            at: String::new(),
        }
    }

    #[test]
    fn the_id_finds_the_character_node() {
        let c = Classifier::new(Some(&tree()));
        assert_eq!(c.kind(&change("ranged31", "Careful Aim")), Kind::Node(10));
        assert_eq!(c.kind(&change("dex2", "Attribute")), Kind::Node(12));
    }

    #[test]
    fn atlas_ids_are_not_character_passives() {
        let c = Classifier::new(Some(&tree()));
        assert_eq!(
            c.kind(&change("AtlasRitualNotable1", "Careful Aim")),
            Kind::Atlas
        );
        // An id the data does not know and a name that is not unique or not there.
        assert_eq!(c.kind(&change("other9", "Attribute")), Kind::Atlas);
        assert_eq!(c.kind(&change("other9", "Nothing Like It")), Kind::Atlas);
    }

    #[test]
    fn a_renamed_id_with_a_unique_name_still_matches() {
        let c = Classifier::new(Some(&tree()));
        assert_eq!(
            c.kind(&change("ranged31_new", "Careful Aim ")),
            Kind::Node(10)
        );
    }

    #[test]
    fn without_tree_data_only_the_atlas_is_told_apart() {
        let c = Classifier::new(None);
        assert_eq!(c.kind(&change("AtlasAbyssSmall3", "Whatever")), Kind::Atlas);
        assert_eq!(c.kind(&change("ranged31", "Careful Aim")), Kind::Unknown);
    }
}
