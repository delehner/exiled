//! Passive steps: PoB's tree specs are the levelling stages; within a stage the new nodes
//! are ordered by the shortest path from what is already allocated, one step per notable
//! (with the travel nodes on the way). Without tree data, one unordered step per stage.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use build::{Build, TreeSpec};
use domain::{GuideStep, GuideStepKind};

use crate::title::{self, TitleHint};
use crate::tree::{NodeKind, TreeData};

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
            });
        }
        let added: BTreeSet<u32> = current.difference(&previous).copied().collect();
        match tree {
            Some(tree) => {
                let kept: BTreeSet<u32> = previous.intersection(&current).copied().collect();
                out.extend(stage.ordered(tree, &kept, &added, &scale))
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
        }]
    }

    fn ordered(
        &self,
        tree: &TreeData,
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
        let main = order(tree, &main_targets, &seeds);

        let mut out = Vec::new();
        let mut done = 0usize;
        for (n, chunk) in main.iter().enumerate() {
            done += chunk.nodes.len();
            let text = if chunk.unordered {
                format!(
                    "Allocate {} passive point{} (not connected in the tree data, order unknown){}",
                    chunk.nodes.len(),
                    plural(chunk.nodes.len()),
                    names_suffix(Some(tree), &chunk.nodes)
                )
            } else {
                chunk_text(tree, chunk)
            };
            out.push(GuideStep {
                id: format!("p{}-{n}", self.index),
                level: Some(self.level_at(done, scale)),
                act: self.hint.act,
                kind: GuideStepKind::Passives {
                    nodes: chunk.nodes.clone(),
                },
                text,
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
            for (n, chunk) in order(tree, &asc_targets, &seeds).iter().enumerate() {
                out.push(GuideStep {
                    id: format!("a{}-{n}", self.index),
                    level: self.hint.end,
                    act: self.hint.act,
                    kind: GuideStepKind::Ascendancy {
                        nodes: chunk.nodes.clone(),
                    },
                    text: format!("Ascendancy: {}", chunk_text(tree, chunk)),
                });
            }
        }
        out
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

/// Orders `targets` by repeatedly walking the shortest path (through targets only) from
/// the allocated nodes to the nearest notable, keystone or jewel socket. Ties go to the
/// lowest node id, so the order is stable.
fn order(tree: &TreeData, targets: &BTreeSet<u32>, seeds: &BTreeSet<u32>) -> Vec<Chunk> {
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
        let destination = visit_order
            .iter()
            .copied()
            .find(|id| tree.node(*id).is_some_and(|n| n.kind.is_destination()));
        let nodes = match destination {
            Some(dest) => {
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
            }
            // Only travel nodes left: nearest first.
            None => visit_order,
        };
        for id in &nodes {
            remaining.remove(id);
            allocated.insert(*id);
        }
        chunks.push(Chunk {
            nodes,
            destination,
            unordered: false,
        });
    }
    chunks
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// ": Name, Name, …" for up to a few named nodes; empty without names.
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
