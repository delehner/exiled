//! `domain::CraftPlanner` over the engine (`src/domain.rs`), on the SYNTHETIC fixture
//! (made-up numbers) and, ignored by default, on the real league data in `data/`.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crafting::{Engine, EnginePlanner};
use domain::{
    CraftError, CraftIssue, CraftPlanner, CraftRequest, CraftTarget, Figures, IssueSide, Rates,
    SlotTarget, StatKind, StatTarget, WeightsOrigin,
};

const SYNTHETIC: &str = include_str!("fixtures/synthetic.json");

struct TestRates(BTreeMap<&'static str, f64>);

impl Rates for TestRates {
    fn league(&self) -> &str {
        "synthetic"
    }
    fn base_unit(&self) -> &str {
        "Exalted Orb"
    }
    fn divine_price(&self) -> Option<f64> {
        Some(100.0)
    }
    fn value_of(&self, currency: &str) -> Option<f64> {
        self.0.get(currency).copied()
    }
}

fn rates() -> TestRates {
    TestRates(BTreeMap::from([
        ("Orb of Transmutation", 0.1),
        ("Orb of Augmentation", 0.2),
        ("Regal Orb", 0.5),
        ("Greater Exalted Orb", 3.0),
        ("Orb of Alchemy", 0.3),
        ("Chaos Orb", 0.5),
        ("Orb of Annulment", 2.0),
        ("Essence of the Body", 1.0),
        ("Perfect Essence of the Body", 8.0),
        ("Divine Orb", 100.0),
        ("Omen of Sinistral Exaltation", 4.0),
    ]))
}

fn planner() -> EnginePlanner {
    EnginePlanner::new(Engine::from_json(SYNTHETIC).unwrap(), "synthetic test data")
}

fn stat(template: &str, kind: StatKind, min: Option<f64>, max_tier: Option<u32>) -> StatTarget {
    StatTarget {
        template: template.into(),
        min,
        values: min.into_iter().collect(),
        max_tier,
        kind,
        origin: Default::default(),
        weight: 1.0,
        hybrid: None,
    }
}

fn ring(stats: Vec<StatTarget>) -> CraftTarget {
    CraftTarget {
        slot: Some("Ring 1".into()),
        item_class: Some("Rings".into()),
        base_type: Some("Iron Ring".into()),
        min_item_level: None,
        stats,
        groups: Vec::new(),
        notes: Vec::new(),
        effects: Vec::new(),
    }
}

fn quick() -> CraftRequest {
    CraftRequest {
        time_budget_ms: Some(20_000),
        ..CraftRequest::default()
    }
}

#[test]
fn maps_templates_tiers_and_minimums() {
    let p = planner();
    let mapped = p
        .map_target(
            &ring(vec![
                stat("+# to maximum Life", StatKind::Prefix, Some(85.0), Some(1)),
                stat(
                    "+#% to Fire Resistance",
                    StatKind::Explicit,
                    Some(12.0),
                    None,
                ),
                stat("+# to Strength", StatKind::Suffix, Some(10.0), None),
            ]),
            0,
        )
        .unwrap();
    assert_eq!(mapped.target.base, "iron_ring");
    assert_eq!(mapped.base_name, "Iron Ring");
    let life = &mapped.target.requirements[0];
    assert_eq!(life.group, "Life");
    assert_eq!(life.max_tier, Some(1));
    // The tier is the requirement: the exact PoB roll is not asked for.
    assert_eq!(life.min_value, None);
    let fire = &mapped.target.requirements[1];
    assert_eq!(fire.group, "FireRes");
    // A rolled value without a tier is mapped to the tier it falls in, never asked exactly.
    assert_eq!(fire.min_value, None);
    assert!(fire.max_tier.is_some());
    assert_eq!(mapped.stats[1].max_tier, fire.max_tier);
    assert_eq!(mapped.stats[1].min, None);
    // A plain mod is preferred over the hybrid that shares its group.
    assert_eq!(mapped.unmatched, vec!["+# to Strength".to_string()]);
    // Life tier 1 needs item level 40: the lowest level that rolls every wanted tier.
    assert_eq!(mapped.item_level, 40);
}

#[test]
fn plans_are_ranked_in_the_base_unit_with_steps_and_origin() {
    let p = planner();
    let target = ring(vec![
        stat("+# to maximum Life", StatKind::Prefix, None, None),
        stat("+#% to Fire Resistance", StatKind::Suffix, None, None),
    ]);
    let plans = p.plans(&target, &rates(), Some(1.0), &quick()).unwrap();
    assert!(!plans.options.is_empty(), "skipped: {:?}", plans.skipped);
    assert_eq!(plans.base_unit, "Exalted Orb");
    assert_eq!(plans.data_version, "synthetic test data");
    assert_eq!(plans.weights, WeightsOrigin::Data);
    let costs: Vec<f64> = plans
        .options
        .iter()
        .map(|o| o.plan.expected_cost.unwrap_or(f64::INFINITY))
        .collect();
    assert!(costs.windows(2).all(|w| w[0] <= w[1]), "{costs:?}");
    let best = &plans.options[0].plan;
    assert!(best.expected_cost.unwrap() > 0.0);
    assert!(!best.steps.is_empty());
    assert!(best.unpriced.is_empty());
    assert_eq!(best.target.min_item_level, Some(1));
    if let Some(p) = best.success_chance {
        assert!(p > 0.0 && p <= 1.0);
        assert!((best.expected_attempts.unwrap() - 1.0 / p).abs() < 1e-9);
    }
    // The single plan is the best of the ranking (same numbers for the agent and the view).
    let single = p.plan(&target, &rates(), Some(1.0)).unwrap();
    assert_eq!(single.method, plans.options[0].plan.method);
}

#[test]
fn same_input_same_numbers() {
    let p = planner();
    let target = ring(vec![stat(
        "+# to maximum Life",
        StatKind::Prefix,
        None,
        None,
    )]);
    let a = p.plans(&target, &rates(), Some(1.0), &quick()).unwrap();
    let b = p.plans(&target, &rates(), Some(1.0), &quick()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn base_without_price_is_unpriced_and_free() {
    let p = planner();
    let target = ring(vec![stat(
        "+# to maximum Life",
        StatKind::Prefix,
        None,
        None,
    )]);
    let plans = p.plans(&target, &rates(), None, &quick()).unwrap();
    let best = plans.best().unwrap();
    assert_eq!(best.unpriced, vec!["Iron Ring".to_string()]);
}

#[test]
fn currencies_without_price_are_never_used() {
    let p = planner();
    let target = ring(vec![stat(
        "+# to maximum Life",
        StatKind::Prefix,
        None,
        None,
    )]);
    let mut r = rates();
    r.0.remove("Chaos Orb");
    let plans = p.plans(&target, &r, Some(1.0), &quick()).unwrap();
    for o in &plans.options {
        assert!(
            !o.plan.steps.iter().any(|s| s.contains("Chaos Orb")),
            "{} uses an unpriced currency",
            o.id
        );
    }
}

#[test]
fn owned_currencies_limit_the_plans() {
    let p = planner();
    let target = ring(vec![stat(
        "+# to maximum Life",
        StatKind::Prefix,
        None,
        None,
    )]);
    let request = CraftRequest {
        currencies: vec!["Orb of Alchemy".into(), "Chaos Orb".into()],
        ..quick()
    };
    let plans = p.plans(&target, &rates(), Some(1.0), &request).unwrap();
    assert!(!plans.options.is_empty(), "skipped: {:?}", plans.skipped);
    for o in &plans.options {
        assert!(
            !o.plan
                .steps
                .iter()
                .any(|s| s.contains("Regal") || s.contains("Transmutation")),
            "{} uses a currency the player did not pick",
            o.id
        );
    }
}

#[test]
fn budget_gives_a_chance_within_it() {
    let p = planner();
    let target = ring(vec![stat(
        "+# to maximum Life",
        StatKind::Prefix,
        None,
        None,
    )]);
    let request = CraftRequest {
        budget: Some(1_000.0),
        ..quick()
    };
    let plans = p.plans(&target, &rates(), Some(1.0), &request).unwrap();
    let chance = plans.options[0].chance_within_budget.unwrap();
    assert!((0.0..=1.0).contains(&chance));
}

#[test]
fn mod_the_base_cannot_roll_is_unreachable() {
    let p = planner();
    // Physical damage only rolls on weapons.
    let target = ring(vec![stat(
        "#% increased Physical Damage",
        StatKind::Prefix,
        None,
        None,
    )]);
    let Err(CraftError::Infeasible(issues)) = p.plans(&target, &rates(), Some(1.0), &quick())
    else {
        panic!("expected the reason");
    };
    assert_eq!(
        issues,
        vec![CraftIssue::NotInPool {
            template: "#% increased Physical Damage".into(),
            base: "Iron Ring".into(),
            stats: vec![0],
            drop: vec![0],
        }]
    );
}

/// A roll above every tier of the base (sanctified, legacy) maps to the best tier, never
/// to an exact minimum nor to "unreachable".
#[test]
fn a_roll_above_every_tier_maps_to_the_best_tier() {
    let p = planner();
    let target = ring(vec![stat(
        "+#% to Fire Resistance",
        StatKind::Suffix,
        Some(45.0),
        None,
    )]);
    let mapped = p.map_target(&target, 0).unwrap();
    let fire = &mapped.target.requirements[0];
    assert_eq!(fire.max_tier, Some(1));
    assert_eq!(fire.min_value, None);
    assert!(p.plan(&target, &rates(), Some(1.0)).is_ok());
}

#[test]
fn unknown_base_and_empty_targets_are_errors() {
    let p = planner();
    let mut target = ring(vec![stat(
        "+# to maximum Life",
        StatKind::Prefix,
        None,
        None,
    )]);
    target.base_type = Some("Not A Base".into());
    assert_eq!(
        p.plan(&target, &rates(), None),
        Err(CraftError::UnknownBase)
    );
    target.base_type = None;
    assert_eq!(
        p.plan(&target, &rates(), None),
        Err(CraftError::UnknownBase)
    );
    let empty = ring(Vec::new());
    assert!(matches!(
        p.plan(&empty, &rates(), None),
        Err(CraftError::Unsupported(_))
    ));
    let unknown = ring(vec![stat("+# to Strength", StatKind::Suffix, None, None)]);
    assert!(matches!(
        p.plan(&unknown, &rates(), None),
        Err(CraftError::Unsupported(_))
    ));
}

#[test]
fn cancel_returns_early_and_says_so() {
    let p = planner();
    let target = ring(vec![
        stat("+# to maximum Life", StatKind::Prefix, None, None),
        stat("+#% to Fire Resistance", StatKind::Suffix, None, None),
    ]);
    let request = CraftRequest {
        cancel: Some(Arc::new(AtomicBool::new(true))),
        ..quick()
    };
    let plans = p.plans(&target, &rates(), Some(1.0), &request).unwrap();
    assert!(plans.timed_out);
}

/// What the upgrades optimizer (#65, `upgrades::PlannerOptions<P: CraftPlanner>`) does with a
/// shared planner: every non-unique slot planned, uniques never.
fn plan_slots<P: CraftPlanner>(
    planner: P,
    slots: &[SlotTarget],
    rates: &dyn domain::Rates,
) -> Vec<String> {
    slots
        .iter()
        .filter_map(CraftTarget::from_slot)
        .filter_map(|t| planner.plan(&t, rates, None).ok())
        .filter_map(|p| p.target.slot)
        .collect()
}

#[test]
fn a_shared_planner_plans_build_slots_except_uniques() {
    let p = Arc::new(planner());
    let rare = SlotTarget {
        slots: vec!["Ring 1".into()],
        name: "Grim Loop".into(),
        item_class: Some("Rings".into()),
        base_type: Some("Iron Ring".into()),
        rarity: Some("rare".into()),
        unique_name: None,
        stats: vec![stat(
            "+# to maximum Life",
            StatKind::Prefix,
            Some(15.0),
            None,
        )],
        item_level: None,
        corrupted: false,
        effects: Vec::new(),
    };
    let unique = SlotTarget {
        slots: vec!["Ring 2".into()],
        unique_name: Some("Some Unique".into()),
        rarity: Some("unique".into()),
        ..rare.clone()
    };
    assert_eq!(
        plan_slots(p.clone(), &[rare, unique], &rates()),
        vec!["Ring 1".to_string()]
    );
    let _figures: Figures = p
        .plan(
            &ring(vec![stat(
                "+# to maximum Life",
                StatKind::Prefix,
                None,
                None,
            )]),
            &rates(),
            Some(1.0),
        )
        .unwrap()
        .figures;
}

#[test]
fn agent_tool_answers_from_the_planner() {
    use domain::{BuildProfile, ToolError, ToolOutput};
    let p = planner();
    let r = rates();
    let slot = SlotTarget {
        slots: vec!["Ring 1".into()],
        name: "Grim Loop".into(),
        item_class: Some("Rings".into()),
        base_type: Some("Iron Ring".into()),
        rarity: Some("rare".into()),
        unique_name: None,
        stats: vec![stat("+# to maximum Life", StatKind::Prefix, None, None)],
        item_level: None,
        corrupted: false,
        effects: Vec::new(),
    };
    let profile = BuildProfile {
        slots: vec![slot.clone()],
        ..BuildProfile::default()
    };
    assert_eq!(
        crafting::craft_plan_tool(&p, None, "Ring 1", &r, &quick()),
        Err(ToolError::NoBuild)
    );
    assert!(matches!(
        crafting::craft_plan_tool(&p, Some(&profile), "Helmet", &r, &quick()),
        Err(ToolError::UnknownSlot { .. })
    ));
    let Ok(ToolOutput::CraftPlan { plan, timed_out }) =
        crafting::craft_plan_tool(&p, Some(&profile), "Ring 1", &r, &quick())
    else {
        panic!("expected a plan");
    };
    let mut direct = p
        .plan(&CraftTarget::from_slot(&slot).unwrap(), &r, None)
        .unwrap();
    // The overlay's codes are left out of what the model reads.
    assert!(direct.method_text.is_some() && !direct.step_texts.is_empty());
    direct.method_text = None;
    direct.step_texts.clear();
    assert_eq!(*plan, direct);
    assert!(!timed_out);
    // Out of time: the best plan so far, flagged.
    let rushed = CraftRequest {
        time_budget_ms: Some(0),
        ..quick()
    };
    if let Ok(ToolOutput::CraftPlan { timed_out, .. }) =
        crafting::craft_plan_tool(&p, Some(&profile), "Ring 1", &r, &rushed)
    {
        assert!(timed_out);
    }
}

/// The real league data: a plan for a common ring target comes back within the time budget.
/// `cargo test -p crafting --release --test domain_adapter -- --ignored --nocapture`
#[test]
#[ignore]
fn real_data_ring_plan() {
    // A generated league (`cargo xtask crafting-data`, gitignored) or `EXILED_LEAGUE_DIR`.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let folder = match std::env::var_os("EXILED_LEAGUE_DIR") {
        Some(dir) => dir.into(),
        None => match crafting::League::folders(&root)
            .unwrap_or_default()
            .into_iter()
            .rfind(|f| !f.ends_with("synthetic"))
        {
            Some(f) => f,
            None => {
                println!("skipped: no generated league in data/ (cargo xtask crafting-data)");
                return;
            }
        },
    };
    let league = crafting::League::load(&folder).unwrap();
    let p = EnginePlanner::from_league(&league).unwrap();
    let base = league
        .dataset
        .bases
        .iter()
        .find(|b| b.class == "Ring")
        .map(|b| b.name.clone())
        .unwrap();
    let mut r = rates();
    r.0.insert("Exalted Orb", 1.0);
    let target = CraftTarget {
        slot: None,
        item_class: Some("Rings".into()),
        base_type: Some(base),
        min_item_level: Some(82),
        stats: vec![
            stat("+# to maximum Life", StatKind::Prefix, None, None),
            stat("+#% to Fire Resistance", StatKind::Suffix, None, None),
        ],
        groups: Vec::new(),
        notes: Vec::new(),
        effects: Vec::new(),
    };
    let started = std::time::Instant::now();
    let plans = p.plans(&target, &r, Some(1.0), &CraftRequest::default());
    println!(
        "{:?} in {:?}",
        plans.as_ref().map(|p| p.options.len()),
        started.elapsed()
    );
    let plans = plans.unwrap();
    for o in &plans.options {
        println!(
            "{} {:?} p50 {:?} p90 {:?}",
            o.plan.method, o.plan.expected_cost, o.plan.p50, o.plan.p90
        );
    }
    for s in &plans.skipped {
        println!("skipped {}: {}", s.id, s.reason);
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}

/// An item level below every tier of the group: the roll still maps to a tier of the base
/// (never to an exact value).
#[test]
fn an_item_level_below_every_tier_still_maps_to_a_tier() {
    let mut data: serde_json::Value = serde_json::from_str(SYNTHETIC).unwrap();
    for m in data["mods"].as_array_mut().unwrap() {
        if m["id"] == "life_t2" {
            m["level"] = 20.into();
        }
    }
    let p = EnginePlanner::new(
        Engine::from_json(&data.to_string()).unwrap(),
        "synthetic test data",
    );
    let target = CraftTarget {
        min_item_level: Some(5),
        ..ring(vec![stat(
            "+# to maximum Life",
            StatKind::Prefix,
            Some(25.0),
            None,
        )])
    };
    let mapped = p.map_target(&target, 0).unwrap();
    let life = &mapped.target.requirements[0];
    assert_eq!(life.max_tier, Some(1), "25 life is a tier 1 roll");
    assert_eq!(life.min_value, None);
    // Planning says why it can't be done: the item level is below the mod's level.
    let Err(CraftError::Infeasible(issues)) = p.plans(&target, &rates(), Some(1.0), &quick())
    else {
        panic!("expected the reason");
    };
    assert!(matches!(
        issues[..],
        [CraftIssue::LevelTooLow {
            level: 5,
            needs: 40,
            ..
        }]
    ));
}

/// The synthetic league with a hybrid mod (Life and Mana, a group of its own) and the rare
/// caps changed by `caps`.
fn with_hybrid(caps: Option<(u32, u32)>) -> EnginePlanner {
    let mut data: serde_json::Value = serde_json::from_str(SYNTHETIC).unwrap();
    data["mods"].as_array_mut().unwrap().push(serde_json::json!({
        "id": "life_mana_t1", "name": "Hale", "affix": "prefix", "groups": ["LifeMana"],
        "text": "+# to maximum Life\n+# to maximum Mana", "tier": 1, "level": 1,
        "stats": [{"id": "maximum_life", "min": 30, "max": 39}, {"id": "maximum_mana", "min": 40, "max": 49}],
        "weights": [{"tag": "ring", "weight": 100}, {"tag": "default", "weight": 0}]
    }));
    if let Some((prefixes, suffixes)) = caps {
        data["rarities"]["rare"] = serde_json::json!({"prefixes": prefixes, "suffixes": suffixes});
    }
    EnginePlanner::new(
        Engine::from_json(&data.to_string()).unwrap(),
        "synthetic test data",
    )
}

fn line(template: &str, value: f64, hybrid: Option<u32>) -> StatTarget {
    StatTarget {
        values: vec![value],
        hybrid,
        ..stat(template, StatKind::Prefix, Some(value), None)
    }
}

#[test]
fn the_lines_of_one_hybrid_mod_are_one_requirement() {
    let p = with_hybrid(None);
    // The item text said both lines are one modifier (advanced text).
    let target = ring(vec![
        line("+# to maximum Life", 35.0, Some(0)),
        line("+# to maximum Mana", 45.0, Some(0)),
    ]);
    let mapped = p.map_target(&target, 0).unwrap();
    assert_eq!(mapped.target.requirements.len(), 1);
    assert_eq!(mapped.target.requirements[0].group, "LifeMana");
    // Both lines stay, with the tier the roll maps to.
    assert_eq!(mapped.stats.len(), 2);
    assert!(mapped.stats.iter().all(|s| s.max_tier == Some(1)));
}

#[test]
fn simple_text_lines_only_a_hybrid_explains_are_grouped() {
    let p = with_hybrid(None);
    // No headers: 35 life and 45 mana are both tier 1 of the hybrid, so one mod.
    let hybrid = ring(vec![
        line("+# to maximum Life", 35.0, None),
        line("+# to maximum Mana", 45.0, None),
    ]);
    let mapped = p.map_target(&hybrid, 0).unwrap();
    assert_eq!(mapped.target.requirements.len(), 1);
    assert_eq!(mapped.target.requirements[0].group, "LifeMana");
    // Values no tier of the hybrid has: two mods of their own.
    let plain = ring(vec![
        line("+# to maximum Life", 15.0, None),
        line("+# to maximum Mana", 5.0, None),
    ]);
    let mapped = p.map_target(&plain, 0).unwrap();
    let groups: Vec<_> = mapped
        .target
        .requirements
        .iter()
        .map(|r| r.group.as_str())
        .collect();
    assert_eq!(groups, ["Life", "Mana"]);
}

#[test]
fn a_hybrid_counts_once_against_the_affix_cap() {
    // One prefix allowed: the hybrid fits, the hybrid plus a plain prefix does not.
    let p = with_hybrid(Some((1, 3)));
    let hybrid = vec![
        line("+# to maximum Life", 35.0, Some(0)),
        line("+# to maximum Mana", 45.0, Some(0)),
    ];
    assert!(p.map_target(&ring(hybrid.clone()), 0).is_ok());
    let mut more = hybrid;
    more.push(line("+# to maximum Life", 15.0, Some(1)));
    let Err(CraftError::Infeasible(issues)) = p.map_target(&ring(more), 0) else {
        panic!("expected the reason");
    };
    assert_eq!(
        issues,
        vec![CraftIssue::TooManyAffixes {
            side: IssueSide::Prefix,
            have: 2,
            max: 1,
            stats: vec![0, 1, 2],
            drop: vec![2],
            groups: vec![],
            drop_groups: vec![],
        }]
    );
    assert_eq!(issues[0].english(), "2 prefixes but a rare holds 1");
}

#[test]
fn the_same_group_twice_and_a_desecration_nobody_does_are_named() {
    let p = planner();
    let mut again = line("+# to maximum Life", 15.0, Some(1));
    again.origin = domain::StatOrigin::Desecrated;
    let target = ring(vec![line("+# to maximum Life", 15.0, Some(0)), again]);
    let Err(CraftError::Infeasible(issues)) = p.map_target(&target, 0) else {
        panic!("expected the reason");
    };
    assert!(
        issues.iter().any(|i| matches!(
            i,
            CraftIssue::SameGroup { stats, drop, .. } if stats == &[0, 1] && drop == &[1]
        )),
        "{issues:?}"
    );
    // The synthetic data has no desecration method.
    assert!(
        issues
            .iter()
            .any(|i| matches!(i, CraftIssue::NoDesecration { stats, .. } if stats == &[1])),
        "{issues:?}"
    );
}

/// The synthetic league plus a family a rune lets roll: `Foo` mods, weighted on the tag `foo`
/// that no base has (as the real `MarksmanInfluence…` mods are on `marksman`).
fn with_influence() -> EnginePlanner {
    let mut data: serde_json::Value = serde_json::from_str(SYNTHETIC).unwrap();
    data["mods"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "FooInfluenceEnergy1", "name": "Fooish", "affix": "suffix", "groups": ["Energy"],
            "text": "+# to maximum Energy", "tier": 1, "level": 1,
            "stats": [{"id": "maximum_energy", "min": 5, "max": 9}],
            "weights": [{"tag": "foo", "weight": 1}, {"tag": "default", "weight": 0}]
        }));
    data["rarities"]["rare"] = serde_json::json!({"prefixes": 1, "suffixes": 3});
    EnginePlanner::new(
        Engine::from_json(&data.to_string()).unwrap(),
        "synthetic test data",
    )
}

fn energy() -> StatTarget {
    stat("+# to maximum Energy", StatKind::Suffix, None, None)
}

#[test]
fn a_rune_family_adds_its_mods_to_the_base_pool() {
    use domain::ItemEffect;
    let p = with_influence();
    assert_eq!(p.engine().influence_families(), ["Foo"]);
    // Without the rune the base can't roll it (and an old target without effects reads as such).
    let bare = ring(vec![energy()]);
    assert!(matches!(
        p.map_target(&bare, 0),
        Err(CraftError::Infeasible(ref i)) if matches!(i[..], [CraftIssue::NotInPool { .. }])
    ));
    let old: CraftTarget = serde_json::from_value({
        let mut v = serde_json::to_value(&bare).unwrap();
        v.as_object_mut().unwrap().remove("effects");
        v
    })
    .unwrap();
    assert!(old.effects.is_empty());
    // With it (the family by name, any case) the mod is a requirement.
    let mut runed = ring(vec![energy()]);
    runed.effects = vec![ItemEffect::CanRoll {
        family: "foo".into(),
    }];
    let mapped = p.map_target(&runed, 0).unwrap();
    assert_eq!(mapped.target.requirements[0].group, "Energy");
    assert!(mapped.notes.is_empty());
    // A family the data doesn't have: said, and the row is as impossible as before.
    let mut unknown = ring(vec![energy()]);
    unknown.effects = vec![ItemEffect::CanRoll {
        family: "Nonesuch".into(),
    }];
    assert!(p.map_target(&unknown, 0).is_err());
    let (none, notes) = p.with_effects(&unknown).unwrap();
    assert!(none.is_none());
    assert!(notes[0].contains("Nonesuch"), "{notes:?}");
}

#[test]
fn rune_effects_move_the_affix_caps() {
    use domain::{AffixSide, ItemEffect};
    let p = with_influence();
    let two = vec![
        line("+# to maximum Life", 15.0, Some(0)),
        line("+# to maximum Mana", 5.0, Some(1)),
    ];
    // One prefix allowed: two don't fit...
    assert!(matches!(
        p.map_target(&ring(two.clone()), 0),
        Err(CraftError::Infeasible(ref i)) if matches!(i[..], [CraftIssue::TooManyAffixes { max: 1, .. }])
    ));
    // ...with "+1 Prefix Modifier allowed" they do, and "-1" takes it back.
    let mut runed = ring(two);
    runed.effects = vec![ItemEffect::AffixAllowed {
        side: AffixSide::Prefix,
        delta: 1,
    }];
    assert_eq!(
        p.map_target(&runed, 0).unwrap().target.requirements.len(),
        2
    );
    runed.effects.push(ItemEffect::AffixAllowed {
        side: AffixSide::Prefix,
        delta: -1,
    });
    assert!(p.map_target(&runed, 0).is_err());
}

#[test]
fn rune_effects_are_kept_by_the_plan() {
    use domain::ItemEffect;
    let p = with_influence();
    let mut target = ring(vec![line("+# to maximum Life", 15.0, Some(0)), energy()]);
    target.effects = vec![
        ItemEffect::CanRoll {
            family: "Foo".into(),
        },
        ItemEffect::AffixAllowed {
            side: domain::AffixSide::Prefix,
            delta: 0,
        },
    ];
    let plans = p.plans(&target, &rates(), Some(1.0), &quick()).unwrap();
    // The planned target still carries the effects (they are fixed on the item).
    assert_eq!(plans.target.effects, target.effects);
    assert!(!plans.options.is_empty());
}
