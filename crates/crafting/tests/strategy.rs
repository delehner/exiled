//! Strategies on the SYNTHETIC dataset (tests/fixtures/synthetic.json, made-up numbers):
//! exact figures worked out by hand, the simulation converging to them, and the guide text.

use std::collections::HashMap;

use crafting::{Condition, Engine, Error, Item, Requirement, SimOptions, Step, Strategy, Target};

fn engine() -> Engine {
    Engine::from_json(include_str!("fixtures/synthetic.json")).expect("synthetic data is valid")
}

fn prices() -> HashMap<String, f64> {
    [
        ("Orb of Transmutation", 1.0),
        ("Orb of Augmentation", 2.0),
        ("Regal Orb", 5.0),
        ("Exalted Orb", 10.0),
        ("Orb of Alchemy", 3.0),
        ("Chaos Orb", 4.0),
        ("Essence of the Body", 6.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn life_and_fire() -> Target {
    Target {
        base: "iron_ring".into(),
        requirements: vec![
            Requirement::group("Life").max_tier(1),
            Requirement::group("FireRes"),
        ],
    }
}

fn start() -> Item {
    Item::normal("iron_ring", 50)
}

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b} (tolerance {tol})");
}

/// Transmute + augment, then stop.
fn two_steps() -> Strategy {
    Strategy {
        name: "Transmute and augment".into(),
        stop_on_hit: true,
        steps: vec![
            Step::Use {
                method: "transmute".into(),
            },
            Step::Use {
                method: "augment".into(),
            },
        ],
    }
}

#[test]
fn exact_two_step_attempt() {
    let e = engine();
    // Transmute life_t1 (0.1), then augment fire or hybrid (150/250 = 0.6): 0.06.
    // Transmute fire (0.2) or hybrid (0.1), then augment life_t1 (50/250 = 0.2): 0.06.
    // (The hybrid has the FireRes group, so it meets the fire requirement.) Total 0.12.
    let est = e
        .evaluate_exact(
            &start(),
            &two_steps(),
            &life_and_fire(),
            &prices(),
            Some(3.0),
        )
        .unwrap();
    close(est.p_hit, 0.12, 1e-12);
    // Every attempt costs base 3 + transmute 1 + augment 2 = 6, whatever happens.
    close(est.cost_per_attempt, 6.0, 1e-12);
    close(est.expected_attempts.unwrap(), 1.0 / 0.12, 1e-9);
    close(est.expected_cost.unwrap(), 6.0 / 0.12, 1e-9);
    // Fixed cost per attempt: Var = Var[K] * 6^2 with Var[K] = (1-p)/p^2.
    let sd = ((1.0_f64 - 0.12) / (0.12 * 0.12)).sqrt() * 6.0;
    close(est.cost_std_dev.unwrap(), sd, 1e-9);
    let uses: HashMap<&str, f64> = est
        .usage
        .iter()
        .map(|u| (u.item.as_str(), u.count))
        .collect();
    close(uses["Orb of Transmutation"], 1.0 / 0.12, 1e-9);
    close(uses["Orb of Augmentation"], 1.0 / 0.12, 1e-9);
}

#[test]
fn simulation_converges_to_exact() {
    let e = engine();
    let options = SimOptions {
        runs: 4_000,
        seed: 12345,
        max_attempts: 10_000,
        ..SimOptions::default()
    };
    for strategy in [
        two_steps(),
        Strategy::transmute_regal_exalt(1, 3),
        Strategy::chaos_spam(10),
        Strategy::essence_spam("essence_body", 3),
    ] {
        let target = if strategy.name == "Essence spam" {
            Target {
                base: "iron_ring".into(),
                requirements: vec![
                    Requirement::group("Life"),
                    Requirement::group("FireRes").min_value(15),
                ],
            }
        } else {
            life_and_fire()
        };
        let ev = e
            .evaluate(&start(), &strategy, &target, &prices(), Some(3.0), &options)
            .unwrap();
        let exact = ev.exact.as_ref().expect("small enough to be exact");
        let sim = &ev.simulated;
        assert_eq!(sim.finished, sim.runs, "{}", strategy.name);
        let p = exact.p_hit;
        assert!(p > 0.0 && p < 1.0, "{}: p = {p}", strategy.name);
        // Hits over attempts: within 4 standard errors.
        let se = (p * (1.0 - p) / sim.attempts as f64).sqrt();
        close(sim.p_hit, p, 4.0 * se);
        // Mean total cost: within 4 standard errors of the mean.
        let mean = exact.expected_cost.unwrap();
        let sd = exact.cost_std_dev.unwrap();
        close(
            sim.mean_cost.unwrap(),
            mean,
            4.0 * sd / f64::from(sim.finished).sqrt(),
        );
        // Spread: the sample standard deviation within 10% of the exact one.
        close(sim.cost_std_dev.unwrap(), sd, 0.1 * sd);
        assert!(sim.p10_cost.unwrap() <= sim.p50_cost.unwrap());
        assert!(sim.p50_cost.unwrap() <= sim.p90_cost.unwrap());
        assert_eq!(ev.source, e.data().source);
        assert!(ev.missing_prices.is_empty(), "{:?}", ev.missing_prices);
    }
}

#[test]
fn simulation_is_reproducible() {
    let e = engine();
    let options = SimOptions {
        runs: 200,
        seed: 7,
        max_attempts: 1_000,
        ..SimOptions::default()
    };
    let s = Strategy::transmute_regal_exalt(1, 3);
    let a = e
        .simulate(
            &start(),
            &s,
            &life_and_fire(),
            &prices(),
            Some(3.0),
            &options,
        )
        .unwrap();
    let b = e
        .simulate(
            &start(),
            &s,
            &life_and_fire(),
            &prices(),
            Some(3.0),
            &options,
        )
        .unwrap();
    assert_eq!(a, b);
}

#[test]
fn stop_rule_restarts_and_unreachable_targets() {
    let e = engine();
    // Life tier 1 can't roll below item level 40: p = 0, no cost, and the simulation stops
    // after 10 crafts without a hit.
    let low = Item::normal("iron_ring", 30);
    let ev = e
        .evaluate(
            &low,
            &Strategy::transmute_regal_exalt(1, 3),
            &life_and_fire(),
            &prices(),
            Some(3.0),
            &SimOptions {
                runs: 50,
                seed: 1,
                max_attempts: 200,
                ..SimOptions::default()
            },
        )
        .unwrap();
    let exact = ev.exact.unwrap();
    assert_eq!(exact.p_hit, 0.0);
    assert_eq!(exact.expected_cost, None);
    assert_eq!(ev.simulated.finished, 0);
    assert_eq!(ev.simulated.runs, 10);
    assert_eq!(ev.simulated.p50_cost, None);
}

#[test]
fn missing_prices_are_reported() {
    let e = engine();
    let mut p = prices();
    p.remove("Orb of Augmentation");
    let ev = e
        .evaluate(
            &start(),
            &two_steps(),
            &life_and_fire(),
            &p,
            None,
            &SimOptions {
                runs: 10,
                ..SimOptions::default()
            },
        )
        .unwrap();
    assert_eq!(ev.missing_prices, ["Orb of Augmentation", "Iron Ring"]);
    // Only the transmute is priced.
    close(ev.exact.unwrap().cost_per_attempt, 1.0, 1e-12);
}

#[test]
fn unknown_ids_are_errors() {
    let e = engine();
    let mut s = two_steps();
    s.steps.push(Step::Use {
        method: "mirror".into(),
    });
    let err = e
        .evaluate_exact(&start(), &s, &life_and_fire(), &prices(), Some(1.0))
        .unwrap_err();
    assert_eq!(
        err,
        Error::Unknown {
            kind: "method",
            id: "mirror".into()
        }
    );
    let mut t = life_and_fire();
    t.requirements.push(Requirement::group("Nope"));
    let err = e
        .evaluate_exact(&start(), &two_steps(), &t, &prices(), Some(1.0))
        .unwrap_err();
    assert!(matches!(
        err,
        Error::Unknown {
            kind: "mod group",
            ..
        }
    ));
    let mut t = life_and_fire();
    t.base = "short_sword".into();
    let err = e
        .evaluate_exact(&start(), &two_steps(), &t, &prices(), Some(1.0))
        .unwrap_err();
    assert!(matches!(err, Error::InvalidItem(_)));
}

#[test]
fn strategy_round_trips_through_json() {
    let s = Strategy::transmute_regal_exalt(1, 3);
    let json = serde_json::to_string(&s).unwrap();
    let back: Strategy = serde_json::from_str(&json).unwrap();
    assert_eq!(s, back);

    let hand = r#"{
        "name": "Hand-written",
        "steps": [
            {"step": "use", "method": "transmute"},
            {"step": "if", "condition": {"if": "has_mod", "requirement": {"group": "Life", "max_tier": 1}},
             "then": [{"step": "use_until", "method": "augment", "until": {"if": "target_hit"}, "max_uses": 1}],
             "otherwise": [{"step": "restart"}]}
        ]
    }"#;
    let s: Strategy = serde_json::from_str(hand).unwrap();
    assert!(s.stop_on_hit);
    assert_eq!(s.methods(), ["transmute", "augment"]);
    // A condition requirement outside the target works in both evaluators.
    let e = engine();
    let est = e
        .evaluate_exact(&start(), &s, &life_and_fire(), &prices(), Some(3.0))
        .unwrap();
    // Life T1 first (0.1), then fire or hybrid (0.6).
    close(est.p_hit, 0.06, 1e-12);

    let bad = r#"{"name": "x", "steps": [{"step": "use", "method": "a", "extra": 1}]}"#;
    assert!(serde_json::from_str::<Strategy>(bad).is_err());
}

