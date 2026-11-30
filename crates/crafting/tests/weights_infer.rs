//! Pluggable weights, confidence metadata, value rerolls and inferring the method behind an
//! observed change, on the SYNTHETIC dataset (tests/fixtures/synthetic.json, made-up numbers).

use std::collections::HashMap;
use std::sync::Arc;

use crafting::weights::{FileWeights, ObservedWeights, UniformWeights};
use crafting::{
    Condition, Engine, Error, Item, ItemMod, Rarity, Requirement, Step, Strategy, Target,
};

fn engine() -> Engine {
    Engine::from_json(include_str!("fixtures/synthetic.json")).expect("synthetic data is valid")
}

fn ring(rarity: Rarity, mods: &[(&str, Vec<i32>)]) -> Item {
    Item {
        base: "iron_ring".into(),
        item_level: 50,
        rarity,
        mods: mods
            .iter()
            .map(|(id, values)| ItemMod {
                id: (*id).into(),
                values: values.clone(),
                fractured: false,
                desecrated: false,
            })
            .collect(),
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} != {b}");
}

#[test]
fn data_weights_are_estimates_without_interval() {
    let pool = engine().pool(&ring(Rarity::Magic, &[]), 0).unwrap();
    let c = pool[0].confidence.unwrap();
    assert!(c.estimate);
    assert_eq!(c.samples, 0);
    assert_eq!(c.interval, None);
}

#[test]
fn uniform_weights() {
    let e = engine().with_weights(Arc::new(UniformWeights));
    let pool = e.pool(&ring(Rarity::Magic, &[]), 0).unwrap();
    assert_eq!(pool.len(), 6);
    for c in &pool {
        close(c.probability, 1.0 / 6.0);
        assert!(c.confidence.unwrap().estimate);
    }
}

#[test]
fn observed_weights_give_intervals() {
    let mut w = ObservedWeights::new(1.0).unwrap();
    for _ in 0..9 {
        w.observe("life_t1");
    }
    let e = engine().with_weights(Arc::new(w));
    let pool = e.pool(&ring(Rarity::Magic, &[]), 0).unwrap();
    // life_t1: 1 + 9 = 10; the other five: 1 each. Total 15.
    let life = pool.iter().find(|c| c.id == "life_t1").unwrap();
    close(life.probability, 10.0 / 15.0);
    let c = life.confidence.unwrap();
    assert!(!c.estimate);
    assert_eq!(c.samples, 9);
    let [lo, hi] = c.interval.unwrap();
    assert!(lo < life.probability && life.probability < hi && hi <= 1.0);
}

#[test]
fn file_weights_override_some_mods() {
    let json =
        r#"{"source": "test", "weights": [{"mod": "life_t1", "weight": 2.0, "samples": 30}]}"#;
    let e = engine().with_weights(Arc::new(
        FileWeights::from_json(json, UniformWeights).unwrap(),
    ));
    let pool = e.pool(&ring(Rarity::Magic, &[]), 0).unwrap();
    let life = pool.iter().find(|c| c.id == "life_t1").unwrap();
    close(life.probability, 2.0 / 7.0);
    // Mixed with uniform guesses: still an estimate, no interval.
    let c = life.confidence.unwrap();
    assert!(c.estimate);
    assert_eq!(c.interval, None);

    let bad = r#"{"source": "test", "weights": [{"mod": "life_t1", "weight": -1, "samples": 1}]}"#;
    assert!(FileWeights::from_json(bad, UniformWeights).is_err());
    let dup = r#"{"source": "t", "weights": [{"mod": "a", "weight": 1, "samples": 1}, {"mod": "a", "weight": 2, "samples": 1}]}"#;
    assert!(FileWeights::from_json(dup, UniformWeights).is_err());
}

#[test]
fn divine_until_value_is_exact() {
    let e = engine();
    let start = ring(
        Rarity::Rare,
        &[("life_t1", vec![20]), ("fire_t1", vec![10])],
    );
    let target = Target {
        base: "iron_ring".into(),
        requirements: vec![Requirement::group("Life").min_value(25)],
    };
    let s = Strategy {
        name: "Divine until Life 25+".into(),
        stop_on_hit: true,
        steps: vec![Step::UseUntil {
            method: "divine".into(),
            until: Condition::TargetHit,
            max_uses: 3,
        }],
    };
    let prices: HashMap<String, f64> = [("Divine Orb".to_string(), 100.0)].into();
    let est = e
        .evaluate_exact(&start, &s, &target, &prices, Some(0.0))
        .unwrap();
    // Each divine: 20..=29 is 25+ half the time.
    close(est.p_hit, 1.0 - 0.5_f64.powi(3));
}

