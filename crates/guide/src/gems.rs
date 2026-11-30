//! Gem steps: PoB's skill sets are the levelling stages. The first set adds its gems; each
//! later set adds, removes or swaps gems per skill group. Levels come from the set titles
//! (no official gem data export exists; see `docs/research/passive-tree-data.md`).

use build::{Build, SkillGroup};
use domain::{GemAction, GuideStep, GuideStepKind};

use crate::title;

/// A skill group's gems as the guide compares them.
struct Group {
    /// What identifies the group across sets: its label, else its first active skill.
    key: String,
    actives: Vec<String>,
    supports: Vec<String>,
}

fn groups(set_groups: &[SkillGroup]) -> Vec<Group> {
    set_groups
        .iter()
        // Item-granted skills come with the item, not as gems.
        .filter(|g| g.enabled && g.slot.is_none())
        .filter_map(|g| {
            let gems = g.gems.iter().filter(|gem| gem.enabled);
            let actives: Vec<String> = gems
                .clone()
                .filter(|gem| !gem.support)
                .map(|gem| gem.name.clone())
                .collect();
            let supports: Vec<String> = gems
                .filter(|gem| gem.support)
                .map(|gem| gem.name.clone())
                .collect();
            let label = g.label.as_deref().map(str::trim).filter(|l| !l.is_empty());
            let key = label
                .map(str::to_string)
                .or_else(|| actives.first().cloned())
                .or_else(|| supports.first().cloned())?;
            Some(Group {
                key,
                actives,
                supports,
            })
        })
        .collect()
}

pub fn steps(build: &Build) -> Vec<GuideStep> {
    let mut out = Vec::new();
    let mut previous: Vec<Group> = Vec::new();
    for (index, set) in build.skills.sets.iter().enumerate() {
        let hint = title::parse(set.title.as_deref());
        let level = hint.start.or(if index == 0 { Some(1) } else { None });
        let stage = match set.title.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => format!(" (skills \"{t}\")"),
            _ if index > 0 => format!(" (skill set {})", index + 1),
            _ => String::new(),
        };
        let current = groups(&set.groups);
        let mut push = |name: &str, action: GemAction, text: String| {
            out.push(GuideStep {
                id: format!("g{index}-{}", out.len()),
                level,
                act: hint.act,
                kind: GuideStepKind::Gem {
                    name: name.to_string(),
                    action,
                },
                text: format!("{text}{stage}"),
            });
        };
        for group in &current {
            let old = previous.iter().find(|g| g.key == group.key);
            for (kind, new, old) in [
                (
                    "",
                    &group.actives,
                    old.map(|g| g.actives.as_slice()).unwrap_or_default(),
                ),
                (
                    "support ",
                    &group.supports,
                    old.map(|g| g.supports.as_slice()).unwrap_or_default(),
                ),
            ] {
                let added: Vec<&String> = new.iter().filter(|n| !old.contains(n)).collect();
                let removed: Vec<&String> = old.iter().filter(|o| !new.contains(o)).collect();
                let target = if kind.is_empty() {
                    String::new()
                } else {
                    format!(" in {}", group.key)
                };
                let mut removed = removed.into_iter();
                for name in added {
                    match removed.next() {
                        Some(gone) => push(
                            name,
                            GemAction::Swap,
                            format!("Swap {kind}{gone} for {name}{target}"),
                        ),
                        None => push(name, GemAction::Add, format!("Add {kind}{name}{target}")),
                    }
                }
                for gone in removed {
                    push(
                        gone,
                        GemAction::Remove,
                        format!("Remove {kind}{gone}{target}"),
                    );
                }
            }
        }
        for group in previous
            .iter()
            .filter(|g| !current.iter().any(|c| c.key == g.key))
        {
            for name in &group.actives {
                push(name, GemAction::Remove, format!("Remove {name}"));
            }
        }
        previous = current;
    }
    out
}
