//! The ways to fill each slot: keep what is there, buy it at a build cost tier, craft it
//! with a plan from the crafting engine, or use the item just checked.

use domain::{
    BuildCostSummary, CraftPlanSummary, Price, PriceOrigin, Rates, SlotCostSummary, SlotTarget,
    Text, UpgradeSource,
};
use item_parser::Item;

use crate::compare::fits_slot;
use crate::stats::{StatVec, Wants, is_pseudo, item_stats};

/// Fraction of the build's values each build cost tier searches for
/// (`pricing::build_cost`: budget 70% of the main stats, recommended 90% of all, ideal
/// 110% of all).
pub(crate) const BUDGET_FRACTION: f64 = 0.7;
pub(crate) const RECOMMENDED_FRACTION: f64 = 0.9;
pub(crate) const IDEAL_FRACTION: f64 = 1.1;
/// Stats the budget tier keeps (`pricing::build_cost::BUDGET_MAX_STATS`).
pub(crate) const BUDGET_MAX_STATS: usize = 3;

/// A craft's cost distribution, for the chance a plan fits the budget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CraftCost {
    pub mean: f64,
    pub std_dev: Option<f64>,
    pub p50: Option<f64>,
    pub p90: Option<f64>,
}

impl CraftCost {
    /// The cost counted in the conservative view: p90, else the mean.
    pub fn conservative(&self) -> f64 {
        self.p90.map_or(self.mean, |p| p.max(self.mean))
    }
}

/// One way to fill a slot.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Opt {
    /// `None` for "keep what is there".
    pub source: Option<UpgradeSource>,
    pub stats: StatVec,
    /// Fixed cost (buy, checked item) in the base unit, or the craft's distribution.
    /// `None` (and no craft) when not priced.
    pub fixed_cost: Option<f64>,
    pub craft: Option<CraftCost>,
    /// The checked item: only one slot can take it.
    pub exclusive: bool,
    /// What to do, for "invest here first".
    pub guide: Vec<String>,
    /// `guide` as codes for the overlay's language, one per line.
    pub guide_texts: Vec<Text>,
    /// Short label for notes ("Ring 1: recommended tier").
    pub label: String,
}

impl Opt {
    pub fn cost(&self, conservative: bool) -> Option<f64> {
        match (&self.craft, self.fixed_cost) {
            (Some(c), _) if conservative => Some(c.conservative()),
            (Some(c), _) => Some(c.mean),
            (None, cost) => cost,
        }
    }

    pub fn is_keep(&self) -> bool {
        self.source.is_none()
    }
}

/// A slot of the build and its options; option 0 is always "keep".
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SlotOptions {
    /// Canonical slot name.
    pub slot: String,
    pub target: SlotTarget,
    pub wants: Wants,
    pub options: Vec<Opt>,
    /// Options left out for lack of a price ("Ring 1: buy (ideal)").
    pub unpriced: Vec<String>,
}

impl SlotOptions {
    pub fn keep(&self) -> &StatVec {
        &self.options[0].stats
    }
}

/// Money context: the base unit and the divine price, for display and conversions.
pub(crate) struct Money<'a> {
    pub base_unit: String,
    pub divine_price: Option<f64>,
    pub league: Option<String>,
    pub rates: Option<&'a dyn Rates>,
}

impl Money<'_> {
    pub fn show(&self, base: f64) -> String {
        match self.divine_price.filter(|d| *d > 0.0) {
            Some(d) => format!("{:.2} div", base / d),
            None => format!("{base:.0} {}", self.base_unit),
        }
    }

    /// [`Money::show`] as a code: the raw amount (the overlay formats it for its
    /// language) and the unit's game name.
    pub fn text(&self, base: f64) -> Text {
        match self.divine_price.filter(|d| *d > 0.0) {
            Some(d) => Text::new("money_div", &[("amount", (base / d).to_string())]),
            None => Text::new("money_unit", &[("amount", base.to_string())]).with(
                "unit",
                Text::new("game_name", &[("name", self.base_unit.clone())]),
            ),
        }
    }
}

