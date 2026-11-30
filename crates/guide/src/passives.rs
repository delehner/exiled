//! Passive steps: PoB's tree specs are the levelling stages; within a stage the new nodes
//! are allocated as connected paths from what is already allocated (the class start
//! first), one step per notable, keystone or jewel socket with the travel nodes on the
//! way. The next destination is the one worth most per point spent ([`Focus`]): life and
//! defence, and the main skill's damage, before the rest; keystones when close. Without
//! tree data, one unordered step per stage.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use build::{Build, TreeSpec};
use domain::{GuideStep, GuideStepKind, Text};

use crate::title::{self, TitleHint};
use crate::tree::{DAMAGE_KINDS, Node, NodeKind, TreeData};

/// Shown in the step text when the nodes cannot be ordered or named.
pub const NO_TREE_LABEL: &str = "order and names unknown: passive tree data not loaded";

/// One run of nodes to allocate, in order.
struct Chunk {
    nodes: Vec<u32>,
    /// The notable, keystone or jewel socket the run heads for.
    destination: Option<u32>,
    /// Not connected to the allocated tree in the data (order unknown).
    unordered: bool,
}

/// How the guide estimates the level a passive point is spent at.
struct LevelScale {
    /// Build level, the end of the last stage.
    build_level: u32,
    /// Main-tree points the stages add in total.
    total_points: usize,
}

impl LevelScale {
    /// Level at which `points` main-tree points have been spent, spread evenly between
    /// level 1 and the build level (campaign quest points make it earlier, not later).
    fn estimate(&self, points: usize) -> u32 {
        if self.total_points == 0 {
            return 1;
        }
        let span = u64::from(self.build_level.saturating_sub(1));
        let level = 1 + (points as u64 * span).div_ceil(self.total_points as u64);
        u32::try_from(level).unwrap_or(100).min(100)
    }
}

fn interpolate(from: u32, to: u32, done: usize, total: usize) -> u32 {
    if total == 0 || to <= from {
        return to.max(from);
    }
    let span = u64::from(to - from);
    from + u32::try_from((done as u64 * span).div_ceil(total as u64)).unwrap_or(0)
}

pub fn steps(build: &Build, tree: Option<&TreeData>) -> Vec<GuideStep> {
    let specs = &build.tree.specs;
    if specs.is_empty() {
        return Vec::new();
    }
    let is_ascendancy = |id: &u32| {
        tree.and_then(|t| t.node(*id))
            .is_some_and(|n| n.ascendancy.is_some())
    };
    // Points per stage on the main tree (what the level estimate spreads).
    let mut previous: BTreeSet<u32> = BTreeSet::new();
    let mut added_per_stage = Vec::new();
    for spec in specs {
        let current: BTreeSet<u32> = spec.nodes.iter().copied().collect();
        let added = current
            .difference(&previous)
            .filter(|id| !is_ascendancy(id))
            .count();
        added_per_stage.push(added);
        previous = current;
    }
    let total_points: usize = added_per_stage.iter().sum();
    let scale = LevelScale {
        build_level: build
            .level
            .filter(|l| (1..=100).contains(l))
            .unwrap_or_else(|| u32::try_from(total_points + 1).unwrap_or(100).min(100)),
        total_points,
    };

    let focus = tree.map(|tree| Focus::of(build, tree)).unwrap_or_default();
    let mut out = Vec::new();
    let mut previous: BTreeSet<u32> = BTreeSet::new();
    let mut previous_end: Option<u32> = None;
    let mut spent = 0usize;
    for (index, spec) in specs.iter().enumerate() {
        let hint = title::parse(spec.title.as_deref());
        let current: BTreeSet<u32> = spec.nodes.iter().copied().collect();
        let stage = Stage {
            index,
            spec,
            hint,
            start_level: previous_end.unwrap_or(1),
            stage_points: added_per_stage[index],
            spent_before: spent,
        };
        let removed: Vec<u32> = previous.difference(&current).copied().collect();
        if !removed.is_empty() {
            out.push(GuideStep {
                id: format!("p{index}-respec"),
                level: hint.start.or(previous_end),
                act: hint.act,
                kind: GuideStepKind::Note,
                text: format!(
                    "{}: refund {} passive point{}{}",
                    stage.name(),
                    removed.len(),
                    plural(removed.len()),
                    names_suffix(tree, &removed)
                ),
                message: Some(
                    Text::new("guide_refund", &[("count", removed.len().to_string())])
                        .with("stage", stage.name_text())
                        .with("names", names_text(tree, &removed)),
                ),
            });
        }
        let added: BTreeSet<u32> = current.difference(&previous).copied().collect();
        match tree {
            Some(tree) => {
                let kept: BTreeSet<u32> = previous.intersection(&current).copied().collect();
                out.extend(stage.ordered(tree, &focus, &kept, &added, &scale))
            }
            None => out.extend(stage.unordered(&added, &scale)),
        }
        spent += stage.stage_points;
        previous_end = hint
            .end
            .or(Some(stage.level_at(stage.stage_points, &scale)));
        previous = current;
    }
    out
}

