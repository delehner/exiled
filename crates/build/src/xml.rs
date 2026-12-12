//! `<PathOfBuilding2>` XML → [`Build`]. Unknown elements and attributes are ignored so newer
//! PoB versions keep working; malformed numbers in the fields we use are errors.

use std::collections::BTreeMap;
use std::str::FromStr;

use roxmltree::{Document, Node, ParsingOptions};

use crate::item_text;
use crate::model::*;
use crate::{DecodeError, MAX_XML_LEN};

/// Upper bound on XML nodes; with the byte limit this keeps the DOM small. A large real
/// build has a few thousand nodes.
const MAX_NODES: u32 = 200_000;

pub(crate) fn parse(xml: &str) -> Result<Build, DecodeError> {
    debug_assert!(xml.len() <= MAX_XML_LEN);
    // DTDs stay disabled (the default), so entity-expansion bombs are rejected.
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    let doc = Document::parse_with_options(xml, options)?;
    let root = doc.root_element();
    if root.tag_name().name() != "PathOfBuilding2" {
        return Err(DecodeError::WrongRoot(root.tag_name().name().to_string()));
    }

    let build = child(root, "Build").ok_or(DecodeError::MissingBuild)?;
    Ok(Build {
        level: num_attr(build, "level")?,
        class_name: str_attr(build, "className"),
        ascendancy: str_attr(build, "ascendClassName").filter(|a| a != "None"),
        target_version: str_attr(build, "targetVersion"),
        main_socket_group: lenient_num_attr(build, "mainSocketGroup"),
        tree: child(root, "Tree")
            .map(parse_tree)
            .transpose()?
            .unwrap_or_default(),
        skills: child(root, "Skills")
            .map(parse_skills)
            .transpose()?
            .unwrap_or_default(),
        items: child(root, "Items")
            .map(parse_items)
            .transpose()?
            .unwrap_or_default(),
        config: child(root, "Config")
            .map(parse_config)
            .transpose()?
            .unwrap_or_default(),
    })
}

fn parse_tree(tree: Node) -> Result<Tree, DecodeError> {
    let specs = children(tree, "Spec")
        .map(parse_spec)
        .collect::<Result<_, _>>()?;
    Ok(Tree {
        active_spec: num_attr(tree, "activeSpec")?,
        specs,
    })
}

fn parse_spec(spec: Node) -> Result<TreeSpec, DecodeError> {
    let mut weapon_sets = BTreeMap::new();
    let mut jewel_sockets = BTreeMap::new();
    let mut url = None;
    for node in spec.children().filter(Node::is_element) {
        let name = node.tag_name().name();
        if let Some(set) = name.strip_prefix("WeaponSet") {
            if let Ok(set) = set.parse::<u32>() {
                weapon_sets.insert(set, id_list(node, "nodes")?);
            }
        } else if name == "Sockets" {
            for socket in children(node, "Socket") {
                let node_id = num_attr(socket, "nodeId")?;
                let item_id = num_attr(socket, "itemId")?;
                if let (Some(node_id), Some(item_id)) = (node_id, item_id)
                    && item_id > 0
                {
                    jewel_sockets.insert(node_id, item_id);
                }
            }
        } else if name == "URL" {
            url = node
                .text()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(String::from);
        }
    }
    Ok(TreeSpec {
        title: str_attr(spec, "title"),
        tree_version: str_attr(spec, "treeVersion"),
        class_id: num_attr(spec, "classId")?,
        ascend_class_id: num_attr(spec, "ascendClassId")?,
        nodes: id_list(spec, "nodes")?,
        weapon_sets,
        jewel_sockets,
        url,
    })
}

fn parse_skills(skills: Node) -> Result<Skills, DecodeError> {
    let mut sets: Vec<SkillSet> = children(skills, "SkillSet")
        .map(|set| {
            Ok(SkillSet {
                id: num_attr(set, "id")?.unwrap_or(1),
                title: str_attr(set, "title"),
                groups: children(set, "Skill")
                    .map(parse_group)
                    .collect::<Result<_, DecodeError>>()?,
            })
        })
        .collect::<Result<_, DecodeError>>()?;

    // Old format: <Skill> directly under <Skills>, without skill sets.
    let legacy: Vec<SkillGroup> = children(skills, "Skill")
        .map(parse_group)
        .collect::<Result<_, _>>()?;
    if sets.is_empty() && !legacy.is_empty() {
        sets.push(SkillSet {
            id: 1,
            title: None,
            groups: legacy,
        });
    }

    Ok(Skills {
        active_skill_set: num_attr(skills, "activeSkillSet")?,
        sets,
    })
}

fn parse_group(group: Node) -> Result<SkillGroup, DecodeError> {
    let gems = children(group, "Gem")
        .map(|gem| {
            let skill_id = str_attr(gem, "skillId");
            let gem_id = str_attr(gem, "gemId");
            let support = gem_id.as_deref().is_some_and(|id| {
                id.rsplit('/')
                    .next()
                    .is_some_and(|l| l.starts_with("SupportGem"))
            }) || skill_id
                .as_deref()
                .is_some_and(|id| id.starts_with("Support"));
            Ok(Gem {
                // Non-gem skills (e.g. "EnemyExplode" from the config) have an empty name.
                name: str_attr(gem, "nameSpec")
                    .or_else(|| skill_id.clone())
                    .unwrap_or_default(),
                skill_id,
                gem_id,
                level: lenient_num_attr(gem, "level"),
                quality: lenient_num_attr(gem, "quality"),
                // PoB: a missing `enabled` means enabled.
                enabled: attr(gem, "enabled").is_none_or(|v| v == "true"),
                support,
            })
        })
        .collect::<Result<_, DecodeError>>()?;
    Ok(SkillGroup {
        label: str_attr(group, "label"),
        slot: str_attr(group, "slot"),
        source: str_attr(group, "source"),
        // PoB: older files used `active` instead of `enabled`.
        enabled: attr(group, "enabled") == Some("true") || attr(group, "active") == Some("true"),
        main_active_skill: lenient_num_attr(group, "mainActiveSkill"),
        gems,
    })
}