#[test]
fn guide_snapshot() {
    let e = engine();
    let mut s = Strategy::transmute_regal_exalt(1, 3);
    // A decision point with both branches, to pin the numbering.
    s.steps.insert(
        3,
        Step::If {
            condition: Condition::FreeAffix {
                affix: crafting::Affix::Suffix,
            },
            then: vec![Step::Use {
                method: "regal".into(),
            }],
            otherwise: vec![
                Step::Use {
                    method: "regal".into(),
                },
                Step::Stop,
            ],
        },
    );
    let target = Target {
        base: "iron_ring".into(),
        requirements: vec![
            Requirement::group("Life").max_tier(1).min_value(25),
            Requirement::group("FireRes"),
        ],
    };
    let guide = e.guide(&s, &target, &start()).unwrap();
    let expected = "\
Guide: Transmute, augment, regal, exalt
Target: Iron Ring, item level 50
  - +# to maximum Life (tier 1, at least 25)
  - +#% to Fire Resistance
Stop as soon as the item has every target mod.
Skip a step when its currency can't be used on the item.

1. Use Orb of Transmutation.
2. Use Orb of Augmentation.
3. If the item has fewer than 1 of the target mods:
   3.1. Start over with a new base.
4. If the item has a free suffix:
   4.1. Use Regal Orb.
   Otherwise:
   4.2. Use Regal Orb.
   4.3. Stop here.
5. Use Regal Orb.
6. Use Exalted Orb until the item has every target mod (at most 3 times).
If the steps run out before the item has every target mod, start over with a new base.
";
    assert_eq!(guide, expected);
}

