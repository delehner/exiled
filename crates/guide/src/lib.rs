//! The build guide (ADR 0009, `docs/architecture.md`, "Build guide"): a Path of Building
//! build → [`GuideStep`]s for passives, gems and gear by level, and the player's
//! [`GuidePosition`] in them. Pure Rust: no Tauri, no network, no file access.
//!
//! - Passives: PoB's tree specs are the levelling stages; with [`TreeData`] (GGG's official
//!   export, see [`tree`]) each stage's new nodes are ordered by the shortest path from what
//!   is already allocated and named; without it, one unordered step per stage, labelled.
//! - Gems: skill sets as stages (add / remove / swap per skill group).
//! - Gear: item sets as stages, one [`domain::GuideStepKind::Gear`] step per changed item,
//!   carrying its [`domain::SlotTarget`] for the upgrades and crafting links.
//!
//! Levels come from the stage titles ("Level 1-12", "Act 2"), the item's level requirement,
//! or an estimate that spreads the passive points between level 1 and the build's level.

pub mod active;
pub mod agent;
pub mod build_file;
pub mod build_marks;
mod gear;
mod gems;
pub mod live;
mod passives;
pub mod title;
pub mod tree;

use build::Build;
use domain::{GuidePosition, GuideStep};

pub use passives::NO_TREE_LABEL;
pub use tree::{Manifest, TreeData, TreeDataError};

/// How many steps [`position`] returns as "next".
pub const NEXT_STEPS: usize = 5;

/// Most steps a caller may ask [`position_with`] for.
pub const MAX_NEXT_STEPS: usize = 50;

/// The guide for a build, ordered by level (passives, then gems, then gear within a level).
pub fn steps(build: &Build, tree: Option<&TreeData>) -> Vec<GuideStep> {
    let categories = [
        passives::steps(build, tree),
        gems::steps(build),
        gear::steps(build),
    ];
    let mut keyed: Vec<(u32, usize, usize, GuideStep)> = Vec::new();
    for (category, steps) in categories.into_iter().enumerate() {
        let mut carried = 1;
        for (index, step) in steps.into_iter().enumerate() {
            if let Some(level) = step.level {
                carried = level;
            }
            keyed.push((carried, category, index, step));
        }
    }
    keyed.sort_by_key(|(level, category, index, _)| (*level, *category, *index));
    keyed.into_iter().map(|(_, _, _, step)| step).collect()
}

/// Where the character is in the guide, with the next [`NEXT_STEPS`] steps.
pub fn position(steps: &[GuideStep], level: Option<u32>, area: Option<&str>) -> GuidePosition {
    position_with(steps, level, area, NEXT_STEPS)
}

/// [`position`] with a chosen number of next steps (capped at [`MAX_NEXT_STEPS`]).
///
/// Steps below the level are counted as done; steps at the level are next. A step without
/// a level takes the level of the step before it. Without a level, the guide starts at the
/// beginning. The area is reported back (the guide has no zone data yet).
pub fn position_with(
    steps: &[GuideStep],
    level: Option<u32>,
    area: Option<&str>,
    count: usize,
) -> GuidePosition {
    let done = match level {
        Some(level) => {
            let mut carried = 1;
            steps
                .iter()
                .take_while(|step| {
                    if let Some(l) = step.level {
                        carried = l;
                    }
                    carried < level
                })
                .count()
        }
        None => 0,
    };
    GuidePosition {
        level,
        area: area.map(str::to_string),
        done,
        next: steps
            .iter()
            .skip(done)
            .take(count.min(MAX_NEXT_STEPS))
            .cloned()
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::GuideStepKind;

    fn step(id: &str, level: Option<u32>) -> GuideStep {
        GuideStep {
            id: id.into(),
            level,
            act: None,
            kind: GuideStepKind::Note,
            text: id.into(),
            message: None,
        }
    }

    #[test]
    fn position_skips_steps_below_the_level() {
        let steps = [
            step("a", Some(1)),
            step("b", None),
            step("c", Some(10)),
            step("d", Some(30)),
            step("e", None),
            step("f", Some(40)),
        ];
        let at = |level| {
            position(&steps, level, None)
                .next
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(at(None), ["a", "b", "c", "d", "e"]);
        assert_eq!(at(Some(1)), ["a", "b", "c", "d", "e"]);
        assert_eq!(at(Some(10)), ["c", "d", "e", "f"]);
        assert_eq!(at(Some(30)), ["d", "e", "f"]);
        assert_eq!(at(Some(35)), ["f"]);
        assert!(at(Some(90)).is_empty());
        let p = position(&steps, Some(30), Some("Clearfell"));
        assert_eq!(p.done, 3);
        assert_eq!(p.area.as_deref(), Some("Clearfell"));
        assert_eq!(position_with(&steps, None, None, 2).next.len(), 2);
        assert_eq!(position_with(&steps, None, None, 1000).next.len(), 6);
    }

    #[test]
    fn position_of_an_empty_guide() {
        let p = position(&[], Some(12), None);
        assert_eq!(p.done, 0);
        assert!(p.next.is_empty());
    }
}
