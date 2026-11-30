//! Comparison, ranking and the build-wide plan with fixture items.

use domain::{
    BuildCostSummary, BuildProfile, CraftPlanSummary, CraftTarget, Figures, PriceOrigin, Rates,
    RiskView, SlotCostSummary, SlotTarget, Solver, UpgradeSource, WeightsOrigin,
};
use item_parser::Item;
use upgrades::{Inputs, compare, compare_slot, report, slots_for, suggest};

fn item(name: &str) -> Item {
    let path = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    item_parser::parse(&text).unwrap()
}

struct Fixed;

impl Rates for Fixed {
    fn league(&self) -> &str {
        "Standard"
    }
    fn base_unit(&self) -> &str {
        "Exalted Orb"
    }
    fn divine_price(&self) -> Option<f64> {
        Some(100.0)
    }
    fn value_of(&self, currency: &str) -> Option<f64> {
        (currency == "Divine Orb").then_some(100.0)
    }
}

/// Two rings, boots and a unique helmet.
fn profile() -> BuildProfile {
    BuildProfile {
        class_name: Some("Ranger".into()),
        slots: vec![
            SlotTarget::from_item(vec!["Helmet".into()], &item("unique_helmet")),
            SlotTarget::from_item(vec!["Boots".into()], &item("rare_boots")),
            SlotTarget::from_item(vec!["Ring 1".into()], &item("rare_ring_simple")),
            SlotTarget::from_item(vec!["Ring 2".into()], &item("rare_ring_simple")),
        ],
        ..BuildProfile::default()
    }
}

fn slot_cost(slot: &str, origin: PriceOrigin, tiers: [Option<f64>; 3]) -> SlotCostSummary {
    SlotCostSummary {
        slots: vec![slot.into()],
        name: slot.into(),
        origin: Some(origin),
        budget: tiers[0],
        recommended: tiers[1],
        ideal: tiers[2],
    }
}

/// Prices in exalts (100 per divine).
fn cost() -> BuildCostSummary {
    BuildCostSummary {
        league: Some("Standard".into()),
        unit: Some("Exalted Orb".into()),
        divine_price: Some(100.0),
        slots: vec![
            slot_cost("Helmet", PriceOrigin::Poe2scout, [Some(300.0); 3]),
            slot_cost(
                "Boots",
                PriceOrigin::Trade,
                [Some(50.0), Some(150.0), Some(600.0)],
            ),
            slot_cost(
                "Ring 1",
                PriceOrigin::Trade,
                [Some(40.0), Some(120.0), Some(500.0)],
            ),
            slot_cost(
                "Ring 2",
                PriceOrigin::Trade,
                [Some(40.0), Some(120.0), Some(500.0)],
            ),
        ],
        ..BuildCostSummary::default()
    }
}

/// Every step's guide codes say exactly its English lines (plain lines pass as is).
fn guides_render(plan: &domain::InvestmentPlan) {
    let catalog = domain::catalog::english();
    for step in &plan.steps {
        let rendered: Vec<String> = step
            .guide_texts
            .iter()
            .map(|t| domain::catalog::render(t, &catalog).expect("known code"))
            .collect();
        assert_eq!(rendered, step.guide);
    }
}

fn boots_plan(expected: f64, p90: f64) -> CraftPlanSummary {
    let target = profile().slot("Boots").cloned().unwrap();
    CraftPlanSummary {
        method_text: Some(domain::Text::new("strategy_essence_spam_preset", &[])),
        step_texts: Vec::new(),
        target: CraftTarget::from_slot(&target).unwrap(),
        method: "Essence spam".into(),
        base_unit: "Exalted Orb".into(),
        expected_cost: Some(expected),
        cost_std_dev: Some(expected * 0.8),
        p10: Some(expected * 0.3),
        p50: Some(expected * 0.8),
        p90: Some(p90),
        success_chance: Some(0.1),
        expected_attempts: Some(10.0),
        figures: Figures::Exact,
        steps: vec![
            "Use a Greater Essence of the Body; stop when life and fire resistance hit.".into(),
        ],
        unpriced: Vec::new(),
        data_version: "test".into(),
        weights: WeightsOrigin::Data,
        flow: Vec::new(),
        cost_quantiles: Vec::new(),
        flow_approximate: false,
    }
}

fn inputs<'a>(
    profile: &'a BuildProfile,
    cost: Option<&'a BuildCostSummary>,
    plans: &'a [CraftPlanSummary],
    budget: Option<f64>,
) -> Inputs<'a> {
    Inputs {
        profile,
        cost,
        checked: None,
        plans,
        rates: Some(&Fixed),
        equipped: &[],
        budget_divines: budget,
        slot: None,
    }
}

