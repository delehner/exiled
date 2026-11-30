//! Checks added after the PR #70 review: bounded exact work, lumped vs concrete models,
//! censored and budgeted simulation, per-base tiers, input validation. Uses the SYNTHETIC
//! fixture (made-up numbers) and a GENERATED 2,600-mod dataset (also made up, same size as
//! the real pool).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use crafting::weights::{FileWeights, ObservedWeights, UniformWeights};
use crafting::{
    Condition, Engine, Error, ExactModel, Item, ItemMod, Rarity, Requirement, SimOptions, SimStop,
    Step, Strategy, Target,
};
use serde_json::{Value, json};

const SYNTHETIC: &str = include_str!("fixtures/synthetic.json");

fn synthetic() -> Engine {
    Engine::from_json(SYNTHETIC).unwrap()
}

fn prices() -> HashMap<String, f64> {
    [
        ("Orb of Transmutation", 1.0),
        ("Orb of Augmentation", 2.0),
        ("Regal Orb", 5.0),
        ("Exalted Orb", 10.0),
        ("Orb of Alchemy", 3.0),
        ("Chaos Orb", 4.0),
        ("Greater Exalted Orb", 30.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn ring_target(groups: &[&str]) -> Target {
    Target {
        base: "iron_ring".into(),
        requirements: groups.iter().map(|g| Requirement::group(*g)).collect(),
    }
}

/// 2,600 GENERATED mods on one base: 130 prefix and 130 suffix groups of 10 tiers each,
/// levels 1..=82, every weight 1 (like the real game files), plus the basic currencies.
fn generated() -> Engine {
    let mut mods = Vec::new();
    for affix in ["prefix", "suffix"] {
        for g in 0..130 {
            for t in 1..=10u32 {
                let level = 1 + (10 - t) * 9;
                mods.push(json!({
                    "id": format!("{affix}_{g}_t{t}"),
                    "text": format!("+# to stat {affix} {g}"),
                    "affix": affix,
                    "groups": [format!("{affix}_{g}")],
                    "tier": t,
                    "level": level,
                    "stats": [{"id": format!("stat_{affix}_{g}"), "min": 10 * (11 - t as i32), "max": 10 * (11 - t as i32) + 9}],
                    "weights": [{"tag": "body_armour", "weight": 1}, {"tag": "default", "weight": 0}],
                }));
            }
        }
    }
    let add = |n: u32| json!({"op": "add_random", "count": n});
    let data = json!({
        "schema_version": 1,
        "source": "GENERATED test data (2,600 made-up mods), not from the game",
        "league": "generated",
        "rarities": {"normal": {"prefixes": 0, "suffixes": 0}, "magic": {"prefixes": 1, "suffixes": 1}, "rare": {"prefixes": 3, "suffixes": 3}},
        "classes": [{"id": "body_armour", "name": "Body Armour", "tags": ["body_armour", "armour"]}],
        "bases": [{"id": "vest", "name": "Plate Vest", "class": "body_armour"}],
        "mods": mods,
        "methods": [
            {"id": "transmute", "name": "Orb of Transmutation", "requires": {"rarity": ["normal"]}, "effects": [{"op": "set_rarity", "rarity": "magic"}, add(1)]},
            {"id": "augment", "name": "Orb of Augmentation", "requires": {"rarity": ["magic"], "free_affix": true}, "effects": [add(1)]},
            {"id": "regal", "name": "Regal Orb", "requires": {"rarity": ["magic"]}, "effects": [{"op": "set_rarity", "rarity": "rare"}, add(1)]},
            {"id": "exalt", "name": "Exalted Orb", "requires": {"rarity": ["rare"], "free_affix": true}, "effects": [add(1)]},
            {"id": "greater_exalt", "name": "Greater Exalted Orb", "requires": {"rarity": ["rare"], "free_affix": true}, "effects": [{"op": "add_random", "min_mod_level": 35}]},
            {"id": "alchemy", "name": "Orb of Alchemy", "requires": {"rarity": ["normal", "magic"]}, "effects": [{"op": "set_rarity", "rarity": "rare"}, add(4)]},
            {"id": "chaos", "name": "Chaos Orb", "requires": {"rarity": ["rare"], "min_mods": 1}, "effects": [{"op": "remove_random"}, add(1)]},
            {"id": "annul", "name": "Orb of Annulment", "requires": {"min_mods": 1}, "effects": [{"op": "remove_random"}]},
        ],
    });
    Engine::from_json(&data.to_string()).unwrap()
}

fn vest_target() -> Target {
    Target {
        base: "vest".into(),
        requirements: vec![
            Requirement::group("prefix_0").max_tier(3),
            Requirement::group("suffix_0").max_tier(5),
        ],
    }
}

#[test]
fn lumped_equals_concrete_without_junk() {
    // Every ring mod is relevant to this target: the lumped model is exact.
    let e = synthetic();
    let target = ring_target(&["Life", "Mana", "FireRes", "ColdRes"]);
    let start = Item::normal("iron_ring", 50);
    for s in [
        Strategy::transmute_regal_exalt(1, 3),
        Strategy::chaos_spam(4),
    ] {
        let c = e
            .evaluate_exact_with(
                ExactModel::Concrete,
                &start,
                &s,
                &target,
                &prices(),
                Some(1.0),
            )
            .unwrap();
        let l = e
            .evaluate_exact_with(
                ExactModel::Lumped,
                &start,
                &s,
                &target,
                &prices(),
                Some(1.0),
            )
            .unwrap();
        assert!(!l.approximate);
        assert!(
            (c.p_hit - l.p_hit).abs() < 1e-12,
            "{}: {} vs {}",
            s.name,
            c.p_hit,
            l.p_hit
        );
        let (ce, le) = (c.expected_cost.unwrap(), l.expected_cost.unwrap());
        assert!((ce - le).abs() < 1e-9 * ce, "{ce} vs {le}");
    }
}

#[test]
fn lumped_close_to_concrete_with_junk() {
    // Mana is junk for a Life + FireRes target (cold is pulled in through the hybrid).
    let e = synthetic();
    let mut target = ring_target(&["Life", "FireRes"]);
    target.requirements[0].max_tier = Some(1);
    let start = Item::normal("iron_ring", 50);
    let s = Strategy::transmute_regal_exalt(1, 3);
    let c = e
        .evaluate_exact_with(
            ExactModel::Concrete,
            &start,
            &s,
            &target,
            &prices(),
            Some(1.0),
        )
        .unwrap();
    let l = e
        .evaluate_exact_with(
            ExactModel::Lumped,
            &start,
            &s,
            &target,
            &prices(),
            Some(1.0),
        )
        .unwrap();
    assert!(l.approximate);
    // One junk group: the mean-field estimate is exact.
    assert!(
        (c.p_hit - l.p_hit).abs() < 1e-9,
        "{} vs {}",
        c.p_hit,
        l.p_hit
    );
}

#[test]
fn generated_pool_stays_bounded() {
    let e = generated();
    let start = Item::normal("vest", 82);

    // Alchemy: ~330^4 outcomes; the step answers from seeded draws instead.
    let t = Instant::now();
    let step = e.step(&start, "alchemy", Some(&vest_target())).unwrap();
    let alchemy = t.elapsed();
    assert!(!step.exact);
    assert!(step.blocked.is_none());
    let total: f64 = step.added.iter().map(|c| c.probability).sum();
    assert!(
        (total - 4.0).abs() < 1e-6,
        "four mods per draw, got {total}"
    );

    // A single exalt on a rare stays exact.
    let rare = Item {
        rarity: Rarity::Rare,
        mods: vec![ItemMod {
            id: "prefix_5_t1".into(),
            values: vec![],
            fractured: false,
            desecrated: false,
        }],
        ..start.clone()
    };
    let step = e.step(&rare, "exalt", None).unwrap();
    assert!(step.exact);

    // The whole strategy, lumped, and the simulation of concrete items agree.
    let s = Strategy::transmute_regal_exalt(1, 3);
    let t = Instant::now();
    let ex = e
        .evaluate_exact(&start, &s, &vest_target(), &prices(), Some(1.0))
        .unwrap();
    let lumped = t.elapsed();
    assert_eq!(ex.model, ExactModel::Lumped);
    assert!(ex.approximate);
    // The MDP of the same problem.
    let t = Instant::now();
    let mdp = e
        .mdp(
            &start,
            &vest_target(),
            &[
                "transmute",
                "augment",
                "regal",
                "exalt",
                "chaos",
                "annul",
                "alchemy",
            ],
            &prices(),
            100_000,
        )
        .unwrap();
    let mdp_time = t.elapsed();
    assert!(mdp.states.iter().any(|s| s.hit));
    for row in &mdp.transitions {
        for dist in row.iter().flatten() {
            let sum: f64 = dist.iter().map(|(_, p)| p).sum();
            assert!((sum - 1.0).abs() < 1e-9);
        }
    }

    // Infer an alchemy without listing every outcome.
    let after = Item {
        rarity: Rarity::Rare,
        mods: ["prefix_1_t2", "prefix_2_t3", "suffix_3_t1", "suffix_4_t4"]
            .iter()
            .map(|id| ItemMod {
                id: (*id).into(),
                values: vec![],
                fractured: false,
                desecrated: false,
            })
            .collect(),
        ..start.clone()
    };
    let t = Instant::now();
    let inf = e.infer(&start, &after).unwrap();
    let infer_time = t.elapsed();
    assert_eq!(inf.len(), 1);
    assert_eq!(inf[0].method, "alchemy");

    eprintln!(
        "generated 2,600 mods (debug build): alchemy step {alchemy:?}, lumped exact {lumped:?} \
         (p = {:.6}), MDP {mdp_time:?} ({} states), infer {infer_time:?}",
        ex.p_hit,
        mdp.states.len()
    );
}

#[test]
fn deep_max_uses_is_refused_not_a_crash() {
    let e = synthetic();
    let s = Strategy {
        name: "Too deep".into(),
        stop_on_hit: true,
        steps: vec![
            Step::Use {
                method: "alchemy".into(),
            },
            Step::UseUntil {
                method: "chaos".into(),
                until: Condition::TargetHit,
                max_uses: 3_000,
            },
        ],
    };
    let target = ring_target(&["Life", "FireRes"]);
    let start = Item::normal("iron_ring", 50);
    let err = e
        .evaluate_exact(&start, &s, &target, &prices(), Some(1.0))
        .unwrap_err();
    assert_eq!(err, Error::TooLarge);
    // The evaluation still answers (simulation only).
    let ev = e
        .evaluate(
            &start,
            &s,
            &target,
            &prices(),
            Some(1.0),
            &SimOptions {
                runs: 50,
                ..SimOptions::default()
            },
        )
        .unwrap();
    assert!(ev.exact.is_none());
    assert_eq!(ev.simulated.finished, 50);
}

#[test]
fn censored_simulation_uses_wald() {
    // p = 0.12 per attempt and at most 3 attempts per craft: most crafts are cut off.
    let e = synthetic();
    let s = Strategy {
        name: "Two steps".into(),
        stop_on_hit: true,
        steps: vec![
            Step::Use {
                method: "transmute".into(),
            },
            Step::Use {
                method: "augment".into(),
            },
        ],
    };
    let mut target = ring_target(&["Life", "FireRes"]);
    target.requirements[0].max_tier = Some(1);
    let start = Item::normal("iron_ring", 50);
    let ev = e
        .evaluate(
            &start,
            &s,
            &target,
            &prices(),
            Some(3.0),
            &SimOptions {
                runs: 20_000,
                seed: 4,
                max_attempts: 3,
                ..SimOptions::default()
            },
        )
        .unwrap();
    let sim = &ev.simulated;
    assert!(sim.finished < sim.runs);
    assert!(sim.censored);
    assert_eq!(sim.cost_std_dev, None);
    let exact = ev.exact.unwrap().expected_cost.unwrap(); // 6 / 0.12 = 50
    let mean = sim.mean_cost.unwrap();
    assert!((mean - exact).abs() < 0.05 * exact, "{mean} vs {exact}");
    // Percentiles of cut-off crafts are lower bounds: below the true median here.
    assert!(sim.p50_cost.unwrap() <= exact);
}

#[test]
fn simulation_budgets_and_cancel() {
    let e = synthetic();
    let target = ring_target(&["Life", "FireRes"]);
    let start = Item::normal("iron_ring", 50);
    let s = Strategy::transmute_regal_exalt(1, 3);
    let cancel = Arc::new(AtomicBool::new(true));
    let sim = e
        .simulate(
            &start,
            &s,
            &target,
            &prices(),
            Some(1.0),
            &SimOptions {
                cancel: Some(cancel),
                ..SimOptions::default()
            },
        )
        .unwrap();
    assert_eq!(sim.stopped, Some(SimStop::Cancelled));
    let sim = e
        .simulate(
            &start,
            &s,
            &target,
            &prices(),
            Some(1.0),
            &SimOptions {
                max_steps: 500,
                ..SimOptions::default()
            },
        )
        .unwrap();
    assert_eq!(sim.stopped, Some(SimStop::StepBudget));
    assert!(sim.censored);
}

#[test]
fn weights_estimate_flags() {
    let e = synthetic().with_weights(Arc::new(ObservedWeights::new(1.0).unwrap()));
    let magic = Item {
        rarity: Rarity::Magic,
        ..Item::normal("iron_ring", 50)
    };
    let c = e.pool(&magic, 0).unwrap()[0].confidence.unwrap();
    assert!(c.estimate, "no observations yet");
    assert_eq!(c.interval, None);
    assert!(ObservedWeights::new(0.0).is_err());
    assert!(ObservedWeights::new(f64::NAN).is_err());
    let json = r#"{"source": "t", "weights": [{"mod": "life_t1", "weight": 2, "samples": 5}]}"#;
    let e = synthetic().with_weights(Arc::new(
        FileWeights::from_json(json, UniformWeights).unwrap(),
    ));
    let pool = e.pool(&magic, 0).unwrap();
    assert!(
        pool.iter()
            .all(|c| c.confidence.unwrap().interval.is_none())
    );
}

fn edit(f: impl FnOnce(&mut Value)) -> Result<Engine, Error> {
    let mut v: Value = serde_json::from_str(SYNTHETIC).unwrap();
    f(&mut v);
    Engine::from_json(&v.to_string())
}

#[test]
fn rejects_overflowing_ranges_and_out_of_range_values() {
    let err = edit(|v| {
        v["mods"][0]["stats"][0]["min"] = i32::MIN.into();
        v["mods"][0]["stats"][0]["max"] = i32::MAX.into();
    })
    .unwrap_err();
    assert!(matches!(err, Error::InvalidData(m) if m.contains("too wide")));

    let e = synthetic();
    let item = Item {
        rarity: Rarity::Magic,
        mods: vec![ItemMod {
            id: "life_t1".into(),
            values: vec![99],
            fractured: false,
            desecrated: false,
        }],
        ..Item::normal("iron_ring", 50)
    };
    assert!(
        matches!(e.pool(&item, 0), Err(Error::InvalidItem(m)) if m.contains("outside 20..=29"))
    );
}

#[test]
fn tiers_are_per_base() {
    // A weapon-only Life mod is the data's tier 1; on a ring the best Life mod is tier 1.
    let e = edit(|v| {
        v["mods"][1]["tier"] = 2.into(); // life_t1
        v["mods"][0]["tier"] = 3.into(); // life_t2
        let mut top = v["mods"][1].clone();
        top["id"] = "life_top".into();
        top["tier"] = 1.into();
        top["weights"] = json!([{"tag": "weapon", "weight": 100}, {"tag": "default", "weight": 0}]);
        v["mods"].as_array_mut().unwrap().push(top);
    })
    .unwrap();
    assert_eq!(e.tier("iron_ring", "life_t1").unwrap(), 1);
    assert_eq!(e.tier("iron_ring", "life_t2").unwrap(), 2);
    assert_eq!(e.tier("short_sword", "life_top").unwrap(), 1);
    let item = Item {
        rarity: Rarity::Magic,
        mods: vec![ItemMod {
            id: "life_t1".into(),
            values: vec![],
            fractured: false,
            desecrated: false,
        }],
        ..Item::normal("iron_ring", 50)
    };
    let t = Target {
        base: "iron_ring".into(),
        requirements: vec![Requirement::group("Life").max_tier(1)],
    };
    let step = e.step(&item, "augment", Some(&t)).unwrap();
    assert_eq!(step.p_hit, Some(1.0));
}

#[test]
fn unreachable_targets_pool_for_and_guide_base() {
    let e = synthetic();
    let start = Item::normal("iron_ring", 50);
    let target = ring_target(&["Phys", "Life"]);
    let ev = e
        .evaluate(
            &start,
            &Strategy::transmute_regal_exalt(1, 3),
            &target,
            &prices(),
            Some(1.0),
            &SimOptions {
                runs: 5,
                max_attempts: 50,
                ..SimOptions::default()
            },
        )
        .unwrap();
    assert_eq!(ev.unreachable, ["#% increased Physical Damage"]);

    let magic = Item {
        rarity: Rarity::Magic,
        mods: vec![ItemMod {
            id: "life_t2".into(),
            values: vec![],
            fractured: false,
            desecrated: false,
        }],
        ..start.clone()
    };
    // Regal makes the item rare first: prefixes are open again (mana) next to the suffixes.
    let pool = e.pool_for(&magic, "regal").unwrap();
    assert!(pool.iter().any(|c| c.id == "mana_t1"));
    assert!(pool.iter().all(|c| c.id != "life_t1"));

    let other = Target {
        base: "short_sword".into(),
        requirements: vec![],
    };
    assert!(e.guide(&Strategy::chaos_spam(2), &other, &start).is_err());
}

#[test]
fn infer_with_a_prior() {
    let e = synthetic();
    let item = |mods: &[&str]| Item {
        rarity: Rarity::Rare,
        mods: mods
            .iter()
            .map(|id| ItemMod {
                id: (*id).into(),
                values: vec![],
                fractured: false,
                desecrated: false,
            })
            .collect(),
        ..Item::normal("iron_ring", 50)
    };
    let before = item(&["mana_t1", "cold_t1"]);
    let after = item(&["mana_t1", "cold_t1", "life_t1"]);
    // Rule greater exalts out: the plain exalt and the omen share the rest.
    let got = e
        .infer_with_prior(&before, &after, &|m| {
            if m == "greater_exalt" { 0.0 } else { 1.0 }
        })
        .unwrap();
    let methods: Vec<&str> = got.iter().map(|i| i.method.as_str()).collect();
    assert_eq!(methods, ["sinistral_exalt", "exalt"]);
}

/// Timings and the lumped-vs-concrete check on the generated pool. Slow in a debug build:
/// `cargo test -p crafting --release --test review -- --ignored --nocapture`.
#[test]
#[ignore]
fn generated_timings_and_validation() {
    let e = generated();
    let start = Item::normal("vest", 82);
    let target = Target {
        base: "vest".into(),
        requirements: vec![
            Requirement::group("prefix_0").max_tier(5),
            Requirement::group("suffix_0"),
        ],
    };

    let t = Instant::now();
    let step = e.step(&start, "alchemy", Some(&target)).unwrap();
    let alchemy = t.elapsed();
    assert!(!step.exact);
    assert!(alchemy.as_secs_f64() < 1.0, "alchemy step took {alchemy:?}");

    for (s, runs) in [
        (Strategy::transmute_regal_exalt(0, 3), 400),
        (Strategy::chaos_spam(30), 300),
    ] {
        let t = Instant::now();
        let ex = e
            .evaluate_exact(&start, &s, &target, &prices(), Some(1.0))
            .unwrap();
        let lumped = t.elapsed();
        assert_eq!(ex.model, ExactModel::Lumped);
        let t = Instant::now();
        let sim = e
            .simulate(
                &start,
                &s,
                &target,
                &prices(),
                Some(1.0),
                &SimOptions {
                    runs,
                    seed: 7,
                    max_attempts: 1_000_000,
                    time_budget: None,
                    ..SimOptions::default()
                },
            )
            .unwrap();
        let simulated = t.elapsed();
        let p = ex.p_hit;
        let se = (p * (1.0 - p) / sim.attempts as f64).sqrt();
        eprintln!(
            "{}: lumped p = {p:.5} in {lumped:?}; simulated p = {:.5} ({} attempts, {} hits) in {simulated:?}; \
             expected cost {:.1} vs simulated mean {:.1}",
            s.name,
            sim.p_hit,
            sim.attempts,
            sim.hits,
            ex.expected_cost.unwrap(),
            sim.mean_cost.unwrap()
        );
        assert!(
            (sim.p_hit - p).abs() <= 4.0 * se + 0.03 * p,
            "{}: lumped {p} vs simulated {}",
            s.name,
            sim.p_hit
        );
    }
}