struct Stage<'a> {
    index: usize,
    spec: &'a TreeSpec,
    hint: TitleHint,
    start_level: u32,
    stage_points: usize,
    spent_before: usize,
}

impl Stage<'_> {
    fn name(&self) -> String {
        match self.spec.title.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => format!("Tree \"{t}\""),
            _ => format!("Tree {}", self.index + 1),
        }
    }

    fn name_text(&self) -> Text {
        match self.spec.title.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => Text::new("guide_tree_named", &[("title", t.to_string())]),
            _ => Text::new("guide_tree_n", &[("n", (self.index + 1).to_string())]),
        }
    }

    /// Level after spending `points` of this stage's main-tree points.
    fn level_at(&self, points: usize, scale: &LevelScale) -> u32 {
        match self.hint.end {
            Some(end) => interpolate(self.start_level, end, points, self.stage_points),
            None => scale.estimate(self.spent_before + points),
        }
    }

    fn unordered(&self, added: &BTreeSet<u32>, scale: &LevelScale) -> Vec<GuideStep> {
        if added.is_empty() {
            return Vec::new();
        }
        vec![GuideStep {
            id: format!("p{}-all", self.index),
            level: Some(self.level_at(self.stage_points, scale)),
            act: self.hint.act,
            kind: GuideStepKind::Passives {
                nodes: added.iter().copied().collect(),
            },
            text: format!(
                "{}: allocate {} passive point{} ({NO_TREE_LABEL})",
                self.name(),
                added.len(),
                plural(added.len())
            ),
            message: Some(
                Text::new(
                    "guide_allocate_no_tree",
                    &[("count", added.len().to_string())],
                )
                .with("stage", self.name_text()),
            ),
        }]
    }

    fn ordered(
        &self,
        tree: &TreeData,
        focus: &Focus,
        kept: &BTreeSet<u32>,
        added: &BTreeSet<u32>,
        scale: &LevelScale,
    ) -> Vec<GuideStep> {
        let kind_of = |id: &u32| tree.node(*id).map(|n| n.kind);
        let in_ascendancy = |id: &u32| tree.node(*id).is_some_and(|n| n.ascendancy.is_some());
        let free = |id: &u32| {
            matches!(
                kind_of(id),
                Some(NodeKind::ClassStart | NodeKind::AscendancyStart)
            )
        };

        // Main tree, from the class start (and what the previous stage had).
        let class_starts: BTreeSet<u32> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.kind == NodeKind::ClassStart)
            .filter(|(_, n)| {
                self.spec
                    .class_id
                    .is_none_or(|class| n.class_start.contains(&class))
            })
            .map(|(id, _)| *id)
            .collect();
        let main_targets: BTreeSet<u32> = added
            .iter()
            .filter(|id| !in_ascendancy(id) && !free(id))
            .copied()
            .collect();
        let mut seeds: BTreeSet<u32> = kept
            .iter()
            .filter(|id| !in_ascendancy(id))
            .copied()
            .collect();
        seeds.extend(&class_starts);
        let main = order(tree, focus, &main_targets, &seeds);

        let mut out = Vec::new();
        let mut done = 0usize;
        for chunk in &main {
            done += chunk.nodes.len();
            let (text, message) = if chunk.unordered {
                (
                    format!(
                        "Allocate {} passive point{} (not connected in the tree data, order unknown){}",
                        chunk.nodes.len(),
                        plural(chunk.nodes.len()),
                        names_suffix(Some(tree), &chunk.nodes)
                    ),
                    Text::new(
                        "guide_allocate_unconnected",
                        &[("count", chunk.nodes.len().to_string())],
                    )
                    .with("names", names_text(Some(tree), &chunk.nodes)),
                )
            } else {
                (chunk_text(tree, chunk), chunk_message(tree, chunk))
            };
            out.push(GuideStep {
                id: chunk_id('p', self.index, chunk),
                level: Some(self.level_at(done, scale)),
                act: self.hint.act,
                kind: GuideStepKind::Passives {
                    nodes: chunk.nodes.clone(),
                },
                text,
                message: Some(message),
            });
        }

        // Ascendancy: from the ascendancy start, one step per notable.
        let asc_targets: BTreeSet<u32> = added
            .iter()
            .filter(|id| in_ascendancy(id) && !free(id))
            .copied()
            .collect();
        if !asc_targets.is_empty() {
            let mut seeds: BTreeSet<u32> = kept
                .iter()
                .filter(|id| in_ascendancy(id))
                .copied()
                .collect();
            seeds.extend(
                tree.nodes
                    .iter()
                    .filter(|(_, n)| n.kind == NodeKind::AscendancyStart)
                    .map(|(id, _)| *id),
            );
            for chunk in &order(tree, focus, &asc_targets, &seeds) {
                out.push(GuideStep {
                    id: chunk_id('a', self.index, chunk),
                    level: self.hint.end,
                    act: self.hint.act,
                    kind: GuideStepKind::Ascendancy {
                        nodes: chunk.nodes.clone(),
                    },
                    text: format!("Ascendancy: {}", chunk_text(tree, chunk)),
                    message: Some(
                        Text::new("guide_ascendancy", &[]).with("step", chunk_message(tree, chunk)),
                    ),
                });
            }
        }
        out
    }
}

