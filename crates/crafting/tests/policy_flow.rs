//! The optimal policy as a flow: the most common route of its simulated attempts with the
//! branches at each step, on the SYNTHETIC `tests/fixtures/synthetic_ops.json`.

use std::collections::HashMap;
use std::time::Duration;

use crafting::{Engine, OptimizeRequest, Requirement, Target};
use domain::{FlowKind, FlowStep};

fn engine() -> Engine {
    Engine::from_json(include_str!("fixtures/synthetic_ops.json")).expect("synthetic data is valid")
}

fn prices() -> HashMap<String, f64> {
    [
        ("Orb of Transmutation", 1.0),
        ("Orb of Augmentation", 1.0),
        ("Regal Orb", 3.0),
        ("Exalted Orb", 8.0),
        ("Greater Exalted Orb", 30.0),
        ("Orb of Alchemy", 2.0),
        ("Chaos Orb", 4.0),
        ("Orb of Annulment", 10.0),
        ("Essence of Flames", 5.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn request() -> OptimizeRequest {
    let target = Target {
        base: "iron_ring".into(),
        requirements: vec![
            Requirement::group("Life").max_tier(1),
            Requirement::group("FireRes"),
        ],
    };
    let mut r = OptimizeRequest::new(target, 50, 2.0);
    r.top = 100;
    r.time_budget = Some(Duration::from_secs(60));
    r
}

fn policy() -> crafting::Ranked {
    let out = engine().optimize(&request(), &prices()).unwrap();
    out.ranked
        .into_iter()
        .find(|r| r.policy)
        .expect("a policy plan")
}

#[test]
fn policy_plans_get_a_flow_and_a_spread() {
    let p = policy();
    assert!(!p.flow.is_empty() && p.flow.len() <= 40);
    assert!(p.p50_cost.is_some() && p.p90_cost.is_some() && p.p10_cost.is_some());
    assert_eq!(p.quantiles.len(), 19);
    assert!(p.quantiles.windows(2).all(|w| w[0] <= w[1]));
    assert!(p.p50_cost.unwrap() <= p.p90_cost.unwrap());
    assert!(p.p_hit.is_some_and(|v| v > 0.0 && v <= 1.0));
    // The main line is the route to the target: depth 0 ends with a stop.
    let main: Vec<&FlowStep> = p.flow.iter().filter(|s| s.depth == 0).collect();
    assert_eq!(
        main.last().map(|s| s.kind),
        Some(FlowKind::Stop),
        "{main:#?}"
    );
    assert!(main[0].method.is_some() && main[0].outcome.is_none());
    // Every step after the first says how the one above turned out.
    for s in &p.flow[1..] {
        if s.kind != FlowKind::Other {
            assert!(s.branch_chance.is_some_and(|c| c > 0.0 && c <= 1.0));
        }
    }
    // Ids are unique and in order.
    assert!(p.flow.iter().enumerate().all(|(i, s)| s.id as usize == i));
}

#[test]
fn step_costs_add_up_to_the_policys_mean() {
    let p = policy();
    // Per attempt: the base plus the steps; a craft takes 1 / p_hit attempts on average.
    // No salvage in this request, so failed attempts have no refund.
    let per_attempt: f64 = 2.0 + p.flow.iter().map(|s| s.cost.unwrap_or(0.0)).sum::<f64>();
    let from_flow = per_attempt / p.p_hit.unwrap();
    let mean = p.expected_cost.unwrap();
    assert!(
        (from_flow - mean).abs() <= 0.05 * mean,
        "flow {from_flow} vs mean {mean}"
    );
    // The right-skewed spread: the median sits under the mean, and the percentiles (5th to
    // 95th) average close to it.
    assert!(p.p50_cost.unwrap() < mean);
    let avg = p.quantiles.iter().sum::<f64>() / p.quantiles.len() as f64;
    assert!(
        (avg - mean).abs() <= 0.25 * mean,
        "quantile mean {avg} vs {mean}"
    );
}

#[test]
fn rare_branches_are_folded() {
    let p = policy();
    let attempts = p.flow[0].reach.map(|r| 1.0 / r).unwrap_or(1.0);
    assert!(
        (attempts - 1.0).abs() < 1e-9,
        "the first step is reached by every attempt"
    );
    for s in &p.flow {
        if !s.otherwise {
            continue;
        }
        match s.kind {
            // A route that goes on is drawn only when it matters among all attempts.
            FlowKind::Use => assert!(s.reach.unwrap_or(0.0) >= 0.05 - 1e-9, "{s:?}"),
            // An ending, when it is a fair part of the step's attempts.
            FlowKind::Stop | FlowKind::Restart => {
                assert!(s.branch_chance.unwrap_or(0.0) >= 0.05 - 1e-9, "{s:?}");
            }
            _ => {}
        }
    }
}