pub(crate) struct OptionInputs<'a> {
    pub targets: &'a [SlotTarget],
    pub cost: Option<&'a BuildCostSummary>,
    pub checked: Option<(&'a Item, Option<&'a Price>)>,
    pub plans: &'a [CraftPlanSummary],
    pub equipped: &'a [(String, Item)],
}

/// Every slot's options, in the build's slot order.
pub(crate) fn slot_options(inputs: &OptionInputs, money: &Money) -> Vec<SlotOptions> {
    let checked_stats = inputs.checked.map(|(item, _)| item_stats(item));
    inputs
        .targets
        .iter()
        .filter_map(|target| {
            let slot = target.slot()?.to_string();
            let wants = Wants::of(target);
            let keep = inputs
                .equipped
                .iter()
                .find(|(s, _)| target.slots.contains(s))
                .map(|(_, item)| item_stats(item))
                .unwrap_or_default();
            let mut unpriced = Vec::new();
            let mut options = vec![Opt {
                source: None,
                stats: keep,
                fixed_cost: Some(0.0),
                craft: None,
                exclusive: false,
                guide: Vec::new(),
                guide_texts: Vec::new(),
                label: format!("{slot}: keep"),
            }];
            if let Some(cost) = inputs.cost
                && let Some(priced) = cost.slots.iter().find(|s| overlaps(&s.slots, target))
            {
                buy_options(
                    &slot,
                    target,
                    &wants,
                    priced,
                    cost,
                    money,
                    &mut options,
                    &mut unpriced,
                );
            }
            for plan in inputs.plans {
                let for_slot = plan
                    .target
                    .slot
                    .as_deref()
                    .is_some_and(|s| target.slots.iter().any(|t| t == s));
                if for_slot && !target.is_unique() {
                    match craft_option(&slot, &wants, plan, money) {
                        Ok(option) => options.push(option),
                        Err(label) => unpriced.push(label),
                    }
                }
            }
            if let (Some((item, price)), Some(stats)) = (inputs.checked, &checked_stats)
                && target
                    .slots
                    .iter()
                    .any(|s| fits_slot(item.item_class.as_deref(), s))
            {
                options.push(checked_option(&slot, item, price, stats.clone(), money));
            }
            Some(SlotOptions {
                slot,
                target: target.clone(),
                wants,
                options,
                unpriced,
            })
        })
        .collect()
}

fn overlaps(slots: &[String], target: &SlotTarget) -> bool {
    slots.iter().any(|s| target.slots.contains(s))
}

