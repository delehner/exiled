//! A candidate against a slot of the build.

use domain::{SlotComparison, SlotTarget, StatDelta, slot};
use item_parser::Item;

use crate::stats::{StatVec, Wants, item_stats};

/// Compares `candidate` with the slot `target` of the build: one delta per wanted stat
/// (pseudo totals summing implicit, explicit and rune lines), whether every stat reaches
/// what the build wants, and the weighted score over the build's item (the PoB item is
/// the "current" one until the player can register their own gear). Stats and weights
/// only, never simulated damage.
///
/// `slot` is the slot compared with (e.g. "Ring 2"); `None` uses the target's first slot.
pub fn compare(target: &SlotTarget, slot: Option<&str>, candidate: &Item) -> SlotComparison {
    let wants = Wants::of(target);
    let current = wants.as_stats();
    comparison(
        slot.or(target.slot()).unwrap_or_default(),
        &wants,
        Some(&current),
        &item_stats(candidate),
    )
}

/// Whether an item of `item_class` can go in `slot` (rings in any ring slot, weapons and
/// off-hands in either weapon slot).
pub fn fits_slot(item_class: Option<&str>, slot_name: &str) -> bool {
    let Some(class) = item_class else {
        return false;
    };
    let base = slot_name.trim_end_matches(" Swap");
    slot::slots_for_item_class(class).contains(&base)
}

/// The slots of `targets` (canonical names) an item of `item_class` can go in, in slot
/// order: what "Compare to my slot" offers. Empty when the class has no slot in the build.
pub fn slots_for<'a>(targets: &'a [SlotTarget], item_class: Option<&str>) -> Vec<&'a str> {
    let mut slots: Vec<&str> = targets
        .iter()
        .flat_map(|t| t.slots.iter().map(String::as_str))
        .filter(|s| fits_slot(item_class, s))
        .collect();
    slots.sort_by_key(|s| slot::slot_rank(s));
    slots.dedup();
    slots
}

pub(crate) fn comparison(
    slot: &str,
    wants: &Wants,
    current: Option<&StatVec>,
    candidate: &StatVec,
) -> SlotComparison {
    let deltas = wants
        .0
        .iter()
        .map(|w| StatDelta {
            template: w.key.clone(),
            current: current.and_then(|c| c.get(&w.key).copied()),
            candidate: candidate.get(&w.key).copied(),
            target: Some(w.amount),
        })
        .collect();
    let meets_target = wants
        .0
        .iter()
        .all(|w| candidate.get(&w.key).is_some_and(|v| *v >= w.amount - 1e-9));
    let before = current.map(|c| wants.value(c)).unwrap_or(0.0);
    SlotComparison {
        slot: slot.to_string(),
        deltas,
        meets_target,
        score: wants.value(candidate) - before,
    }
}
