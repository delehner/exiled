//! Gear steps: PoB's item sets are the levelling stages. The first set asks for every
//! equipped item; each later set only for the slots whose item changed. The level is the set
//! title's, else the item's level requirement, else (last set only) the build's level.
//!
//! The last set is the finished build: its items are labelled "Goal", the long-term target
//! for the slot. What to wear on the way there is the gear progression
//! (`upgrades::progression`), shown with each goal by the guide view.

use build::Build;
use domain::slot::slot_rank;
use domain::{GuideStep, GuideStepKind, SlotTarget, Text};

use crate::title;

pub fn steps(build: &Build) -> Vec<GuideStep> {
    let mut out = Vec::new();
    let mut previous: Vec<(String, u32)> = Vec::new();
    let last = build.items.sets.len().saturating_sub(1);
    for (index, set) in build.items.sets.iter().enumerate() {
        let goal = index == last;
        let prefix = if goal { "Goal: " } else { "" };
        let hint = title::parse(set.title.as_deref());
        let (stage, stage_text) = match set.title.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() && build.items.sets.len() > 1 => (
                format!(" (gear \"{t}\")"),
                Text::new("guide_stage_gear", &[("title", t.to_string())]),
            ),
            _ => (String::new(), Text::plain("")),
        };
        let mut slots: Vec<(String, u32)> = set
            .slots
            .iter()
            .map(|s| (s.name.clone(), s.item_id))
            .collect();
        slots.sort_by(|a, b| slot_rank(&a.0).cmp(&slot_rank(&b.0)).then(a.0.cmp(&b.0)));

        // One step per changed item (an item in two slots, e.g. a swap weapon, is one step).
        let mut changed: Vec<(Vec<String>, u32)> = Vec::new();
        for (slot, item_id) in &slots {
            if previous.contains(&(slot.clone(), *item_id)) {
                continue;
            }
            match changed.iter_mut().find(|(_, id)| id == item_id) {
                Some((names, _)) => names.push(slot.clone()),
                None => changed.push((vec![slot.clone()], *item_id)),
            }
        }
        for (slot_names, item_id) in changed {
            let Some(item) = build.items.items.get(&item_id) else {
                continue;
            };
            let slot_label = slot_names.join(" / ");
            let slots_text = Text::list(
                "list_slash",
                slot_names
                    .iter()
                    .map(|s| Text::new("slot", &[("slot", s.clone())]))
                    .collect(),
            );
            let id = format!("i{index}-{}", slot_names[0]);
            match &item.parsed {
                Some(parsed) => {
                    let target = SlotTarget::from_item(slot_names, parsed);
                    let (what, what_text) = match &target.unique_name {
                        Some(unique) => (
                            format!("{unique} (unique)"),
                            Text::new("guide_unique", &[("name", unique.clone())]),
                        ),
                        None => match &target.base_type {
                            Some(base) if *base != target.name => (
                                format!("{} ({base})", target.name),
                                Text::new(
                                    "guide_named_base",
                                    &[("name", target.name.clone()), ("base", base.clone())],
                                ),
                            ),
                            _ => (target.name.clone(), Text::plain(target.name.clone())),
                        },
                    };
                    out.push(GuideStep {
                        id,
                        level: hint
                            .start
                            .or(parsed.requirements.level)
                            .or(build.level.filter(|_| goal)),
                        act: hint.act,
                        kind: GuideStepKind::Gear {
                            target: Box::new(target),
                        },
                        text: format!("{prefix}{slot_label}: {what}{stage}"),
                        message: Some(
                            Text::new(
                                if goal {
                                    "guide_gear_goal"
                                } else {
                                    "guide_gear"
                                },
                                &[],
                            )
                            .with("slots", slots_text.clone())
                            .with("what", what_text)
                            .with("stage", stage_text.clone()),
                        ),
                    });
                }
                None => {
                    let name = item
                        .raw
                        .lines()
                        .find(|l| !l.starts_with("Rarity:"))
                        .unwrap_or("item");
                    out.push(GuideStep {
                        id,
                        level: hint.start.or(build.level.filter(|_| goal)),
                        act: hint.act,
                        kind: GuideStepKind::Note,
                        text: format!(
                            "{prefix}{slot_label}: {name}{stage} (item text not readable)"
                        ),
                        message: Some(
                            Text::new(
                                if goal {
                                    "guide_gear_goal_unreadable"
                                } else {
                                    "guide_gear_unreadable"
                                },
                                &[("name", name.to_string())],
                            )
                            .with("slots", slots_text.clone())
                            .with("stage", stage_text.clone()),
                        ),
                    });
                }
            }
        }
        previous = slots;
    }
    out
}