#[allow(clippy::too_many_arguments)]
fn buy_options(
    slot: &str,
    target: &SlotTarget,
    wants: &Wants,
    priced: &SlotCostSummary,
    cost: &BuildCostSummary,
    money: &Money,
    options: &mut Vec<Opt>,
    unpriced: &mut Vec<String>,
) {
    if cost.unit.as_deref() != Some(money.base_unit.as_str()) {
        return;
    }
    let origin = priced.origin.unwrap_or(PriceOrigin::Trade);
    if target.is_unique() {
        // One poe2scout price for every tier: the unique itself.
        let Some(value) = priced.recommended.or(priced.budget).or(priced.ideal) else {
            return;
        };
        let name = target.unique_name.as_deref().unwrap_or(&target.name);
        options.push(Opt {
            source: Some(UpgradeSource::Buy {
                tier: "unique".into(),
                price: price(value, origin, money),
            }),
            stats: wants.as_stats(),
            fixed_cost: Some(value),
            craft: None,
            exclusive: false,
            guide: vec![
                format!("Buy {name} for {slot}."),
                format!("About {} ({}).", money.show(value), origin_text(origin)),
            ],
            guide_texts: vec![
                Text::new(
                    "up_buy_unique",
                    &[("name", name.to_string()), ("slot", slot.to_string())],
                ),
                Text::new("up_about", &[])
                    .with("price", money.text(value))
                    .with("origin", origin_code(origin)),
            ],
            label: format!("{slot}: buy {name}"),
        });
        return;
    }
    let main = budget_keys(wants);
    let tiers: [(&str, Option<f64>, StatVec, &str); 3] = [
        (
            "budget",
            priced.budget,
            wants.scaled(BUDGET_FRACTION, |w| main.contains(&w.key)),
            "its main stats (up to 3) at 70% or more of the build's values",
        ),
        (
            "recommended",
            priced.recommended,
            wants.scaled(RECOMMENDED_FRACTION, |_| true),
            "every stat at 90% or more of the build's values",
        ),
        (
            "ideal",
            priced.ideal,
            wants.scaled(IDEAL_FRACTION, |_| true),
            "every stat at 110% or more of the build's values",
        ),
    ];
    for (tier, value, stats, what) in tiers {
        let label = format!("{slot}: buy ({tier})");
        let Some(value) = value else {
            unpriced.push(label);
            continue;
        };
        options.push(Opt {
            source: Some(UpgradeSource::Buy {
                tier: tier.into(),
                price: price(value, origin, money),
            }),
            stats,
            fixed_cost: Some(value),
            craft: None,
            exclusive: false,
            guide: vec![
                format!(
                    "Buy a {} for {slot} on trade, {tier} tier: {what}.",
                    target.base_type.as_deref().unwrap_or(&target.name)
                ),
                format!(
                    "About {}: median of the cheapest listings from your last \"Price this \
                     build\" ({}). Search it again on the trade site before buying.",
                    money.show(value),
                    origin_text(origin)
                ),
            ],
            guide_texts: vec![
                Text::new(
                    "up_buy_tier",
                    &[
                        (
                            "base",
                            target
                                .base_type
                                .as_deref()
                                .unwrap_or(&target.name)
                                .to_string(),
                        ),
                        ("slot", slot.to_string()),
                    ],
                )
                .with("tier", Text::new(&format!("up_tier_{tier}"), &[]))
                .with("what", Text::new(&format!("up_what_{tier}"), &[])),
                Text::new("up_about_trade", &[])
                    .with("price", money.text(value))
                    .with("origin", origin_code(origin)),
            ],
            label,
        });
    }
}

/// The craft option, or its label when the plan has no cost in the base unit.
fn craft_option(
    slot: &str,
    wants: &Wants,
    plan: &CraftPlanSummary,
    money: &Money,
) -> Result<Opt, String> {
    let label = format!("{slot}: craft ({})", plan.method);
    let stats = wants.scaled(1.0, |w| w.craftable);
    let Some(mean) = plan
        .expected_cost
        .filter(|_| plan.base_unit == money.base_unit)
    else {
        return Err(label);
    };
    let craft = CraftCost {
        mean,
        std_dev: plan.cost_std_dev,
        p50: plan.p50,
        p90: plan.p90,
    };
    let mut guide = vec![format!(
        "Craft {} for {slot} with {} (estimate, {}): expected {}{}.",
        plan.target.base_type.as_deref().unwrap_or("the base"),
        plan.method,
        match plan.figures {
            domain::Figures::Exact => "exact odds",
            domain::Figures::Simulated => "simulated",
        },
        money.show(mean),
        plan.p90
            .map(|c| format!(", 9 in 10 crafts under {}", money.show(c)))
            .unwrap_or_default(),
    )];
    let mut guide_texts = vec![
        Text::new("up_craft", &[("slot", slot.to_string())])
            .with("mean", money.text(mean))
            .with(
                "base",
                plan.target
                    .base_type
                    .as_deref()
                    .map_or_else(|| Text::new("up_the_base", &[]), Text::plain),
            )
            .with(
                "method",
                plan.method_text
                    .clone()
                    .unwrap_or_else(|| Text::plain(plan.method.clone())),
            )
            .with(
                "figures",
                Text::new(
                    match plan.figures {
                        domain::Figures::Exact => "up_figures_exact",
                        domain::Figures::Simulated => "up_figures_simulated",
                    },
                    &[],
                ),
            )
            .with(
                "p90",
                plan.p90.map_or_else(
                    || Text::plain(""),
                    |c| Text::new("up_p90", &[]).with("price", money.text(c)),
                ),
            ),
    ];
    guide.extend(plan.steps.iter().cloned());
    if plan.step_texts.len() == plan.steps.len() {
        guide_texts.extend(plan.step_texts.iter().cloned());
    } else {
        guide_texts.extend(plan.steps.iter().map(|s| Text::plain(s.clone())));
    }
    if !plan.unpriced.is_empty() {
        guide.push(format!(
            "Not counted in the cost (no price): {}.",
            plan.unpriced.join(", ")
        ));
        guide_texts.push(Text::new(
            "up_unpriced",
            &[("names", plan.unpriced.join(", "))],
        ));
    }
    Ok(Opt {
        source: Some(UpgradeSource::Craft {
            plan: Box::new(plan.clone()),
        }),
        stats,
        fixed_cost: None,
        craft: Some(craft),
        exclusive: false,
        guide,
        guide_texts,
        label,
    })
}

