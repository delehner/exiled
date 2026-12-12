//! Broadened craft targets (change `craft-flexible-targets`): "at least N of these mods".
//! On the SYNTHETIC fixture (made-up numbers) with a lightning and a chaos resistance and
//! tags added in the test.

use std::collections::BTreeMap;

use crafting::{Alternative, Engine, EnginePlanner, Requirement, Target};
use domain::{
    CraftError, CraftGroup, CraftIssue, CraftPlanner, CraftRequest, CraftTarget, Rates, StatKind,
    StatOrigin, StatTarget,
};
use serde_json::{Value, json};

const SYNTHETIC: &str = include_str!("fixtures/synthetic.json");
const FIRE: &str = "+#% to Fire Resistance";
const COLD: &str = "+#% to Cold Resistance";
const LIGHTNING: &str = "+#% to Lightning Resistance";
const CHAOS: &str = "+#% to Chaos Resistance";
const LIFE: &str = "+# to maximum Life";

/// The fixture with lightning and chaos resistances and the pool tags real data has.
fn data() -> String {
    build(false)
}

fn build(hybrid: bool) -> String {
    let mut v: Value = serde_json::from_str(SYNTHETIC).unwrap();
    let mods = v["mods"].as_array_mut().unwrap();
    // The hybrid fire-and-cold mod fills both plain slots of fire + cold, which a broadened
    // target counts once: the comparisons below leave it out.
    mods.retain(|m| hybrid || m["id"] != "hybrid_res");
    let res = |id: &str, text: &str, group: &str, tags: &[&str]| {
        json!({
            "id": id, "text": text, "affix": "suffix", "groups": [group], "tier": 1,
            "level": 1, "tags": tags,
            "stats": [{"id": format!("{group}_stat"), "min": 10, "max": 20}],
            "weights": [{"tag": "ring", "weight": 100}, {"tag": "default", "weight": 0}]
        })
    };
    mods.push(res(
        "lightning_t1",
        LIGHTNING,
        "LightningRes",
        &[
            "elemental",
            "lightning_resistance",
            "elemental_resistance",
            "resistance",
        ],
    ));
    mods.push(res(
        "chaos_t1",
        CHAOS,
        "ChaosRes",
        &["chaos_resistance", "resistance"],
    ));
    for m in mods.iter_mut() {
        let tags = match m["id"].as_str().unwrap() {
            "fire_t1" => json!([
                "elemental",
                "fire_resistance",
                "elemental_resistance",
                "resistance"
            ]),
            "cold_t1" => json!([
                "elemental",
                "cold_resistance",
                "elemental_resistance",
                "resistance"
            ]),
            _ => continue,
        };
        m["tags"] = tags;
    }
    v.to_string()
}

fn planner() -> EnginePlanner {
    EnginePlanner::new(Engine::from_json(&data()).unwrap(), "synthetic test data")
}

struct TestRates;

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
        BTreeMap::from([
            ("Orb of Transmutation", 0.1),
            ("Orb of Augmentation", 0.2),
            ("Regal Orb", 0.5),
            ("Greater Exalted Orb", 3.0),
            ("Orb of Alchemy", 0.3),
            ("Chaos Orb", 0.5),
            ("Orb of Annulment", 2.0),
        ])
        .get(currency)
        .copied()
    }
}

fn stat(template: &str) -> StatTarget {
    StatTarget {
        template: template.into(),
        min: None,
        values: Vec::new(),
        max_tier: None,
        kind: StatKind::Explicit,
        origin: StatOrigin::Rolled,
        weight: 1.0,
        hybrid: None,
    }
}

fn group(count: u32, members: &[&str]) -> CraftGroup {
    CraftGroup {
        count,
        members: members.iter().map(|t| stat(t)).collect(),
        preset: None,
        label: None,
    }
}

