//! The mini HUD's arrow (change `mini-hud`): is a checked piece of gear better, about the
//! same or worse than what the player has in the best slot it fits?
//!
//! The same value rule as [`crate::compare`] and the upgrades report ([`crate::stats`]):
//! the slot's wanted stats, weighted and capped. "What the player has" is the captured item
//! of that slot when there is one, else the build's own item (the PoB item), as in
//! [`crate::compare`]. For items that fit two slots (rings, weapons) the slot with the most
//! to gain wins, so a ring is compared with the weaker of the two.

use domain::{BuildProfile, GearTrend, GearVerdict};
use item_parser::{Item, Rarity};

use crate::compare::slots_for;
use crate::stats::{Wants, item_stats};

/// Share of the slot's full value under which a difference reads as "about the same".
pub const SAME_SHARE: f64 = 0.03;

/// The arrow for `item` against `profile`, with `equipped` the captured items by PoB slot
/// name (empty = compare with the build's items). `None` for items that are not gear, or
/// gear the build has no slot for.
pub fn gear_trend(
    profile: &BuildProfile,
    equipped: &[(String, Item)],
    item: &Item,
) -> Option<GearVerdict> {
    if matches!(
        item.rarity,
        Rarity::Currency | Rarity::Gem | Rarity::QuestItem | Rarity::Other
    ) {
        return None;
    }
    let candidate = item_stats(item);
    let mut best: Option<(&str, f64, f64)> = None;
    for slot in slots_for(&profile.slots, item.item_class.as_deref()) {
        let Some(target) = profile.slot(slot) else {
            continue;
        };
        let wants = Wants::of(target);
        let full = wants.value(&wants.as_stats());
        if full <= 0.0 {
            continue;
        }
        let current = equipped
            .iter()
            .find(|(s, _)| s == slot)
            .map(|(_, i)| item_stats(i))
            .unwrap_or_else(|| wants.as_stats());
        let gain = wants.value(&candidate) - wants.value(&current);
        if best.is_none_or(|(_, g, _)| gain > g) {
            best = Some((slot, gain, full));
        }
    }
    let (slot, gain, full) = best?;
    let trend = if gain > full * SAME_SHARE {
        GearTrend::Upgrade
    } else if gain < -full * SAME_SHARE {
        GearTrend::Worse
    } else {
        GearTrend::Same
    };
    Some(GearVerdict {
        slot: slot.to_string(),
        trend,
    })
}