#[test]
fn infer_single_methods() {
    let e = engine();
    let one = |before: Item, after: Item, method: &str, likelihood: f64| {
        let got = e.infer(&before, &after).unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].method, method);
        close(got[0].likelihood, likelihood);
        close(got[0].posterior, 1.0);
    };
    // Augment: suffix pool fire 100, cold 100, hybrid 50.
    one(
        ring(Rarity::Magic, &[("life_t2", vec![])]),
        ring(Rarity::Magic, &[("life_t2", vec![]), ("fire_t1", vec![])]),
        "augment",
        0.4,
    );
    // Regal: rare pool mana 100 + fire 100 + cold 100 + hybrid 50.
    one(
        ring(Rarity::Magic, &[("life_t2", vec![])]),
        ring(Rarity::Rare, &[("life_t2", vec![]), ("fire_t1", vec![])]),
        "regal",
        100.0 / 350.0,
    );
    // Chaos: remove cold (1/2), then fire out of 100+50+100+100+50.
    one(
        ring(Rarity::Rare, &[("mana_t1", vec![]), ("cold_t1", vec![])]),
        ring(Rarity::Rare, &[("mana_t1", vec![]), ("fire_t1", vec![])]),
        "chaos",
        0.5 * 100.0 / 400.0,
    );
    // Annulment: one of three.
    one(
        ring(
            Rarity::Rare,
            &[
                ("mana_t1", vec![]),
                ("cold_t1", vec![]),
                ("fire_t1", vec![]),
            ],
        ),
        ring(Rarity::Rare, &[("mana_t1", vec![]), ("fire_t1", vec![])]),
        "annul",
        1.0 / 3.0,
    );
    // Divine: these exact values out of 10 × 11.
    one(
        ring(
            Rarity::Rare,
            &[("life_t1", vec![20]), ("fire_t1", vec![10])],
        ),
        ring(
            Rarity::Rare,
            &[("life_t1", vec![25]), ("fire_t1", vec![18])],
        ),
        "divine",
        1.0 / 110.0,
    );
    // Essence: magic to rare with the essence mod.
    one(
        ring(Rarity::Magic, &[("mana_t1", vec![])]),
        ring(Rarity::Rare, &[("mana_t1", vec![]), ("ess_life", vec![])]),
        "essence_body",
        1.0,
    );
}

#[test]
fn infer_ranks_competing_methods() {
    let e = engine();
    // Rare [mana, cold] → rare [mana, cold, life_t1]: exalt (50 out of
    // life_t2 100 + life_t1 50 + fire 100, the hybrid blocked by cold = 250), greater exalt (only
    // life_t1 qualifies: 1), sinistral exalt (prefixes life_t2, life_t1: 1/3).
    let got = e
        .infer(
            &ring(Rarity::Rare, &[("mana_t1", vec![]), ("cold_t1", vec![])]),
            &ring(
                Rarity::Rare,
                &[
                    ("mana_t1", vec![]),
                    ("cold_t1", vec![]),
                    ("life_t1", vec![]),
                ],
            ),
        )
        .unwrap();
    let methods: Vec<&str> = got.iter().map(|i| i.method.as_str()).collect();
    assert_eq!(methods, ["greater_exalt", "sinistral_exalt", "exalt"]);
    let total = 1.0 + 1.0 / 3.0 + 50.0 / 250.0;
    close(got[0].posterior, 1.0 / total);
    close(got.iter().map(|i| i.posterior).sum::<f64>(), 1.0);
}

#[test]
fn infer_nothing_or_unexplained() {
    let e = engine();
    let it = ring(Rarity::Rare, &[("mana_t1", vec![30])]);
    assert!(e.infer(&it, &it).unwrap().is_empty());
    // Two mods appear at once on a rare: no single method here does that.
    let after = ring(
        Rarity::Rare,
        &[
            ("mana_t1", vec![30]),
            ("fire_t1", vec![]),
            ("cold_t1", vec![]),
        ],
    );
    assert!(e.infer(&it, &after).unwrap().is_empty());
    let mut other = it.clone();
    other.item_level = 60;
    assert!(matches!(e.infer(&it, &other), Err(Error::InvalidItem(_))));
}

/// Telemetry's weights are keyed by stat template, not mod id: a key scales every tier of
/// its stat by its weight over the mean listed weight; unlisted mods keep the data weight.
#[test]
fn template_weights_scale_by_stat_template() {
    use crafting::{TemplateWeights, WeightsOrigin};
    // Life seen 3x as often as mana: factors 1.5 and 0.5 around the mean.
    let w = TemplateWeights::new(
        [
            ("+# to maximum Life", 3.0, 30),
            ("+68 to maximum Mana", 1.0, 10),
        ],
        WeightsOrigin::Local,
    )
    .unwrap();
    assert_eq!(w.len(), 2);
    let e = engine().with_weights(Arc::new(w));
    assert_eq!(e.weights_origin(), WeightsOrigin::Local);
    let pool = e.pool(&ring(Rarity::Magic, &[]), 0).unwrap();
    let p: HashMap<&str, f64> = pool
        .iter()
        .map(|c| (c.id.as_str(), c.probability))
        .collect();
    // Data weights: life_t2 100, life_t1 50, mana 100, fire 100, cold 100, hybrid 50.
    // Scaled: life_t2 150, life_t1 75, mana 50, the rest unchanged; total 525.
    close(p["life_t2"], 150.0 / 525.0);
    close(p["life_t1"], 75.0 / 525.0);
    close(p["mana_t1"], 50.0 / 525.0);
    close(p["fire_t1"], 100.0 / 525.0);
    // Every weight in the pool is labelled an estimate (file weights carry no interval).
    assert!(pool.iter().all(|c| c.confidence.unwrap().estimate));
}

#[test]
fn template_weights_refuse_bad_numbers() {
    use crafting::{TemplateWeights, WeightsOrigin};
    assert!(
        TemplateWeights::new([("+# to maximum Life", -1.0, 1)], WeightsOrigin::Server).is_err()
    );
    assert!(
        TemplateWeights::new([("+# to maximum Life", f64::NAN, 1)], WeightsOrigin::Server).is_err()
    );
    assert!(
        TemplateWeights::new([], WeightsOrigin::Server)
            .unwrap()
            .is_empty()
    );
}