#[test]
fn better_candidate_scores_above_zero_and_meets_the_target() {
    let profile = profile();
    let ring = profile.slot("Ring 1").unwrap();
    let cmp = compare(ring, Some("Ring 1"), &item("rare_ring_better"));
    assert!(cmp.score > 0.0, "{}", cmp.score);
    assert!(cmp.meets_target);
    let life = cmp
        .deltas
        .iter()
        .find(|d| d.template == "+# total maximum Life")
        .unwrap();
    assert_eq!(
        (life.current, life.candidate, life.target),
        (Some(68.0), Some(80.0), Some(68.0))
    );
}

#[test]
fn worse_candidate_scores_below_zero() {
    let profile = profile();
    let cmp = compare(
        profile.slot("Ring 1").unwrap(),
        None,
        &item("rare_ring_worse"),
    );
    assert!(cmp.score < 0.0);
    assert!(!cmp.meets_target);
}

#[test]
fn same_item_scores_zero() {
    let profile = profile();
    let cmp = compare(
        profile.slot("Ring 2").unwrap(),
        None,
        &item("rare_ring_simple"),
    );
    assert!(cmp.score.abs() < 1e-9);
    assert!(cmp.meets_target);
    assert_eq!(cmp.slot, "Ring 2");
}

#[test]
fn slot_without_a_target_is_not_compared() {
    let mut profile = profile();
    profile.slots.retain(|s| s.slot() != Some("Boots"));
    assert!(compare_slot(&profile, "Boots", &item("rare_boots")).is_none());
    assert!(compare_slot(&profile, "Gloves", &item("rare_ring_better")).is_none());
}

#[test]
fn item_class_without_a_slot_is_not_compared() {
    let profile = profile();
    let orb = item("currency_chaos_orb");
    assert!(slots_for(&profile.slots, orb.item_class.as_deref()).is_empty());
    assert!(compare_slot(&profile, "Ring 1", &orb).is_none());
    // A ring can't go in the helmet slot.
    assert!(compare_slot(&profile, "Helmet", &item("rare_ring_better")).is_none());
}

#[test]
fn rings_compare_with_ring_1_or_ring_2() {
    let profile = profile();
    let ring = item("rare_ring_better");
    assert_eq!(
        slots_for(&profile.slots, ring.item_class.as_deref()),
        ["Ring 1", "Ring 2"]
    );
    assert_eq!(
        compare_slot(&profile, "Ring 1", &ring).unwrap().slot,
        "Ring 1"
    );
    assert_eq!(
        compare_slot(&profile, "Ring 2", &ring).unwrap().slot,
        "Ring 2"
    );
}

#[test]
fn suggestions_rank_by_gain_per_divine_with_origin() {
    let profile = profile();
    let cost = cost();
    let list = suggest(&profile, Some(&cost), None, &[], &Fixed, None);
    assert!(!list.is_empty());
    let rates: Vec<f64> = list.iter().map(|s| s.gain_per_divine.unwrap()).collect();
    assert!(rates.windows(2).all(|w| w[0] >= w[1]), "{rates:?}");
    for s in &list {
        match &s.source {
            UpgradeSource::Buy { price, .. } => {
                assert!(matches!(
                    price.origin,
                    PriceOrigin::Trade | PriceOrigin::Poe2scout
                ));
                assert_eq!(price.base_value, s.cost);
            }
            other => panic!("only buy options without plans or a check: {other:?}"),
        }
    }
    // Same inputs, same order.
    assert_eq!(
        list,
        suggest(&profile, Some(&cost), None, &[], &Fixed, None)
    );
}

#[test]
fn budget_filters_suggestions() {
    let profile = profile();
    let cost = cost();
    let list = suggest(&profile, Some(&cost), None, &[], &Fixed, Some(1.0));
    assert!(list.iter().all(|s| s.cost.unwrap() <= 100.0));
    assert!(!list.is_empty());
}

#[test]
fn checked_item_competes_in_both_ring_slots() {
    let profile = profile();
    let ring = item("rare_ring_better");
    let price = domain::Price {
        origin: PriceOrigin::Trade,
        league: Some("Standard".into()),
        value: 0.5,
        unit: "Divine Orb".into(),
        low: None,
        high: None,
        base_value: None,
        listings: Some(10),
        url: None,
    };
    let list = suggest(
        &profile,
        None,
        Some((&ring, Some(price))),
        &[],
        &Fixed,
        None,
    );
    let slots: Vec<&str> = list.iter().map(|s| s.comparison.slot.as_str()).collect();
    assert_eq!(slots, ["Ring 1", "Ring 2"]);
    assert_eq!(list[0].cost, Some(50.0));
}

#[test]
fn without_build_cost_the_report_asks_for_the_click() {
    let profile = profile();
    let report = report(&inputs(&profile, None, &[], Some(5.0)));
    assert!(report.suggestions.is_empty());
    assert!(report.expected.is_none());
    assert!(report.notes.iter().any(|n| n.contains("Price this build")));
}