fn parse_items(items_node: Node) -> Result<Items, DecodeError> {
    let mut items = BTreeMap::new();
    for item in children(items_node, "Item") {
        let Some(id) = num_attr(item, "id")? else {
            continue;
        };
        // The item text is the element's text; <ModRange> children are legacy.
        let raw: String = item
            .children()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect::<String>()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let variants = item_text::VariantAttrs {
            variant: lenient_num_attr(item, "variant"),
            alt: [
                "variantAlt",
                "variantAlt2",
                "variantAlt3",
                "variantAlt4",
                "variantAlt5",
            ]
            .into_iter()
            .filter_map(|name| lenient_num_attr(item, name))
            .collect(),
        };
        let parsed = item_text::to_game_text(&raw, &variants).and_then(|converted| {
            let mut parsed = item_parser::parse(&converted.text).ok()?;
            if !converted.has_item_level {
                parsed.item_level = None;
            }
            Some(parsed)
        });
        items.insert(id, BuildItem { id, raw, parsed });
    }

    let sets = children(items_node, "ItemSet")
        .map(|set| {
            let slots = children(set, "Slot")
                .map(|slot| {
                    Ok(match (str_attr(slot, "name"), num_attr(slot, "itemId")?) {
                        (Some(name), Some(item_id)) if item_id > 0 => {
                            Some(SlotItem { name, item_id })
                        }
                        _ => None,
                    })
                })
                .collect::<Result<Vec<_>, DecodeError>>()?
                .into_iter()
                .flatten()
                .collect();
            Ok(ItemSet {
                id: num_attr(set, "id")?.unwrap_or(1),
                title: str_attr(set, "title"),
                slots,
            })
        })
        .collect::<Result<_, DecodeError>>()?;

    Ok(Items {
        active_item_set: num_attr(items_node, "activeItemSet")?,
        items,
        sets,
    })
}

fn parse_config(config: Node) -> Result<Config, DecodeError> {
    let sets = children(config, "ConfigSet")
        .map(|set| {
            Ok(ConfigSet {
                id: num_attr(set, "id")?.unwrap_or(1),
                title: str_attr(set, "title"),
                inputs: config_inputs(set)?,
            })
        })
        .collect::<Result<Vec<_>, DecodeError>>()?;

    // Old format: <Input> directly under <Config>.
    let mut sets = sets;
    if sets.is_empty() && children(config, "Input").next().is_some() {
        sets.push(ConfigSet {
            id: 1,
            title: None,
            inputs: config_inputs(config)?,
        });
    }

    Ok(Config {
        active_config_set: num_attr(config, "activeConfigSet")?,
        sets,
    })
}

fn config_inputs(parent: Node) -> Result<BTreeMap<String, ConfigValue>, DecodeError> {
    let mut inputs = BTreeMap::new();
    for input in children(parent, "Input") {
        let Some(name) = str_attr(input, "name") else {
            continue;
        };
        let value = if let Some(n) = num_attr::<f64>(input, "number")? {
            ConfigValue::Number(n)
        } else if let Some(b) = attr(input, "boolean") {
            ConfigValue::Boolean(b == "true")
        } else if let Some(s) = attr(input, "string") {
            ConfigValue::String(s.to_string())
        } else {
            continue;
        };
        inputs.insert(name, value);
    }
    Ok(inputs)
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    children(node, name).next()
}

fn children<'a, 'i>(node: Node<'a, 'i>, name: &str) -> impl Iterator<Item = Node<'a, 'i>> {
    let name = name.to_string();
    node.children()
        .filter(move |n| n.is_element() && n.tag_name().name() == name)
}

/// Attribute value, treating Lua's `tostring(nil)` ("nil") as absent.
fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute(name).filter(|v| *v != "nil")
}

fn str_attr(node: Node, name: &str) -> Option<String> {
    attr(node, name)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
}

fn num_attr<T: FromStr>(node: Node, name: &'static str) -> Result<Option<T>, DecodeError> {
    match attr(node, name).map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => v.parse().map(Some).map_err(|_| invalid(node, name, v)),
    }
}

/// Like [`num_attr`] for secondary fields (gem level, quality...): a malformed value is
/// read as absent instead of failing the whole build.
fn lenient_num_attr<T: FromStr>(node: Node, name: &str) -> Option<T> {
    attr(node, name).and_then(|v| v.trim().parse().ok())
}

/// Comma-separated node ids, e.g. `nodes="123,456"`.
fn id_list(node: Node, name: &'static str) -> Result<Vec<u32>, DecodeError> {
    let Some(value) = attr(node, name) else {
        return Ok(Vec::new());
    };
    value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| v.parse().map_err(|_| invalid(node, name, value)))
        .collect()
}

fn invalid(node: Node, attribute: &'static str, value: &str) -> DecodeError {
    DecodeError::InvalidAttribute {
        element: node.tag_name().name().to_string(),
        attribute,
        value: value.chars().take(64).collect(),
    }
}
