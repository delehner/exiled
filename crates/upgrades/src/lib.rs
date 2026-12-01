//! Upgrade suggestions for an imported build (issue #65, ADR 0009).
//!
//! - [`compare`]: a candidate item against a slot of the build, stat by stat
//!   ([`SlotComparison`]).
//! - [`suggest`]: every way to improve each slot (the checked item, buying at a build cost
//!   tier, crafting with a plan) ranked by gain per divine.
//! - [`report`]: the suggestions plus the build-wide plan for a budget: one option per
//!   slot that maximizes the build's gain, in the order to invest, with the chance it fits
//!   the budget, in the expected and the conservative (p90) view ([`optimize`]).
//!
//! Pure: no I/O, no network, no Tauri. Everything comes in as `domain` values the shell
//! already holds (the build profile, the last build cost, the last checked item, craft
//! plans, the poe2scout rates), so nothing here can start a trade search or read the
//! clipboard. Costs are in the league's base unit ([`Rates::base_unit`]).
//!
//! The value rule (v1 weights, pseudo totals, caps) is in [`stats`].
//!
//! [`vendor`]: the vendor search string and the "for your build" verdict on a checked item.
//! [`trend`]: the mini HUD's arrow (better, same or worse than the slot's item).

pub mod craft;
pub mod optimize;
pub mod progression;
pub mod stats;
pub mod trend;
pub mod vendor;

mod compare;
mod options;

use domain::{
    BuildCostSummary, BuildProfile, CraftPlanSummary, Price, Rates, RiskView, SlotComparison,
    UpgradeReport, UpgradeSuggestion, slot,
};
use item_parser::Item;

pub use compare::{compare, fits_slot, slots_for};
pub use craft::{CraftOptionSource, NoCraftOptions, PlannerOptions};
pub use trend::gear_trend;

use crate::optimize::{Problem, known, per_divine};
use crate::options::{Money, OptionInputs, slot_options};

/// What the suggestions are computed from. All of it is state the app already holds.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub profile: &'a BuildProfile,
    /// The last "Price this build" result, if any (buy options).
    pub cost: Option<&'a BuildCostSummary>,
    /// The last price-checked item and its price.
    pub checked: Option<(&'a Item, Option<&'a Price>)>,
    /// Craft plans for the build's slots ([`CraftOptionSource`]).
    pub plans: &'a [CraftPlanSummary],
    /// poe2scout rates; `None` when poe2scout is unavailable (the build cost's unit and
    /// divine price are used then).
    pub rates: Option<&'a dyn Rates>,
    /// Items the player has in each slot (PoB slot name). Empty until the player can
    /// register their gear: a slot without one counts as empty, so the plan says where to
    /// invest first to reach the build.
    pub equipped: &'a [(String, Item)],
    /// Budget in divines; `None` = no limit.
    pub budget_divines: Option<f64>,
    /// Only suggestions for this slot (the plan is always build-wide).
    pub slot: Option<&'a str>,
}

/// Ranked suggestions, as the issue specifies them: the build cost tiers are the "buy"
/// options, craft plans enter when there are any, and the checked item competes in every
/// slot it fits. Sorted by `gain_per_divine` (best first; options without a price last),
/// then by gain, slot order and option order, so the same inputs give the same order.
/// With a budget, options that cost more are left out.
pub fn suggest(
    profile: &BuildProfile,
    cost: Option<&BuildCostSummary>,
    checked: Option<(&Item, Option<Price>)>,
    plans: &[CraftPlanSummary],
    rates: &dyn Rates,
    budget_divines: Option<f64>,
) -> Vec<UpgradeSuggestion> {
    let checked = checked
        .as_ref()
        .map(|(item, price)| (*item, price.as_ref()));
    report(&Inputs {
        profile,
        cost,
        checked,
        plans,
        rates: Some(rates),
        equipped: &[],
        budget_divines,
        slot: None,
    })
    .suggestions
}

