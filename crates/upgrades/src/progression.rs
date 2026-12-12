//! Gear progression for the build guide: for each slot of the finished build, what to
//! wear at the character's level on the way there.
//!
//! The finished build's item is the long-term goal. The "now" target is an item of the
//! same class the character can wear (level requirement at most their level) with the
//! slot's budget-tier stats (pseudo totals such as life and resistances first, at most
//! three, the same choice as the build cost's budget tier) at a share of the goal's values
//! that grows with the level (`pricing::progression_fraction`). Pure: the price comes
//! only when the player clicks "Price it" (`Pricer::price_progression`, one trade search).

use domain::{BuildCostSummary, BuildProfile, GearProgression, GearStat, SlotTarget};

use crate::options::budget_keys;
use crate::stats::Wants;

/// The gear progression of every slot of `profile`, in its slot order.
///
/// `goal_levels`: level requirement of each goal item by canonical slot (from the PoB
/// item; missing = unknown). `fraction`: share of the goal's values for `level`.
/// `cost`: the last "Price this build", for the goal's budget price.
pub fn plan(
    profile: &BuildProfile,
    goal_levels: &[(String, Option<u32>)],
    level: u32,
    fraction: f64,
    cost: Option<&BuildCostSummary>,
) -> Vec<GearProgression> {
    let fraction = fraction.clamp(0.0, 1.0);
    profile
        .slots
        .iter()
        .map(|goal| {
            let canonical = goal.slot().unwrap_or_default();
            let goal_level = goal_levels
                .iter()
                .find(|(slot, _)| slot == canonical)
                .and_then(|(_, l)| *l);
            let now_stats = now_stats(goal, fraction);
            let priced = cost.and_then(|c| {
                c.slots
                    .iter()
                    .find(|s| s.slots.first().map(String::as_str) == Some(canonical))
                    .map(|s| (s.budget, c.unit.clone()))
            });
            GearProgression {
                slots: goal.slots.clone(),
                level,
                fraction,
                now_text: now_text(goal, level, &now_stats),
                now_message: Some(now_message(goal, level, &now_stats)),
                now_stats,
                goal: goal.clone(),
                goal_level,
                goal_wearable: goal_level.is_some_and(|l| l <= level),
                goal_budget: priced.as_ref().and_then(|(b, _)| *b),
                goal_unit: priced.and_then(|(_, u)| u),
            }
        })
        .collect()
}

fn now_stats(goal: &SlotTarget, fraction: f64) -> Vec<GearStat> {
    let wants = Wants::of(goal);
    let keys = budget_keys(&wants);
    keys.iter()
        .filter_map(|key| wants.0.iter().find(|w| &w.key == key))
        .map(|w| {
            // A line without a number counts 1.0 in the wants: "there or not".
            let numbered = w.key.contains('#');
            let min = numbered
                .then_some(w.amount * fraction)
                .filter(|v| *v > 0.0)
                .map(f64::floor)
                .filter(|v| *v >= 1.0);
            GearStat {
                stat: w.key.clone(),
                min,
                label: match min {
                    Some(v) => w.key.replacen('#', &format!("{v}"), 1),
                    None => w.key.clone(),
                },
            }
        })
        .collect()
}

