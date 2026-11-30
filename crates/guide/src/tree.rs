//! The passive tree data the guide orders passives with.
//!
//! Source: Grinding Gear Games' official export,
//! <https://github.com/grindinggear/poe2-skilltree-export> (`data.json`, pinned commit in
//! `data/passive-tree/manifest.json`). Research and license notes:
//! `docs/research/passive-tree-data.md`. Nothing here comes from Path of Building.
//!
//! The repository keeps only the generator ([`from_ggg_export`], run by the
//! `gen-passive-tree` binary) and the manifest with the hashes; the generated file is
//! published under `https://exiled.denilsonlehner.com/updates/data/passive-tree/` by the
//! release workflow, and the app checks its SHA-256 against the manifest compiled into it
//! ([`TreeData::from_verified_bytes`]) before using it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Version of [`TreeData`]'s JSON layout. A layout change bumps it, and the generated file
/// gets a new name (its hash changes too). 2: node [`Node::tags`] and [`Node::game_id`].
pub const SCHEMA_VERSION: u32 = 2;

/// Base URL the release workflow publishes the generated tree data under.
pub const PUBLISH_BASE_URL: &str = "https://exiled.denilsonlehner.com/updates/data/passive-tree/";

#[derive(Debug, thiserror::Error)]
pub enum TreeDataError {
    #[error("passive tree data is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("passive tree data has schema {found}, expected {SCHEMA_VERSION}")]
    Schema { found: u32 },
    #[error("passive tree data does not match the pinned hash (expected {expected}, got {actual})")]
    Hash { expected: String, actual: String },
    #[error("GGG export has no `nodes` object")]
    MissingNodes,
    #[error("GGG export node `{0}` has a non-numeric id")]
    BadNodeId(String),
}

/// What a passive node is, as far as the guide cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Small,
    Attribute,
    Notable,
    Keystone,
    JewelSocket,
    Mastery,
    ClassStart,
    AscendancyStart,
}

impl NodeKind {
    /// Nodes a levelling path heads for (the small ones on the way are travel).
    pub fn is_destination(self) -> bool {
        matches!(
            self,
            NodeKind::Notable | NodeKind::Keystone | NodeKind::JewelSocket
        )
    }
}

/// One passive node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub kind: NodeKind,
    /// Ascendancy id (e.g. "Mercenary2") for ascendancy nodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy: Option<String>,
    /// Class indices (PoB's `classId`) that start at this node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_start: Vec<u32>,
    /// Connected nodes (both directions), sorted.
    pub links: Vec<u32>,
    /// What the node's stats are about, derived from GGG's stat text by the generator
    /// ([`tags_of`]): `life`, `defence`, `damage` and the damage kinds (`fire`, `attack`,
    /// `bow`, …). Sorted; the stat text itself is not kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// GGG's string id of the node (the export's `id`, e.g. "lightning14"): what the
    /// in-game Build Planner's `.build` files name passives by ([`crate::build_file`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub game_id: String,
}

impl Node {
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

/// The passive tree, reduced to what the guide needs: names, kinds and connections.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeData {
    pub schema: u32,
    /// Game version of the export (the commit message of the pinned GGG commit).
    pub game_version: String,
    /// Where the data comes from (repository and commit), for the UI and `NOTICE`.
    pub source: String,
    /// Class names by index (PoB's `classId`).
    pub classes: Vec<String>,
    pub nodes: BTreeMap<u32, Node>,
}

impl TreeData {
    /// Parses the generated JSON (schema [`SCHEMA_VERSION`]).
    pub fn from_json(bytes: &[u8]) -> Result<Self, TreeDataError> {
        let data: TreeData = serde_json::from_slice(bytes)?;
        if data.schema != SCHEMA_VERSION {
            return Err(TreeDataError::Schema { found: data.schema });
        }
        Ok(data)
    }