/// The suggestions and the build-wide plan in both views.
pub fn report(inputs: &Inputs) -> UpgradeReport {
    let mut notes = Vec::new();
    let base_unit = inputs
        .rates
        .map(|r| r.base_unit().to_string())
        .or_else(|| inputs.cost.and_then(|c| c.unit.clone()));
    let divine_price = inputs
        .rates
        .and_then(|r| r.divine_price())
        .or_else(|| inputs.cost.and_then(|c| c.divine_price))
        .filter(|d| *d > 0.0);
    match inputs.cost {
        None => notes
            .push("No build price yet: click \"Price this build\" to add the buy options.".into()),
        Some(c) if c.partial => notes.push(
            "The last build price is partial: slots it could not price have no buy option.".into(),
        ),
        Some(_) => {}
    }
    if inputs.plans.is_empty() {
        notes.push("No craft plans: only keeping and buying are compared.".into());
    }
    let Some(base_unit) = base_unit else {
        notes.push("No currency prices (poe2scout unavailable): nothing can be priced.".into());
        return UpgradeReport {
            suggestions: Vec::new(),
            expected: None,
            conservative: None,
            notes,
        };
    };
    if divine_price.is_none() {
        notes.push("No divine price: gain per divine and budgets in divines are off.".into());
    }
    let money = Money {
        base_unit,
        divine_price,
        league: inputs
            .rates
            .map(|r| r.league().to_string())
            .or_else(|| inputs.cost.and_then(|c| c.league.clone())),
        rates: inputs.rates,
    };
    let slots = slot_options(
        &OptionInputs {
            targets: &inputs.profile.slots,
            cost: inputs.cost,
            checked: inputs.checked,
            plans: inputs.plans,
            equipped: inputs.equipped,
        },
        &money,
    );
    let budget = match (inputs.budget_divines, divine_price) {
        (None, _) => Some(None),
        (Some(b), Some(d)) => Some(Some(b.max(0.0) * d)),
        (Some(_), None) => None,
    };

    let mut suggestions: Vec<(usize, usize, UpgradeSuggestion)> = Vec::new();
    for (s, slot_opts) in slots.iter().enumerate() {
        if let Some(wanted) = inputs.slot
            && !slot_opts.target.slots.iter().any(|t| t == wanted)
        {
            continue;
        }
        let keep = slot_opts.keep();
        let before = slot_opts.wants.value(keep);
        for (o, option) in slot_opts.options.iter().enumerate().skip(1) {
            let Some(source) = option.source.clone() else {
                continue;
            };
            let cost = option.cost(false);
            if let (Some(Some(limit)), Some(c)) = (budget, cost)
                && c > limit + 1e-9
            {
                continue;
            }
            let mut comparison = compare::comparison(
                &slot_opts.slot,
                &slot_opts.wants,
                known(keep),
                &option.stats,
            );
            comparison.score = slot_opts.wants.value(&option.stats) - before;
            let gain_per_divine = cost.and_then(|c| per_divine(comparison.score, c, divine_price));
            suggestions.push((
                s,
                o,
                UpgradeSuggestion {
                    comparison,
                    source,
                    cost,
                    gain_per_divine,
                },
            ));
        }
    }
    suggestions.sort_by(|a, b| {
        let key = |x: &(usize, usize, UpgradeSuggestion)| x.2.gain_per_divine;
        match (key(a), key(b)) {
            (Some(x), Some(y)) => y.total_cmp(&x),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        }
        .then_with(|| b.2.comparison.score.total_cmp(&a.2.comparison.score))
        .then_with(|| {
            slot::slot_rank(&a.2.comparison.slot).cmp(&slot::slot_rank(&b.2.comparison.slot))
        })
        .then_with(|| (a.0, a.1).cmp(&(b.0, b.1)))
    });
    let suggestions = suggestions.into_iter().map(|(_, _, s)| s).collect();

    let (expected, conservative) = match budget {
        Some(budget) if slots.iter().any(|s| s.options.len() > 1) => {
            let problem = Problem::new(&slots);
            let view = |view: RiskView| {
                let conservative = view == RiskView::Conservative;
                let (choice, solver) = optimize::solve(&problem, conservative, budget);
                optimize::plan(&problem, &choice, solver, view, budget, &money)
            };
            (
                Some(view(RiskView::Expected)),
                Some(view(RiskView::Conservative)),
            )
        }
        Some(_) => {
            notes.push("Nothing to plan yet: no slot has a priced option.".into());
            (None, None)
        }
        None => {
            notes.push("A budget in divines needs the divine price.".into());
            (None, None)
        }
    };
    UpgradeReport {
        suggestions,
        expected,
        conservative,
        notes,
    }
}