fn now_text(goal: &SlotTarget, level: u32, stats: &[GearStat]) -> String {
    let what = goal
        .item_class
        .as_deref()
        .map(singular)
        .unwrap_or_else(|| goal.slot().unwrap_or("item").to_string());
    let stats = if stats.is_empty() {
        String::new()
    } else {
        format!(
            ": {}",
            stats
                .iter()
                .map(|s| s.label.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!("A rare or magic {what} you can wear at level {level}{stats}")
}

/// [`now_text`] as a code: the item class and stat labels stay as they are.
fn now_message(goal: &SlotTarget, level: u32, stats: &[GearStat]) -> domain::Text {
    let what = goal
        .item_class
        .as_deref()
        .map(singular)
        .unwrap_or_else(|| goal.slot().unwrap_or("item").to_string());
    let stats = if stats.is_empty() {
        domain::Text::plain("")
    } else {
        domain::Text::new(
            "guide_now_stats",
            &[(
                "stats",
                stats
                    .iter()
                    .map(|s| s.label.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )],
        )
    };
    domain::Text::new("guide_now", &[("what", what), ("level", level.to_string())])
        .with("stats", stats)
}

/// "Rings" → "Ring", "Body Armours" → "Body Armour", "Quarterstaves" → "Quarterstaff".
fn singular(class: &str) -> String {
    if let Some(stem) = class.strip_suffix("staves") {
        format!("{stem}staff")
    } else if let Some(stem) = class.strip_suffix("Foci") {
        format!("{stem}Focus")
    } else if let Some(stem) = class.strip_suffix('s') {
        stem.to_string()
    } else {
        class.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::SlotCostSummary;

    const RING: &str = "\
Item Class: Rings
Rarity: Rare
Grim Coil
Sapphire Ring
--------
Requirements:
Level: 40
--------
Item Level: 81
--------
+24% to Cold Resistance (implicit)
--------
+68 to maximum Life
+31% to Fire Resistance
+12% to Cold Resistance
+20% increased Rarity of Items found
";

    fn profile() -> BuildProfile {
        let item = item_parser::parse(RING).unwrap();
        BuildProfile {
            level: Some(90),
            slots: vec![SlotTarget::from_item(vec!["Ring 1".into()], &item)],
            ..BuildProfile::default()
        }
    }

    #[test]
    fn now_target_scales_the_main_stats_life_and_resistances_first() {
        let plans = plan(&profile(), &[("Ring 1".into(), Some(40))], 30, 0.4, None);
        assert_eq!(plans.len(), 1);
        let p = &plans[0];
        let labels: Vec<&str> = p.now_stats.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "+14% total to Cold Resistance", // (24 + 12) × 0.4
                "+27 total maximum Life",
                "+12% total to Fire Resistance",
            ]
        );
        assert_eq!(
            p.now_text,
            "A rare or magic Ring you can wear at level 30: +14% total to Cold Resistance, \
             +27 total maximum Life, +12% total to Fire Resistance"
        );
        let catalog = domain::catalog::english();
        assert_eq!(
            domain::catalog::render(p.now_message.as_ref().unwrap(), &catalog).as_deref(),
            Some(p.now_text.as_str())
        );
        assert_eq!(p.goal_level, Some(40));
        assert!(!p.goal_wearable);
        assert_eq!(p.goal.name, "Grim Coil");
        assert_eq!(p.goal_budget, None);
    }

    #[test]
    fn goal_wearable_and_budget_price_from_the_build_cost() {
        let cost = BuildCostSummary {
            league: None,
            unit: Some("Exalted Orb".into()),
            divine_price: None,
            slots: vec![SlotCostSummary {
                slots: vec!["Ring 1".into()],
                name: "Grim Coil".into(),
                origin: None,
                budget: Some(12.0),
                recommended: Some(30.0),
                ideal: Some(80.0),
            }],
            budget: Some(12.0),
            recommended: None,
            ideal: None,
            budget_missing: 0,
            recommended_missing: 0,
            ideal_missing: 0,
            partial: false,
            ..BuildCostSummary::default()
        };
        let p = &plan(
            &profile(),
            &[("Ring 1".into(), Some(40))],
            45,
            0.5,
            Some(&cost),
        )[0];
        assert!(p.goal_wearable);
        assert_eq!(p.goal_budget, Some(12.0));
        assert_eq!(p.goal_unit.as_deref(), Some("Exalted Orb"));
        // Unknown requirement: not claimed wearable.
        let p = &plan(&profile(), &[], 45, 0.5, None)[0];
        assert!(!p.goal_wearable);
    }

    #[test]
    fn singular_class_names() {
        assert_eq!(singular("Rings"), "Ring");
        assert_eq!(singular("Body Armours"), "Body Armour");
        assert_eq!(singular("Quarterstaves"), "Quarterstaff");
        assert_eq!(singular("Foci"), "Focus");
    }
}