#[test]
fn flow_follows_the_guide_and_the_simulation() {
    let e = engine();
    let strategy = Strategy {
        name: "Transmute, then branch".into(),
        stop_on_hit: true,
        steps: vec![
            Step::Use {
                method: "transmute".into(),
            },
            Step::If {
                condition: Condition::TargetMods { at_least: 1 },
                then: vec![Step::Use {
                    method: "augment".into(),
                }],
                otherwise: vec![Step::Restart],
            },
        ],
    };
    let options = SimOptions {
        runs: 300,
        ..SimOptions::default()
    };
    let ev = e
        .evaluate(
            &start(),
            &strategy,
            &life_and_fire(),
            &prices(),
            Some(3.0),
            &options,
        )
        .unwrap();
    let ids: Vec<(u32, u32, bool)> = ev
        .flow
        .iter()
        .map(|s| (s.id, s.depth, s.otherwise))
        .collect();
    assert_eq!(
        ids,
        [(0, 0, false), (1, 0, false), (2, 1, false), (3, 1, true)]
    );
    assert_eq!(ev.flow[0].method.as_deref(), Some("Orb of Transmutation"));
    assert_eq!(ev.flow[0].unit_cost, Some(1.0));
    assert_eq!(ev.flow[0].reach, Some(1.0));
    assert_eq!(ev.flow[0].uses, Some(1.0));
    assert!(
        !ev.flow[0].pool.is_empty(),
        "the first random addition lists its mods"
    );
    let p: f64 = ev.flow[0].pool.iter().map(|m| m.probability).sum();
    assert!(p > 0.0 && p <= 1.0 + 1e-9);
    // Every attempt ends somewhere: at the augment, or at the restart.
    let ends: f64 = ev
        .flow
        .iter()
        .map(|s| s.ends_hit.unwrap_or(0.0) + s.ends_miss.unwrap_or(0.0))
        .sum();
    close(ends, 1.0, 1e-9);
    assert!(ev.simulated.quantiles.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn attempts_end_on_the_last_real_step_not_on_a_decision() {
    let e = engine();
    let strategy = Strategy {
        name: "Transmute, then maybe augment".into(),
        stop_on_hit: false,
        steps: vec![
            Step::Use {
                method: "transmute".into(),
            },
            Step::If {
                condition: Condition::TargetMods { at_least: 1 },
                then: vec![Step::Use {
                    method: "augment".into(),
                }],
                otherwise: vec![],
            },
        ],
    };
    let options = SimOptions {
        runs: 400,
        ..SimOptions::default()
    };
    let ev = e
        .evaluate(
            &start(),
            &strategy,
            &life_and_fire(),
            &prices(),
            Some(3.0),
            &options,
        )
        .unwrap();
    let ends = |i: usize| ev.flow[i].ends_hit.unwrap() + ev.flow[i].ends_miss.unwrap();
    assert_eq!(ends(1), 0.0, "the decision never ends an attempt");
    close(ends(0) + ends(2), 1.0, 1e-9);
    assert!(
        ends(0) > 0.0,
        "a miss before the decision ends on the transmute"
    );
    assert!(
        ends(2) > 0.0,
        "the augment ends the attempts that take the branch"
    );
    let steps: f64 = ev.flow.iter().filter_map(|s| s.cost).sum();
    let sim = &ev.simulated;
    close(
        steps + 3.0,
        sim.mean_cost.unwrap() * sim.hits as f64 / sim.attempts as f64,
        1e-6,
    );
}