/// [`compare`] for the slot named `slot`, or `None` when the build has no item there or
/// the item can't go there (e.g. a helmet against "Ring 1"; a ring fits "Ring 1" and
/// "Ring 2").
pub fn compare_slot(
    profile: &BuildProfile,
    slot: &str,
    candidate: &Item,
) -> Option<SlotComparison> {
    let target = profile.slot(slot)?;
    fits_slot(candidate.item_class.as_deref(), slot).then(|| compare(target, Some(slot), candidate))
}

#[cfg(test)]
mod tests {
    //! The optimizer against brute force on small builds.

    use domain::{BuildCostSummary, PriceOrigin, SlotCostSummary, SlotTarget, Solver};

    use super::*;
    use crate::options::Money;

    fn ring(slot: &str, text: &str) -> SlotTarget {
        let item = item_parser::parse(text).unwrap();
        SlotTarget::from_item(vec![slot.into()], &item)
    }

    const FIRE_LIFE: &str = "Item Class: Rings\nRarity: Rare\nA\nGold Ring\n--------\n\
        Item Level: 80\n--------\n+30% to Fire Resistance\n+60 to maximum Life\n";
    const FIRE_MANA: &str = "Item Class: Rings\nRarity: Rare\nB\nGold Ring\n--------\n\
        Item Level: 80\n--------\n+30% to Fire Resistance\n+40 to maximum Mana\n";
    const CHECKED: &str = "Item Class: Rings\nRarity: Rare\nC\nGold Ring\n--------\n\
        Item Level: 80\n--------\n+45% to Fire Resistance\n+90 to maximum Life\n";

    fn base_price(base: f64) -> Price {
        Price {
            origin: PriceOrigin::Trade,
            league: None,
            value: base,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            base_value: Some(base),
            listings: None,
            url: None,
        }
    }