/// Step id of a chunk, stable when the order changes: the stage and the node the step
/// heads for (`p0-n12345`), else its first node (`p0-t12345`, travel only), else `p0-u`
/// (the unordered rest of a stage).
fn chunk_id(prefix: char, stage: usize, chunk: &Chunk) -> String {
    match (chunk.unordered, chunk.destination, chunk.nodes.first()) {
        (true, _, _) | (false, None, None) => format!("{prefix}{stage}-u"),
        (false, Some(dest), _) => format!("{prefix}{stage}-n{dest}"),
        (false, None, Some(first)) => format!("{prefix}{stage}-t{first}"),
    }
}

fn chunk_text(tree: &TreeData, chunk: &Chunk) -> String {
    let count = chunk.nodes.len();
    match chunk.destination.and_then(|d| tree.node(d)) {
        Some(node) if node.kind == NodeKind::JewelSocket => {
            format!("Allocate a jewel socket ({count} point{})", plural(count))
        }
        Some(node) if !node.name.is_empty() => {
            let what = if node.kind == NodeKind::Keystone {
                "keystone "
            } else {
                ""
            };
            format!(
                "Allocate {what}{} ({count} point{})",
                node.name,
                plural(count)
            )
        }
        _ => format!(
            "Allocate {count} small passive{}{}",
            plural(count),
            names_suffix(Some(tree), &chunk.nodes)
        ),
    }
}