#[test]
fn short_budget_picks_the_best_combination_that_fits() {
    let profile = profile();
    let cost = cost();
    let report = report(&inputs(&profile, Some(&cost), &[], Some(3.0)));
    let plan = report.expected.unwrap();
    assert!(plan.total_cost <= 300.0 + 1e-9);
    assert!(plan.total_gain > 0.0);
    assert_eq!(plan.fit_chance, Some(1.0));
    // Steps are ordered by marginal gain per divine and add up.
    let rates: Vec<f64> = plan
        .steps
        .iter()
        .map(|s| s.suggestion.gain_per_divine.unwrap())
        .collect();
    assert!(rates.windows(2).all(|w| w[0] >= w[1] - 1e-9), "{rates:?}");
    let gain: f64 = plan.steps.iter().map(|s| s.marginal_gain).sum();
    assert!((gain - plan.total_gain).abs() < 1e-9);
    assert_eq!(plan.steps.last().unwrap().cumulative_cost, plan.total_cost);
    assert!(plan.steps.iter().all(|s| !s.guide.is_empty()));
    guides_render(&plan);
    // A bigger budget never plans less gain.
    let more = upgrades::report(&inputs(&profile, Some(&cost), &[], Some(30.0)));
    assert!(more.expected.unwrap().total_gain >= plan.total_gain - 1e-9);
}

#[test]
fn no_budget_plans_the_best_of_every_slot() {
    let profile = profile();
    let cost = cost();
    let plan = report(&inputs(&profile, Some(&cost), &[], None))
        .expected
        .unwrap();
    assert_eq!(plan.solver, Solver::Unbounded);
    assert_eq!(plan.steps.len(), 4);
    assert_eq!(plan.fit_chance, None);
}

#[test]
fn without_crafting_only_keep_and_buy() {
    let profile = profile();
    let cost = cost();
    let report = report(&inputs(&profile, Some(&cost), &[], Some(10.0)));
    assert!(
        report
            .expected
            .unwrap()
            .steps
            .iter()
            .all(|s| matches!(s.suggestion.source, UpgradeSource::Buy { .. }))
    );
    assert!(report.notes.iter().any(|n| n.contains("No craft plans")));
}

#[test]
fn conservative_view_counts_crafts_at_p90() {
    let profile = profile();
    let cost = cost();
    // A cheap craft on average with a long tail.
    let plans = [boots_plan(60.0, 400.0)];
    let report = report(&inputs(&profile, Some(&cost), &plans, Some(2.0)));
    let expected = report.expected.clone().unwrap();
    let conservative = report.conservative.clone().unwrap();
    assert_eq!(expected.view, RiskView::Expected);
    let crafted = |plan: &domain::InvestmentPlan| {
        plan.steps
            .iter()
            .find(|s| matches!(s.suggestion.source, UpgradeSource::Craft { .. }))
            .and_then(|s| s.suggestion.cost)
    };
    assert_eq!(crafted(&expected), Some(60.0));
    guides_render(&expected);
    guides_render(&conservative);
    // The agent gets the English only.
    let mut english = report.clone();
    english.english_only();
    let plans = [&english.expected, &english.conservative];
    for step in plans.into_iter().flatten().flat_map(|p| &p.steps) {
        assert!(step.guide_texts.is_empty() && !step.guide.is_empty());
        if let UpgradeSource::Craft { plan } = &step.suggestion.source {
            assert!(plan.method_text.is_none() && plan.step_texts.is_empty());
        }
    }
    // At p90 the craft (400) does not fit 2 divines: the conservative plan buys instead.
    assert_eq!(crafted(&conservative), None);
    let chance = expected.fit_chance.unwrap();
    assert!(chance > 0.0 && chance < 1.0, "{chance}");
    assert_eq!(conservative.fit_chance, Some(1.0));
}

#[test]
fn report_is_deterministic() {
    let profile = profile();
    let cost = cost();
    let plans = [boots_plan(80.0, 200.0)];
    let a = report(&inputs(&profile, Some(&cost), &plans, Some(4.0)));
    let b = report(&inputs(&profile, Some(&cost), &plans, Some(4.0)));
    assert_eq!(a, b);
    // Same JSON the agent's tool sends.
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
}

#[test]
fn slot_filter_keeps_the_build_wide_plan() {
    let profile = profile();
    let cost = cost();
    let mut input = inputs(&profile, Some(&cost), &[], Some(10.0));
    input.slot = Some("Boots");
    let report = report(&input);
    assert!(
        report
            .suggestions
            .iter()
            .all(|s| s.comparison.slot == "Boots")
    );
    assert!(
        report
            .expected
            .unwrap()
            .steps
            .iter()
            .any(|s| s.suggestion.comparison.slot != "Boots")
    );
}