    fn money() -> Money<'static> {
        Money {
            base_unit: "Exalted Orb".into(),
            divine_price: Some(100.0),
            league: None,
            rates: None,
        }
    }

    fn cost(slots: &[(&str, [f64; 3])]) -> BuildCostSummary {
        BuildCostSummary {
            unit: Some("Exalted Orb".into()),
            divine_price: Some(100.0),
            slots: slots
                .iter()
                .map(|(slot, t)| SlotCostSummary {
                    slots: vec![slot.to_string()],
                    name: slot.to_string(),
                    origin: Some(PriceOrigin::Trade),
                    budget: Some(t[0]),
                    recommended: Some(t[1]),
                    ideal: Some(t[2]),
                })
                .collect(),
            ..BuildCostSummary::default()
        }
    }

    /// Best real value over every feasible choice.
    fn brute_force(problem: &Problem, slots: &[options::SlotOptions], budget: f64) -> f64 {
        let sizes: Vec<usize> = slots.iter().map(|s| s.options.len()).collect();
        let mut choice = vec![0; sizes.len()];
        let mut best = f64::NEG_INFINITY;
        loop {
            let cost: Option<f64> = choice
                .iter()
                .enumerate()
                .map(|(s, &o)| slots[s].options[o].cost(false))
                .sum();
            let exclusive = choice
                .iter()
                .enumerate()
                .filter(|(s, o)| slots[*s].options[**o].exclusive)
                .count();
            if cost.is_some_and(|c| c <= budget + 1e-9) && exclusive <= 1 {
                best = best.max(problem.value(&choice));
            }
            let mut i = 0;
            loop {
                if i == sizes.len() {
                    return best;
                }
                choice[i] += 1;
                if choice[i] < sizes[i] {
                    break;
                }
                choice[i] = 0;
                i += 1;
            }
        }
    }

    fn check(
        targets: &[SlotTarget],
        cost: &BuildCostSummary,
        checked: Option<(&Item, Option<&Price>)>,
        budgets: &[f64],
    ) -> Vec<Solver> {
        let slots = options::slot_options(
            &options::OptionInputs {
                targets,
                cost: Some(cost),
                checked,
                plans: &[],
                equipped: &[],
            },
            &money(),
        );
        let problem = Problem::new(&slots);
        budgets
            .iter()
            .map(|&budget| {
                let (choice, solver) = optimize::solve(&problem, false, Some(budget));
                let cost: f64 = choice
                    .iter()
                    .enumerate()
                    .map(|(s, &o)| slots[s].options[o].cost(false).unwrap())
                    .sum();
                assert!(cost <= budget + 1e-9, "over budget: {cost} > {budget}");
                let best = brute_force(&problem, &slots, budget);
                let value = problem.value(&choice);
                assert!(
                    value >= best - 1e-9,
                    "budget {budget}: {value} < {best} ({solver:?})"
                );
                solver
            })
            .collect()
    }

    #[test]
    fn optimal_on_additive_stats() {
        let targets = [ring("Ring 1", FIRE_LIFE), ring("Ring 2", FIRE_MANA)];
        let cost = cost(&[
            ("Ring 1", [20.0, 60.0, 200.0]),
            ("Ring 2", [10.0, 40.0, 150.0]),
        ]);
        let budgets = [0.0, 10.0, 30.0, 70.0, 100.0, 210.0, 260.0, 400.0];
        let solvers = check(&targets, &cost, None, &budgets);
        assert!(solvers.contains(&Solver::ExactDp));
    }

    #[test]
    fn pooled_resistance_falls_back_to_tabu_and_stays_optimal() {
        // Both ideal tiers overshoot the build's total fire resistance: the relaxation
        // counts it twice, the real value only up to the need.
        let targets = [ring("Ring 1", FIRE_LIFE), ring("Ring 2", FIRE_MANA)];
        let cost = cost(&[
            ("Ring 1", [20.0, 60.0, 80.0]),
            ("Ring 2", [10.0, 40.0, 50.0]),
        ]);
        let solvers = check(&targets, &cost, None, &[130.0, 200.0]);
        assert!(solvers.contains(&Solver::DpTabu), "{solvers:?}");
    }

    #[test]
    fn checked_item_goes_in_one_slot_only() {
        let targets = [ring("Ring 1", FIRE_LIFE), ring("Ring 2", FIRE_LIFE)];
        let cost = cost(&[
            ("Ring 1", [20.0, 60.0, 200.0]),
            ("Ring 2", [20.0, 60.0, 200.0]),
        ]);
        let checked = item_parser::parse(CHECKED).unwrap();
        // No price: the checked item can't be planned at all.
        check(&targets, &cost, Some((&checked, None)), &[50.0, 500.0]);
        let price = base_price(30.0);
        check(
            &targets,
            &cost,
            Some((&checked, Some(&price))),
            &[25.0, 50.0, 500.0],
        );
    }

    #[test]
    fn matches_brute_force_on_random_prices() {
        let boots = "Item Class: Boots\nRarity: Rare\nD\nLeather Boots\n--------\n\
            Item Level: 80\n--------\n+25% to Cold Resistance\n+20% to Fire Resistance\n\
            25% increased Movement Speed\n";
        let targets = [
            ring("Ring 1", FIRE_LIFE),
            ring("Ring 2", FIRE_MANA),
            ring("Boots", boots),
        ];
        let checked = item_parser::parse(CHECKED).unwrap();
        let mut seed = 0x1234_5678_u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) % 300) as f64 + 1.0
        };
        for _ in 0..40 {
            let mut tiers = || {
                let mut t = [next(), next(), next()];
                t.sort_by(f64::total_cmp);
                t
            };
            let cost = cost(&[("Ring 1", tiers()), ("Ring 2", tiers()), ("Boots", tiers())]);
            let budgets = [next(), next() * 2.0, next() * 3.0];
            let price = base_price(next());
            check(&targets, &cost, Some((&checked, Some(&price))), &budgets);
        }
    }
}