fn ring(stats: &[&str], groups: Vec<CraftGroup>) -> CraftTarget {
    CraftTarget {
        slot: None,
        item_class: Some("Ring".into()),
        base_type: Some("Iron Ring".into()),
        min_item_level: Some(40),
        stats: stats.iter().map(|t| stat(t)).collect(),
        groups,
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

fn best_cost(p: &EnginePlanner, t: &CraftTarget) -> f64 {
    let plans = p.plans(t, &TestRates, Some(1.0), &quick()).unwrap();
    assert!(!plans.options.is_empty(), "skipped: {:?}", plans.skipped);
    plans
        .options
        .iter()
        .filter_map(|o| o.plan.expected_cost)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_group_maps_to_one_slot_per_wanted_mod() {
    let mapped = planner()
        .map_target(&ring(&[LIFE], vec![group(2, &[FIRE, COLD, LIGHTNING])]), 0)
        .unwrap();
    let reqs = &mapped.target.requirements;
    assert_eq!(reqs.len(), 3, "life and two slots");
    assert!(!reqs[0].is_broad());
    assert_eq!(reqs[1], reqs[2]);
    let groups: Vec<String> = reqs[1].alternatives().map(|a| a.group).collect();
    assert_eq!(groups, ["FireRes", "ColdRes", "LightningRes"]);
}

#[test]
fn a_group_cannot_want_more_than_its_mod_groups_can_give() {
    let p = planner();
    let issues = |t: &CraftTarget| match p.map_target(t, 0) {
        Err(CraftError::Infeasible(i)) => i,
        other => panic!("expected issues, got {other:?}"),
    };
    let i = issues(&ring(&[], vec![group(3, &[FIRE, COLD])]));
    assert!(
        matches!(&i[..], [CraftIssue::GroupTooFew { count: 3, available: 2, groups, drop_groups, .. }]
            if groups == &[0] && drop_groups == &[0]),
        "{i:?}"
    );
    assert_eq!(
        i[0].english(),
        "a group wants 3 mods but only 2 of its mods can roll together"
    );
    // The same mod group twice is one alternative.
    let i = issues(&ring(&[], vec![group(2, &[FIRE, FIRE])]));
    assert!(
        matches!(i[0], CraftIssue::GroupTooFew { available: 1, .. }),
        "{i:?}"
    );
    // No member rolls on the base.
    let i = issues(&ring(
        &[],
        vec![group(1, &[FIRE]), group(1, &["+# to Nothing", "+# to Zip"])],
    ));
    assert!(
        matches!(i[..], [CraftIssue::GroupTooFew { available: 0, ref groups, .. }] if groups == &[1]),
        "{i:?}"
    );
    // 0 and above 6 are refused, in the planner and in the custom check.
    for count in [0, 7] {
        let i = issues(&ring(&[], vec![group(count, &[FIRE, COLD])]));
        assert!(
            matches!(i[0], CraftIssue::GroupCount { max: 6, .. }),
            "{i:?}"
        );
        assert!(
            p.validate_custom(&ring(&[], vec![group(count, &[FIRE, COLD])]))
                .iter()
                .any(|x| matches!(x, crafting::custom::CustomIssue::GroupCount { max: 6, .. }))
        );
    }
}

#[test]
fn slots_that_cannot_all_be_filled_by_different_mods_are_a_shortage() {
    // Cold plain, and one of fire or... only cold: the two need two mods but one group gives one.
    let p = planner();
    let t = ring(&[COLD], vec![group(1, &[COLD, "+# to Nothing"])]);
    let Err(CraftError::Infeasible(i)) = p.map_target(&t, 0) else {
        panic!("expected a shortage");
    };
    assert!(
        matches!(&i[..], [CraftIssue::GroupsShortage { slots: 2, mods: 1, groups, .. }] if groups == &[0]),
        "{i:?}"
    );
    assert!(p.validate_custom(&t).iter().any(|x| matches!(
        x,
        crafting::custom::CustomIssue::GroupsShortage { slots: 2, mods: 1 }
    )));
}

#[test]
fn a_group_that_kept_one_alternative_still_counts_a_mod_once() {
    // {fire, cold} where fire can't roll leaves one alternative (cold). Next to a plain cold
    // requirement the two slots both want cold: with exclusivity that is a shortage, not a hit.
    let engine = Engine::from_json(&build(true)).unwrap();
    let alt = |g: &str| Alternative {
        group: g.into(),
        max_tier: None,
        stat: None,
        min_value: None,
    };
    let mut slot = Requirement::any_of(vec![alt("ColdRes")], None).unwrap();
    slot.grouped = true;
    let target = Target {
        base: "iron_ring".into(),
        requirements: vec![Requirement::group("ColdRes"), slot],
    };
    let item = crafting::Item {
        base: "iron_ring".into(),
        item_level: 40,
        rarity: crafting::data::Rarity::Rare,
        mods: vec![crafting::ItemMod {
            id: "cold_t1".into(),
            values: Vec::new(),
            fractured: false,
            desecrated: false,
        }],
    };
    let mdp = engine
        .mdp(&item, &target, &["chaos"], &NoPrices, 10_000)
        .unwrap();
    let s = &mdp.states[mdp.start];
    assert!(!s.hit);
    assert_eq!(
        s.met.iter().filter(|m| **m).count(),
        1,
        "one cold mod fills one slot"
    );
}

#[test]
fn a_member_missing_from_the_data_is_left_out_and_said() {
    let mapped = planner()
        .map_target(&ring(&[], vec![group(1, &[FIRE, "+# to Nothing"])]), 0)
        .unwrap();
    assert_eq!(mapped.unmatched, ["+# to Nothing"]);
    assert_eq!(mapped.target.requirements.len(), 1);
    assert!(!mapped.target.requirements[0].is_broad());
}

#[test]
fn a_broader_target_is_never_more_expensive_than_a_narrower_one() {
    let p = planner();
    let narrow = best_cost(&p, &ring(&[LIFE, FIRE, COLD], vec![]));
    let two_of_three = best_cost(&p, &ring(&[LIFE], vec![group(2, &[FIRE, COLD, LIGHTNING])]));
    let two_of_four = best_cost(
        &p,
        &ring(&[LIFE], vec![group(2, &[FIRE, COLD, LIGHTNING, CHAOS])]),
    );
    println!("narrow {narrow:.3}, 2 of 3 {two_of_three:.3}, 2 of 4 {two_of_four:.3}");
    assert!(
        two_of_three <= narrow * (1.0 + 1e-9),
        "{two_of_three} > {narrow}"
    );
    assert!(
        two_of_four <= two_of_three * (1.0 + 1e-9),
        "{two_of_four} > {two_of_three}"
    );
    assert!(
        two_of_three < narrow,
        "a broader target should be cheaper here"
    );
}

#[test]
fn a_single_member_group_is_the_plain_requirement() {
    let p = planner();
    let plain = best_cost(&p, &ring(&[LIFE, FIRE], vec![]));
    let grouped = best_cost(&p, &ring(&[LIFE], vec![group(1, &[FIRE])]));
    assert!(
        (plain - grouped).abs() <= plain * 1e-6,
        "{plain} vs {grouped}"
    );
}

#[test]
fn a_mod_counts_for_one_slot_never_two() {
    // "fire" plus "one of fire or cold" needs two different mods, so it is the target
    // fire + cold: a mod can't be the fire and also the either-or.
    let p = planner();
    let narrow = best_cost(&p, &ring(&[FIRE, COLD], vec![]));
    let overlapping = best_cost(&p, &ring(&[FIRE], vec![group(1, &[FIRE, COLD])]));
    assert!(
        (narrow - overlapping).abs() <= narrow * 1e-6,
        "{narrow} vs {overlapping}"
    );
}

#[test]
fn the_hybrid_mod_fills_one_broadened_slot() {
    // `hybrid_res` has both groups (fire and cold): for "2 of fire or cold" it is one mod.
    let engine = Engine::from_json(&build(true)).unwrap();
    let alt = |g: &str| Alternative {
        group: g.into(),
        max_tier: None,
        stat: None,
        min_value: None,
    };
    let slot = Requirement::any_of(vec![alt("FireRes"), alt("ColdRes")], None).unwrap();
    let target = Target {
        base: "iron_ring".into(),
        requirements: vec![slot.clone(), slot],
    };
    let item = crafting::Item {
        base: "iron_ring".into(),
        item_level: 40,
        rarity: crafting::data::Rarity::Rare,
        mods: vec![crafting::ItemMod {
            id: "hybrid_res".into(),
            values: Vec::new(),
            fractured: false,
            desecrated: false,
        }],
    };
    let mdp = engine
        .mdp(&item, &target, &["chaos"], &NoPrices, 10_000)
        .unwrap();
    assert!(!mdp.states[mdp.start].hit, "one hybrid mod is one slot");
    assert_eq!(mdp.states[mdp.start].met.iter().filter(|m| **m).count(), 1);
}

struct NoPrices;

impl crafting::Prices for NoPrices {
    fn price(&self, _: &str) -> Option<f64> {
        Some(1.0)
    }
}

#[test]
fn old_targets_and_settings_still_load() {
    // A target saved before groups existed.
    let old = json!({
        "slot": null, "item_class": "Ring", "base_type": "Iron Ring", "min_item_level": 40,
        "stats": [{
            "template": FIRE, "min": null, "max_tier": null, "kind": "suffix", "weight": 1.0
        }],
        "notes": []
    });
    let t: CraftTarget = serde_json::from_value(old).unwrap();
    assert!(t.groups.is_empty());
    // And it saves without the field, so old readers still read it.
    assert!(serde_json::to_value(&t).unwrap().get("groups").is_none());
    // An engine requirement from before alternatives.
    let r: Requirement =
        serde_json::from_value(json!({"group": "FireRes", "max_tier": 2})).unwrap();
    assert!(!r.is_broad());
    assert!(serde_json::to_value(&r).unwrap().get("or").is_none());
    // A group without a count wants one.
    let g: CraftGroup = serde_json::from_value(json!({"members": []})).unwrap();
    assert_eq!(g.count, 1);
}

#[test]
fn presets_come_from_the_pool_tags() {
    let presets = planner().presets("Iron Ring", 82, &[]).unwrap();
    let members = |id: &str| -> Vec<&str> {
        presets
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.members.iter().map(String::as_str).collect())
            .unwrap_or_default()
    };
    let mut elemental = members("elemental_resistance");
    elemental.sort();
    assert_eq!(elemental, [COLD, FIRE, LIGHTNING]);
    let mut all = members("resistance");
    all.sort();
    assert_eq!(all, [CHAOS, COLD, FIRE, LIGHTNING]);
    // Nothing for a base whose pool has no such mods, and a preset needs two mods.
    assert!(members("attribute").is_empty());
    assert!(planner().presets("Nonexistent", 82, &[]).is_none());
}

#[test]
fn custom_validation_checks_groups() {
    use crafting::custom::CustomIssue;
    let p = planner();
    assert!(
        p.validate_custom(&ring(&[LIFE], vec![group(2, &[FIRE, COLD, LIGHTNING])]))
            .is_empty()
    );
    let issues = p.validate_custom(&ring(&[], vec![group(3, &[FIRE, COLD])]));
    assert!(
        issues.contains(&CustomIssue::GroupTooFew {
            count: 3,
            available: 2
        }),
        "{issues:?}"
    );
    let issues = p.validate_custom(&ring(&[], vec![group(1, &["+# to Nothing"])]));
    assert!(
        matches!(issues[0], CustomIssue::GroupTooFew { available: 0, .. }),
        "{issues:?}"
    );
    // Only groups: not "no stats".
    assert!(
        !p.validate_custom(&ring(&[], vec![group(1, &[FIRE, COLD])]))
            .contains(&CustomIssue::NoStats)
    );
}

// ---- real data (ignored; needs `cargo xtask crafting-data --id conquerors-of-wraeclast`) ----

mod real {
    use std::path::Path;
    use std::time::Instant;

    use super::*;
    use crafting::League;
    use domain::CraftPlans;

    struct Prices;

    impl Rates for Prices {
        fn league(&self) -> &str {
            "test"
        }
        fn base_unit(&self) -> &str {
            "Exalted Orb"
        }
        fn divine_price(&self) -> Option<f64> {
            Some(400.0)
        }
        fn value_of(&self, currency: &str) -> Option<f64> {
            Some(match currency {
                "Orb of Transmutation" => 0.05,
                "Greater Orb of Transmutation" => 0.5,
                "Orb of Augmentation" => 0.1,
                "Greater Orb of Augmentation" => 0.5,
                "Regal Orb" => 0.5,
                "Greater Regal Orb" => 2.0,
                "Exalted Orb" => 1.0,
                "Greater Exalted Orb" => 8.0,
                "Orb of Alchemy" => 0.3,
                "Chaos Orb" => 3.0,
                "Greater Chaos Orb" => 10.0,
                "Orb of Annulment" => 5.0,
                "Divine Orb" => 400.0,
                "Omen of Sinistral Exaltation" | "Omen of Dextral Exaltation" => 12.0,
                "Omen of Whittling" => 30.0,
                "Omen of Light" => 30.0,
                "Omen of Sinistral Erasure" | "Omen of Dextral Erasure" => 8.0,
                _ if currency.contains("Essence") => 1.5,
                _ if currency.contains("Jawbone") || currency.contains("Collarbone") => 2.0,
                _ => return None,
            })
        }
    }

    fn planner() -> Option<EnginePlanner> {
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/conquerors-of-wraeclast");
        folder
            .join("mods.json")
            .is_file()
            .then(|| EnginePlanner::from_league(&League::load(&folder).unwrap()).unwrap())
    }

    fn run(p: &EnginePlanner, label: &str, t: &CraftTarget) -> Option<CraftPlans> {
        let request = CraftRequest {
            top: 30,
            time_budget_ms: Some(20_000),
            ..CraftRequest::default()
        };
        let started = Instant::now();
        let plans = match p.plans(t, &Prices, Some(1.0), &request) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{label}: {e}");
                return None;
            }
        };
        let policy = plans
            .options
            .iter()
            .filter(|o| o.policy)
            .filter_map(|o| o.plan.expected_cost);
        let policy = policy.fold(f64::INFINITY, f64::min);
        let any = plans
            .options
            .iter()
            .filter_map(|o| o.plan.expected_cost)
            .fold(f64::INFINITY, f64::min);
        eprintln!(
            "{label}: best policy mean {policy:.0} ex, best plan mean {any:.0} ex, took {:?}, timed out {}",
            started.elapsed(),
            plans.timed_out
        );
        Some(plans)
    }

    fn members(p: &EnginePlanner, base: &str, level: u32, preset: &str) -> Vec<StatTarget> {
        p.presets(base, level, &[])
            .unwrap()
            .into_iter()
            .find(|x| x.id == preset)
            .unwrap_or_else(|| panic!("no preset {preset}"))
            .members
            .iter()
            .map(|t| stat(t))
            .collect()
    }

    fn group_of(p: &EnginePlanner, base: &str, level: u32, preset: &str, count: u32) -> CraftGroup {
        CraftGroup {
            count,
            members: members(p, base, level, preset),
            preset: Some(preset.into()),
            label: None,
        }
    }

    #[test]
    #[ignore = "needs the real league data; prints the cost before and after broadening"]
    fn ring_before_and_after_broadening() {
        let Some(p) = planner() else {
            eprintln!("skipped: no data/conquerors-of-wraeclast/");
            return;
        };
        // The player's example: 2 of any elemental resistance instead of fire + cold.
        let ring = |stats: Vec<StatTarget>, groups: Vec<CraftGroup>| CraftTarget {
            slot: None,
            item_class: Some("Rings".into()),
            base_type: Some("Sapphire Ring".into()),
            min_item_level: Some(82),
            stats,
            groups,
            notes: Vec::new(),
            effects: Vec::new(),
        };
        let life = StatTarget {
            max_tier: Some(2),
            ..stat("+# to maximum Life")
        };
        let fire = StatTarget {
            max_tier: Some(2),
            ..stat("+#% to Fire Resistance")
        };
        let cold = StatTarget {
            max_tier: Some(2),
            ..stat("+#% to Cold Resistance")
        };
        run(
            &p,
            "ring life + fire + cold",
            &ring(vec![life.clone(), fire, cold], vec![]),
        );
        let mut g = group_of(&p, "Sapphire Ring", 82, "elemental_resistance", 2);
        for m in &mut g.members {
            m.max_tier = Some(2);
        }
        run(
            &p,
            "ring life + 2 of any elemental resistance",
            &ring(vec![life], vec![g]),
        );
    }
}