/// What the build is about, for ranking passives: the damage kinds of its main skill
/// ([`DAMAGE_KINDS`]), from the skill's name, the main weapon and the damage notables the
/// build takes most.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Focus {
    pub damage: BTreeSet<String>,
}

/// Skill name words (prefixes) → damage kinds.
const SKILL_WORDS: &[(&str, &[&str])] = &[
    ("fire", &["fire"]),
    ("flame", &["fire"]),
    ("burn", &["fire", "ignite"]),
    ("ignit", &["fire", "ignite"]),
    ("incinerat", &["fire"]),
    ("magma", &["fire"]),
    ("volcan", &["fire"]),
    ("ember", &["fire"]),
    ("ice", &["cold"]),
    ("frost", &["cold"]),
    ("cold", &["cold"]),
    ("freez", &["cold", "freeze"]),
    ("glacia", &["cold"]),
    ("snow", &["cold"]),
    ("lightning", &["lightning"]),
    ("spark", &["lightning"]),
    ("shock", &["lightning", "shock"]),
    ("arc", &["lightning"]),
    ("storm", &["lightning"]),
    ("thunder", &["lightning"]),
    ("chaos", &["chaos"]),
    ("poison", &["chaos", "poison"]),
    ("toxic", &["chaos", "poison"]),
    ("contagion", &["chaos"]),
    ("decay", &["chaos"]),
    ("bleed", &["physical", "bleed"]),
    ("skeleton", &["minion"]),
    ("minion", &["minion"]),
    ("raise", &["minion"]),
    ("summon", &["minion"]),
    ("zombie", &["minion"]),
    ("companion", &["companion", "minion"]),
    ("arrow", &["attack", "bow", "projectile"]),
    ("shot", &["attack", "projectile"]),
    ("volley", &["attack", "projectile"]),
    ("bolt", &["attack", "projectile"]),
    ("spear", &["attack", "spear"]),
    ("slam", &["attack", "melee", "area"]),
    ("strike", &["attack", "melee"]),
    ("totem", &["totem"]),
];

/// Main weapon base type endings → damage kinds (longer endings first).
const WEAPON_WORDS: &[(&str, &[&str])] = &[
    ("crossbow", &["attack", "crossbow", "projectile"]),
    ("quarterstaff", &["attack", "quarterstaff", "melee"]),
    ("bow", &["attack", "bow", "projectile"]),
    ("spear", &["attack", "spear"]),
    ("maul", &["attack", "mace", "melee"]),
    ("hammer", &["attack", "mace", "melee"]),
    ("club", &["attack", "mace", "melee"]),
    ("mace", &["attack", "mace", "melee"]),
    ("flail", &["attack", "flail", "melee"]),
    ("sword", &["attack", "sword", "melee"]),
    ("axe", &["attack", "axe", "melee"]),
    ("dagger", &["attack", "dagger", "melee"]),
    ("claw", &["attack", "claw", "melee"]),
    ("wand", &["spell", "wand"]),
    ("staff", &["spell", "staff"]),
    ("sceptre", &["minion", "sceptre"]),
];