fn checked_option(
    slot: &str,
    item: &Item,
    price: Option<&Price>,
    stats: StatVec,
    money: &Money,
) -> Opt {
    let base = price.and_then(|p| {
        p.base_value
            .or_else(|| money.rates.and_then(|r| r.to_base(p.value, &p.unit)))
    });
    let name = item.name.clone().unwrap_or_else(|| item.base_type.clone());
    let mut guide = vec![format!(
        "Buy the item you just checked ({name}) for {slot}."
    )];
    match (price, base) {
        (Some(p), Some(b)) => guide.push(format!(
            "About {} ({}).",
            money.show(b),
            origin_text(p.origin)
        )),
        _ => guide.push("It has no price yet.".into()),
    }
    Opt {
        guide_texts: Vec::new(),
        source: Some(UpgradeSource::Checked {
            price: price.cloned(),
        }),
        stats,
        fixed_cost: base,
        craft: None,
        exclusive: true,
        guide,
        label: format!("{slot}: the checked item"),
    }
}

fn price(base: f64, origin: PriceOrigin, money: &Money) -> Price {
    Price {
        origin,
        league: money.league.clone(),
        value: base,
        unit: money.base_unit.clone(),
        low: None,
        high: None,
        base_value: Some(base),
        listings: None,
        url: None,
    }
}

fn origin_code(origin: PriceOrigin) -> Text {
    Text::new(
        match origin {
            PriceOrigin::Poe2scout => "up_origin_poe2scout",
            PriceOrigin::Trade => "up_origin_trade",
            PriceOrigin::CraftEstimate => "up_origin_craft",
        },
        &[],
    )
}

pub(crate) fn origin_text(origin: PriceOrigin) -> &'static str {
    match origin {
        PriceOrigin::Poe2scout => "poe2scout",
        PriceOrigin::Trade => "trade",
        PriceOrigin::CraftEstimate => "craft estimate",
    }
}

/// The budget tier's stats of a slot, as the build cost searches them: pseudo totals
/// (life, resistances, attributes…) first, then explicit lines, at most
/// [`BUDGET_MAX_STATS`].
pub(crate) fn budget_keys(wants: &Wants) -> Vec<String> {
    let mut keys: Vec<&crate::stats::Want> = wants.0.iter().filter(|w| is_pseudo(&w.key)).collect();
    keys.extend(wants.0.iter().filter(|w| !is_pseudo(&w.key) && w.explicit));
    keys.into_iter()
        .take(BUDGET_MAX_STATS)
        .map(|w| w.key.clone())
        .collect()
}