    /// Parses the generated JSON after checking its SHA-256 against the manifest.
    pub fn from_verified_bytes(bytes: &[u8], manifest: &Manifest) -> Result<Self, TreeDataError> {
        let actual = sha256_hex(bytes);
        if !actual.eq_ignore_ascii_case(&manifest.sha256) {
            return Err(TreeDataError::Hash {
                expected: manifest.sha256.clone(),
                actual,
            });
        }
        Self::from_json(bytes)
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// The generated file, byte for byte: compact JSON, keys in a stable order, so the same
    /// export always gives the same hash.
    pub fn to_bytes(&self) -> Result<Vec<u8>, TreeDataError> {
        let mut bytes = serde_json::to_vec(self)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

/// `data/passive-tree/manifest.json`: the pinned source and the hash of the generated file.
/// Compiled into the app, so a file from the CDN is used only when it is exactly the one
/// generated from the pinned export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub game_version: String,
    pub source: ManifestSource,
    /// File name under [`PUBLISH_BASE_URL`].
    pub file: String,
    /// SHA-256 of the generated file, lowercase hex.
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestSource {
    pub repository: String,
    pub commit: String,
    pub path: String,
    /// SHA-256 of GGG's `data.json` at that commit, lowercase hex.
    pub sha256: String,
}

impl Manifest {
    pub fn from_json(text: &str) -> Result<Self, TreeDataError> {
        let manifest: Manifest = serde_json::from_str(text)?;
        if manifest.schema != SCHEMA_VERSION {
            return Err(TreeDataError::Schema {
                found: manifest.schema,
            });
        }
        Ok(manifest)
    }

    /// Where the release workflow publishes the generated file.
    pub fn url(&self) -> String {
        format!("{PUBLISH_BASE_URL}{}", self.file)
    }
}

/// SHA-256 of `bytes` as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The generator: GGG's `data.json` → [`TreeData`]. Only names, kinds and connections are
/// kept (no stats, art or positions).
pub fn from_ggg_export(
    export: &serde_json::Value,
    game_version: &str,
    source: &str,
) -> Result<TreeData, TreeDataError> {
    let raw_nodes = export
        .get("nodes")
        .and_then(|n| n.as_object())
        .ok_or(TreeDataError::MissingNodes)?;
    let classes = export
        .get("classes")
        .and_then(|c| c.as_array())
        .map(|classes| {
            classes
                .iter()
                .map(|c| str_field(c, "name").unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default();

    let mut links: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut nodes = BTreeMap::new();
    for (key, node) in raw_nodes {
        if key == "root" {
            continue;
        }
        let id: u32 = key
            .parse()
            .map_err(|_| TreeDataError::BadNodeId(key.clone()))?;
        for direction in ["out", "in"] {
            let Some(others) = node.get(direction).and_then(|o| o.as_array()) else {
                continue;
            };
            for other in others {
                // Ids are strings in the export ("root" is the hidden centre).
                let Some(other) = other.as_str().and_then(|o| o.parse::<u32>().ok()) else {
                    continue;
                };
                if other != id {
                    links.entry(id).or_default().insert(other);
                    links.entry(other).or_default().insert(id);
                }
            }
        }
        let class_start: Vec<u32> = node
            .get("classStartIndex")
            .and_then(|c| c.as_array())
            .map(|c| {
                c.iter()
                    .filter_map(|i| i.as_u64().and_then(|i| u32::try_from(i).ok()))
                    .collect()
            })
            .unwrap_or_default();
        let ascendancy = str_field(node, "ascendancyId").map(str::to_string);
        let stats: Vec<String> = node
            .get("stats")
            .and_then(|s| s.as_array())
            .map(|s| {
                s.iter()
                    .filter_map(|l| l.as_str())
                    .map(strip_markup)
                    .collect()
            })
            .unwrap_or_default();
        let kind = if !class_start.is_empty() {
            NodeKind::ClassStart
        } else if flag(node, "isAscendancyStart") {
            NodeKind::AscendancyStart
        } else if flag(node, "isKeystone") {
            NodeKind::Keystone
        } else if flag(node, "isNotable") {
            NodeKind::Notable
        } else if flag(node, "isJewelSocket") {
            NodeKind::JewelSocket
        } else if flag(node, "isMastery") {
            NodeKind::Mastery
        } else if flag(node, "isGenericAttribute") {
            NodeKind::Attribute
        } else {
            NodeKind::Small
        };
        nodes.insert(
            id,
            Node {
                name: strip_markup(str_field(node, "name").unwrap_or_default()),
                kind,
                ascendancy,
                class_start,
                links: Vec::new(),
                tags: tags_of(&stats),
                game_id: str_field(node, "id").unwrap_or_default().to_string(),
            },
        );
    }
    for (id, node) in nodes.iter_mut() {
        if let Some(set) = links.get(id) {
            node.links = set.iter().copied().filter(|l| *l != *id).collect();
        }
    }
    // Drop links to nodes the export does not list (none today; keeps lookups total).
    let known: BTreeSet<u32> = nodes.keys().copied().collect();
    for node in nodes.values_mut() {
        node.links.retain(|l| known.contains(l));
    }
    Ok(TreeData {
        schema: SCHEMA_VERSION,
        game_version: game_version.to_string(),
        source: source.to_string(),
        classes,
        nodes,
    })
}

/// Damage kinds a stat line can be about (only counted on lines about damage).
pub const DAMAGE_KINDS: &[&str] = &[
    "physical",
    "fire",
    "cold",
    "lightning",
    "chaos",
    "elemental",
    "attack",
    "spell",
    "minion",
    "projectile",
    "melee",
    "area",
    "bow",
    "crossbow",
    "spear",
    "mace",
    "quarterstaff",
    "sword",
    "axe",
    "dagger",
    "claw",
    "flail",
    "wand",
    "staff",
    "sceptre",
    "totem",
    "trap",
    "companion",
    "ignite",
    "shock",
    "freeze",
    "bleed",
    "poison",
];

/// Tags of a node from its stat lines (markup already stripped): `life` (maximum life,
/// regeneration, recovery, leech), `defence` (armour, evasion, energy shield,
/// resistances, block, deflection, damage taken, stun and ailment thresholds; not on lines
/// that weaken enemies: penetration, exposure, curses and other enemy debuffs, armour
/// break), and on lines about dealing damage (damage, critical, attack or cast speed,
/// enemy debuffs, ailment chance) `damage` plus the [`DAMAGE_KINDS`] they name. A keyword reading, not a stat
/// model: good enough to rank notables, never shown as the node's effect.
pub fn tags_of(stats: &[String]) -> Vec<String> {
    let mut tags = BTreeSet::new();
    for line in stats {
        let line = line.to_lowercase();
        let words: Vec<&str> = line
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|w| !w.is_empty())
            .collect();
        let has_word = |stem: &str| words.iter().any(|w| w.starts_with(stem));
        if has_word("life") && !line.contains("life flask charges") {
            tags.insert("life");
        }
        // Lines that weaken enemies (penetration, exposure, curses and other enemy
        // debuffs, armour break) name resistances or armour but help the damage.
        let debuff = line.contains("penetrat")
            || has_word("exposure")
            || line.starts_with("enemies")
            || line.contains("enemy monster")
            || line.contains("of enemy")
            || line.contains("broken armour")
            || line.contains("armour break") && !line.contains("break taken")
            || words.first() == Some(&"break")
            || line.contains("hits break");
        let defensive = !debuff
            && [
                "armour",
                "evasion",
                "energy shield",
                "resistance",
                "block",
                "deflect",
                "damage taken",
                "damage from",
                "stun threshold",
                "ailment threshold",
            ]
            .iter()
            .any(|k| line.contains(k));
        if defensive {
            tags.insert("defence");
        }
        let offensive = debuff
            || [
                "damage",
                "critical",
                "attack speed",
                "cast speed",
                "penetrat",
            ]
            .iter()
            .any(|k| line.contains(k))
                && !line.contains("damage taken")
                && !line.contains("damage from")
            || ["ignite", "shock", "freeze", "bleed", "poison"]
                .iter()
                .any(|k| has_word(k) && line.contains("chance"));
        if offensive {
            tags.insert("damage");
            for kind in DAMAGE_KINDS {
                // Plurals and verb forms: "spells", "attacks", "bows", "minions".
                if has_word(kind) && !(*kind == "bow" && has_word("crossbow")) {
                    tags.insert(kind);
                }
            }
        }
    }
    tags.into_iter().map(str::to_string).collect()
}

/// GGG's text markup: `[Tag|Shown]` → `Shown`, `[Tag]` → `Tag`.
fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &rest[open + 1..open + close];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn str_field<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(|v| v.as_str())
}

fn flag(value: &serde_json::Value, key: &str) -> bool {
    value.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export() -> serde_json::Value {
        serde_json::json!({
            "tree": "Default",
            "classes": [{"name": "Warrior"}, {"name": "Witch"}],
            "nodes": {
                "root": {"out": ["10"], "in": []},
                "10": {"id": "warrior_start", "name": "WARRIOR", "classStartIndex": [0], "out": ["11"], "in": ["root"]},
                "11": {"name": "Strength", "isGenericAttribute": true, "out": ["12"], "in": ["10"]},
                "12": {"name": "Heart", "isNotable": true, "stats": ["+10 to Strength", "[Bow|Bows] deal 10% increased [Fire] Damage"], "out": [], "in": ["11"]},
                "20": {"name": "Titan", "isAscendancyStart": true, "ascendancyId": "Warrior1", "out": ["21"], "in": []},
                "21": {"name": "Giant", "isNotable": true, "ascendancyId": "Warrior1", "out": [], "in": ["20"]}
            }
        })
    }

    #[test]
    fn converts_kinds_links_and_drops_root() {
        let tree = from_ggg_export(&export(), "0.5.5", "test").unwrap();
        assert_eq!(tree.classes, ["Warrior", "Witch"]);
        assert!(!tree.nodes.contains_key(&0));
        let start = tree.node(10).unwrap();
        assert_eq!(start.kind, NodeKind::ClassStart);
        assert_eq!(start.class_start, [0]);
        assert_eq!(start.game_id, "warrior_start");
        assert_eq!(tree.node(11).unwrap().game_id, "");
        assert_eq!(start.links, [11]);
        assert_eq!(tree.node(11).unwrap().kind, NodeKind::Attribute);
        assert_eq!(tree.node(11).unwrap().links, [10, 12]);
        assert_eq!(tree.node(12).unwrap().kind, NodeKind::Notable);
        assert_eq!(tree.node(12).unwrap().tags, ["bow", "damage", "fire"]);
        assert!(tree.node(11).unwrap().tags.is_empty());
        assert_eq!(tree.node(20).unwrap().kind, NodeKind::AscendancyStart);
        assert_eq!(
            tree.node(21).unwrap().ascendancy.as_deref(),
            Some("Warrior1")
        );
    }

    #[test]
    fn tags_from_stat_lines() {
        let tags =
            |lines: &[&str]| tags_of(&lines.iter().map(|l| l.to_string()).collect::<Vec<_>>());
        assert_eq!(tags(&["+30 to maximum Life"]), ["life"]);
        assert_eq!(tags(&["+10% to Fire Resistance"]), ["defence"]);
        assert_eq!(
            tags(&["20% increased Armour", "5% reduced Damage taken from Hits"]),
            ["defence"]
        );
        assert_eq!(
            tags(&["Spells deal 15% increased Cold Damage"]),
            ["cold", "damage", "spell"]
        );
        assert_eq!(
            tags(&["Crossbow Attacks have 10% increased Attack Speed"]),
            ["attack", "crossbow", "damage"]
        );
        assert_eq!(
            tags(&["15% increased chance to Shock"]),
            ["damage", "shock"]
        );
        // Offensive lines that name resistances or armour are not defence.
        let cases: &[(&str, &[&str])] = &[
            ("Damage Penetrates 15% Fire Resistance", &["damage", "fire"]),
            (
                "Attack Damage Penetrates 15% of Enemy Elemental Resistances",
                &["attack", "damage", "elemental"],
            ),
            (
                "Enemies Frozen by you have -8% to Cold Resistance",
                &["cold", "damage"],
            ),
            (
                "Exposure you inflict lowers Resistances by an additional 5%",
                &["damage"],
            ),
            (
                "Enemies you Curse have -3% to Chaos Resistance",
                &["chaos", "damage"],
            ),
            ("Break 25% increased Armour", &["damage"]),
            ("100% increased Armour Break Duration", &["damage"]),
            (
                "Fully Broken Armour you inflict also increases Fire Damage taken from Hits",
                &["damage", "fire"],
            ),
            (
                "Hits have 15% chance to treat Enemy Monster Elemental Resistance values as inverted",
                &["damage", "elemental"],
            ),
            // Still defence.
            ("25% reduced Armour Break taken", &["defence"]),
            (
                "30% increased Evasion Rating if you have Hit an Enemy Recently",
                &["defence"],
            ),
        ];
        for (line, want) in cases {
            assert_eq!(tags(&[line]), *want, "{line}");
        }
        assert_eq!(tags(&["Life Flask Charges gained 10% faster"]).len(), 0);
        assert_eq!(tags(&["10% increased Movement Speed"]).len(), 0);
    }

    #[test]
    fn strips_markup_from_names() {
        assert_eq!(strip_markup("[Jewel] Socket"), "Jewel Socket");
        assert_eq!(strip_markup("[Hit|Hits] against you"), "Hits against you");
        assert_eq!(strip_markup("Plain"), "Plain");
        assert_eq!(strip_markup("Broken [tag"), "Broken [tag");
    }

    #[test]
    fn output_is_deterministic_and_round_trips() {
        let a = from_ggg_export(&export(), "0.5.5", "test").unwrap();
        let b = from_ggg_export(&export(), "0.5.5", "test").unwrap();
        let bytes = a.to_bytes().unwrap();
        assert_eq!(bytes, b.to_bytes().unwrap());
        assert_eq!(TreeData::from_json(&bytes).unwrap(), a);
    }

    #[test]
    fn rejects_a_file_that_does_not_match_the_manifest() {
        let bytes = from_ggg_export(&export(), "0.5.5", "test")
            .unwrap()
            .to_bytes()
            .unwrap();
        let mut manifest = Manifest {
            schema: SCHEMA_VERSION,
            game_version: "0.5.5".into(),
            source: ManifestSource {
                repository: "r".into(),
                commit: "c".into(),
                path: "data.json".into(),
                sha256: "0".into(),
            },
            file: "f.json".into(),
            sha256: sha256_hex(&bytes),
            size: bytes.len() as u64,
        };
        assert!(TreeData::from_verified_bytes(&bytes, &manifest).is_ok());
        manifest.sha256 = sha256_hex(b"something else");
        assert!(matches!(
            TreeData::from_verified_bytes(&bytes, &manifest),
            Err(TreeDataError::Hash { .. })
        ));
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(matches!(
            from_ggg_export(&serde_json::json!({}), "v", "s"),
            Err(TreeDataError::MissingNodes)
        ));
        assert!(matches!(
            from_ggg_export(&serde_json::json!({"nodes": {"abc": {}}}), "v", "s"),
            Err(TreeDataError::BadNodeId(_))
        ));
        assert!(TreeData::from_json(b"not json").is_err());
        assert!(matches!(
            TreeData::from_json(
                br#"{"schema":99,"game_version":"","source":"","classes":[],"nodes":{}}"#
            ),
            Err(TreeDataError::Schema { found: 99 })
        ));
    }

    #[test]
    fn manifest_url() {
        let manifest =
            Manifest::from_json(include_str!("../../../data/passive-tree/manifest.json")).unwrap();
        assert!(manifest.url().starts_with(PUBLISH_BASE_URL));
        assert_eq!(manifest.sha256.len(), 64);
        assert_eq!(manifest.source.sha256.len(), 64);
    }
}