impl Focus {
    pub(crate) fn of(build: &Build, tree: &TreeData) -> Self {
        let mut damage: BTreeSet<String> = BTreeSet::new();
        let mut add = |kinds: &[&str]| damage.extend(kinds.iter().map(|k| k.to_string()));
        let summary = build.summary();
        if let Some(skill) = &summary.main_skill {
            let lower = skill.to_lowercase();
            for word in lower.split(|c: char| !c.is_ascii_alphabetic()) {
                for (stem, kinds) in SKILL_WORDS {
                    if !word.is_empty() && word.starts_with(stem) {
                        add(kinds);
                    }
                }
            }
        }
        if let Some(weapon) = summary
            .equipment
            .iter()
            .find(|e| e.slots.iter().any(|s| s == "Weapon 1"))
            .and_then(|e| e.item.as_ref())
        {
            let base = weapon.base_type.to_lowercase();
            if let Some((_, kinds)) = WEAPON_WORDS.iter().find(|(end, _)| base.ends_with(end)) {
                add(kinds);
            }
        }
        // The damage kinds the build's own notables favour (the author picked them for
        // the main skill): a kind on at least 30% of its damage notables, twice or more.
        let final_nodes: BTreeSet<u32> = build
            .tree
            .specs
            .iter()
            .flat_map(|s| s.nodes.iter().copied())
            .collect();
        let damage_notables: Vec<&Node> = final_nodes
            .iter()
            .filter_map(|id| tree.node(*id))
            .filter(|n| n.ascendancy.is_none())
            .filter(|n| matches!(n.kind, NodeKind::Notable | NodeKind::Keystone))
            .filter(|n| n.has_tag("damage"))
            .collect();
        for kind in DAMAGE_KINDS {
            let count = damage_notables.iter().filter(|n| n.has_tag(kind)).count();
            if count >= 2 && count * 10 >= damage_notables.len() * 3 {
                damage.insert((*kind).to_string());
            }
        }
        Focus { damage }
    }

    /// The node helps the main skill's damage: a damage node whose kinds are the build's,
    /// or generic damage (no kind named).
    fn helps_damage(&self, node: &Node) -> bool {
        if !node.has_tag("damage") {
            return false;
        }
        let mut kinds = node
            .tags
            .iter()
            .filter(|t| DAMAGE_KINDS.contains(&t.as_str()))
            .peekable();
        kinds.peek().is_none() || node.tags.iter().any(|t| self.damage.contains(t))
    }

    /// What allocating the node is worth, in "points" (a plain notable is 1).
    fn value(&self, node: &Node) -> f64 {
        let defensive = node.has_tag("life") || node.has_tag("defence");
        match node.kind {
            // Build-defining, often with a drawback: taken when close, not chased early.
            NodeKind::Keystone => KEYSTONE_VALUE,
            NodeKind::Notable => {
                1.0 + if defensive { PRIORITY_BONUS } else { 0.0 }
                    + if self.helps_damage(node) {
                        PRIORITY_BONUS
                    } else {
                        0.0
                    }
            }
            NodeKind::JewelSocket => JEWEL_VALUE,
            NodeKind::Small | NodeKind::Attribute => {
                if defensive || self.helps_damage(node) {
                    SMALL_PRIORITY_VALUE
                } else {
                    0.0
                }
            }
            NodeKind::Mastery | NodeKind::ClassStart | NodeKind::AscendancyStart => 0.0,
        }
    }
}

/// Bonus of a notable for life/defence, and again for the main skill's damage.
const PRIORITY_BONUS: f64 = 2.0;
const KEYSTONE_VALUE: f64 = 3.0;
/// A jewel socket needs a jewel to be worth anything.
const JEWEL_VALUE: f64 = 0.5;
/// A small node with life, defence or the main skill's damage on the way.
const SMALL_PRIORITY_VALUE: f64 = 0.5;

/// Orders `targets` as connected paths from the allocated nodes: each time, among the
/// notables, keystones and jewel sockets reachable through targets only, the one whose
/// path (from the nearest allocated node) is worth most per point ([`Focus::value`] summed
/// over the path, divided by its length); ties go to the shorter path, then the lowest
/// node id, so the order is deterministic. A path through other destinations is split at
/// each of them. Travel nodes no destination needs come last, nearest first.
fn order(
    tree: &TreeData,
    focus: &Focus,
    targets: &BTreeSet<u32>,
    seeds: &BTreeSet<u32>,
) -> Vec<Chunk> {
    let mut remaining = targets.clone();
    let mut allocated = seeds.clone();
    let mut chunks = Vec::new();
    while !remaining.is_empty() {
        // Multi-source BFS from the allocated nodes into the remaining targets.
        let mut parent: BTreeMap<u32, u32> = BTreeMap::new();
        let mut visit_order = Vec::new();
        let mut queue: VecDeque<u32> = allocated.iter().copied().collect();
        let mut seen: BTreeSet<u32> = allocated.clone();
        while let Some(id) = queue.pop_front() {
            let Some(node) = tree.node(id) else { continue };
            for &next in &node.links {
                if remaining.contains(&next) && seen.insert(next) {
                    parent.insert(next, id);
                    visit_order.push(next);
                    queue.push_back(next);
                }
            }
        }
        if visit_order.is_empty() {
            chunks.push(Chunk {
                nodes: remaining.iter().copied().collect(),
                destination: None,
                unordered: true,
            });
            break;
        }
        let path_to = |dest: u32| {
            let mut path = vec![dest];
            let mut at = dest;
            while let Some(&p) = parent.get(&at) {
                if allocated.contains(&p) {
                    break;
                }
                path.push(p);
                at = p;
            }
            path.reverse();
            path
        };
        let best = visit_order
            .iter()
            .copied()
            .filter(|id| tree.node(*id).is_some_and(|n| n.kind.is_destination()))
            .map(|dest| {
                let path = path_to(dest);
                let worth: f64 = path
                    .iter()
                    .filter_map(|id| tree.node(*id))
                    .map(|n| focus.value(n))
                    .sum();
                (worth / path.len() as f64, path, dest)
            })
            // Highest worth per point, then the shorter path, then the lowest id.
            .min_by(|a, b| {
                b.0.total_cmp(&a.0)
                    .then(a.1.len().cmp(&b.1.len()))
                    .then(a.2.cmp(&b.2))
            });
        let Some((_, path, _)) = best else {
            // Only travel nodes left: nearest first.
            for id in &visit_order {
                remaining.remove(id);
            }
            chunks.push(Chunk {
                nodes: visit_order,
                destination: None,
                unordered: false,
            });
            continue;
        };
        // A path through other destinations (a jewel socket, a notable on the way) is one
        // step per destination, so no step is a long run of points.
        let mut run = Vec::new();
        for id in path {
            remaining.remove(&id);
            allocated.insert(id);
            run.push(id);
            if tree.node(id).is_some_and(|n| n.kind.is_destination()) {
                chunks.push(Chunk {
                    nodes: std::mem::take(&mut run),
                    destination: Some(id),
                    unordered: false,
                });
            }
        }
    }
    chunks
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// ": Name, Name, …" for up to a few named nodes; empty without names.
/// [`chunk_text`] as a code for the overlay's language.
fn chunk_message(tree: &TreeData, chunk: &Chunk) -> Text {
    let count = chunk.nodes.len().to_string();
    match chunk.destination.and_then(|d| tree.node(d)) {
        Some(node) if node.kind == NodeKind::JewelSocket => {
            Text::new("guide_allocate_jewel", &[("count", count)])
        }
        Some(node) if !node.name.is_empty() => Text::new(
            if node.kind == NodeKind::Keystone {
                "guide_allocate_keystone"
            } else {
                "guide_allocate_notable"
            },
            &[("name", node.name.clone()), ("count", count)],
        ),
        _ => Text::new("guide_allocate_small", &[("count", count)])
            .with("names", names_text(Some(tree), &chunk.nodes)),
    }
}

/// [`names_suffix`] as a code: the node names stay as the tree data has them.
fn names_text(tree: Option<&TreeData>, nodes: &[u32]) -> Text {
    let Some(tree) = tree else {
        return Text::plain("");
    };
    let names: Vec<&str> = nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .map(|n| n.name.as_str())
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() {
        return Text::plain("");
    }
    const SHOWN: usize = 4;
    let shown = names[..names.len().min(SHOWN)].join(", ");
    if names.len() > SHOWN {
        Text::new(
            "guide_names_more",
            &[
                ("names", shown),
                ("more", (names.len() - SHOWN).to_string()),
            ],
        )
    } else {
        Text::new("guide_names", &[("names", shown)])
    }
}

fn names_suffix(tree: Option<&TreeData>, nodes: &[u32]) -> String {
    let Some(tree) = tree else {
        return String::new();
    };
    let names: Vec<&str> = nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .map(|n| n.name.as_str())
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() {
        return String::new();
    }
    const SHOWN: usize = 4;
    let mut text = format!(": {}", names[..names.len().min(SHOWN)].join(", "));
    if names.len() > SHOWN {
        text.push_str(&format!(" and {} more", names.len() - SHOWN));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Node;

    fn node(name: &str, kind: NodeKind, tags: &[&str], links: &[u32]) -> Node {
        Node {
            name: name.into(),
            kind,
            ascendancy: None,
            class_start: if kind == NodeKind::ClassStart {
                vec![0]
            } else {
                Vec::new()
            },
            links: links.to_vec(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            game_id: String::new(),
        }
    }

    /// 1 (start) ─ 2 ─ 3 Plain (notable)
    ///           ├ 4 ─ 5 ─ 6 Tough (life notable)
    ///           ├ 7 Fiery (fire damage notable)   ├ 8 Icy (cold damage notable)
    ///           └ 9 ─ 10 Socket (jewel) ─ 11 Edge (keystone)
    fn tree() -> TreeData {
        use NodeKind::*;
        let nodes = [
            (1, node("START", ClassStart, &[], &[2, 4, 7, 8, 9])),
            (2, node("Small", Small, &[], &[1, 3])),
            (3, node("Plain", Notable, &[], &[2])),
            (4, node("Small", Small, &[], &[1, 5])),
            (5, node("Life", Small, &["life"], &[4, 6])),
            (6, node("Tough", Notable, &["life"], &[5])),
            (7, node("Fiery", Notable, &["damage", "fire"], &[1])),
            (8, node("Icy", Notable, &["cold", "damage"], &[1])),
            (9, node("Small", Small, &[], &[1, 10])),
            (10, node("Socket", JewelSocket, &[], &[9, 11])),
            (11, node("Edge", Keystone, &[], &[10])),
        ];
        TreeData {
            schema: crate::tree::SCHEMA_VERSION,
            game_version: "test".into(),
            source: "test".into(),
            classes: vec!["Tester".into()],
            nodes: nodes.into_iter().collect(),
        }
    }

    fn ordered(focus: &Focus, targets: &[u32]) -> Vec<Vec<u32>> {
        let targets: BTreeSet<u32> = targets.iter().copied().collect();
        order(&tree(), focus, &targets, &BTreeSet::from([1]))
            .into_iter()
            .map(|c| c.nodes)
            .collect()
    }

    #[test]
    fn priorities_before_plain_notables_and_paths_split_at_sockets() {
        let fire = Focus {
            damage: BTreeSet::from(["fire".to_string()]),
        };
        let all = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        assert_eq!(
            ordered(&fire, &all),
            [
                vec![7],       // the main skill's damage, next to the start
                vec![4, 5, 6], // life notable: worth more per point than the plain one
                vec![9, 10],   // jewel socket on the way to the keystone...
                vec![11],      // ...then the keystone
                vec![8],       // other damage
                vec![2, 3],    // plain notable last
            ]
        );
        // Deterministic: the same inputs give the same order.
        assert_eq!(ordered(&fire, &all), ordered(&fire, &all));
        // Another main skill: the cold notable comes first instead.
        let cold = Focus {
            damage: BTreeSet::from(["cold".to_string()]),
        };
        assert_eq!(ordered(&cold, &all)[0], [8]);
    }

    #[test]
    fn level_scale_spreads_points_to_the_build_level() {
        let scale = LevelScale {
            build_level: 91,
            total_points: 90,
        };
        assert_eq!(scale.estimate(0), 1);
        assert_eq!(scale.estimate(1), 2);
        assert_eq!(scale.estimate(90), 91);
        assert_eq!(interpolate(1, 12, 0, 10), 1);
        assert_eq!(interpolate(1, 12, 10, 10), 12);
        assert_eq!(interpolate(12, 12, 3, 10), 12);
    }
}
