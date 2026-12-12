//! Targets from a real item (issue: Denilson's Onslaught Core crossbow): the item's own
//! level, rolled values mapped to tiers (never exact values), fractured and desecrated mods
//! planned from a fractured base and with bones, crafted/rune/implicit lines and corruption
//! left out, and a cost that stays sane.
//!
//! The synthetic test always runs (made-up data in `fixtures/synthetic_ops.json`). The real
//! one needs the league data, which is never committed: `data/conquerors-of-wraeclast/` (from `cargo
//! xtask crafting-data`) or a published data folder in `EXILED_CRAFTING_DATA` (the
//! `index.json` layout of `updates/crafting-data/`); without either it says it was skipped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crafting::data::{Dataset, Effect, ModKind};
use crafting::remote::Bundle;
use crafting::{Engine, EnginePlanner, League};
use domain::{CraftPlanner, CraftPlans, CraftRequest, CraftTarget, Rates, StatOrigin};

struct TestRates(BTreeMap<&'static str, f64>);

impl Rates for TestRates {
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
        self.0.get(currency).copied()
    }
}

/// Made-up prices in exalts, omens and bones included.
fn rates() -> TestRates {
    TestRates(BTreeMap::from([
        ("Orb of Transmutation", 0.05),
        ("Greater Orb of Transmutation", 0.5),
        ("Perfect Orb of Transmutation", 5.0),
        ("Orb of Augmentation", 0.1),
        ("Greater Orb of Augmentation", 0.5),
        ("Perfect Orb of Augmentation", 5.0),
        ("Regal Orb", 0.5),
        ("Greater Regal Orb", 2.0),
        ("Perfect Regal Orb", 20.0),
        ("Exalted Orb", 1.0),
        ("Greater Exalted Orb", 8.0),
        ("Perfect Exalted Orb", 80.0),
        ("Orb of Alchemy", 0.3),
        ("Chaos Orb", 3.0),
        ("Greater Chaos Orb", 10.0),
        ("Perfect Chaos Orb", 60.0),
        ("Orb of Annulment", 5.0),
        ("Divine Orb", 400.0),
        ("Lesser Essence of Battle", 0.3),
        ("Lesser Essence of Ice", 0.3),
        ("Lesser Essence of Seeking", 0.3),
        ("Lesser Essence of Flames", 0.3),
        ("Lesser Essence of Electricity", 0.3),
        ("Lesser Essence of Abrasion", 0.3),
        ("Lesser Essence of Haste", 0.3),
        ("Essence of Battle", 1.5),
        ("Essence of Ice", 1.5),
        ("Essence of Seeking", 1.5),
        ("Essence of Flames", 1.5),
        ("Essence of Electricity", 1.5),
        ("Essence of Abrasion", 1.5),
        ("Essence of Haste", 1.5),
        ("Greater Essence of Battle", 6.0),
        ("Greater Essence of Ice", 6.0),
        ("Greater Essence of Seeking", 6.0),
        ("Greater Essence of Flames", 6.0),
        ("Greater Essence of Electricity", 6.0),
        ("Greater Essence of Abrasion", 6.0),
        ("Greater Essence of Haste", 6.0),
        ("Perfect Essence of Battle", 60.0),
        ("Perfect Essence of Ice", 60.0),
        ("Perfect Essence of Seeking", 60.0),
        ("Perfect Essence of Flames", 60.0),
        ("Perfect Essence of Electricity", 60.0),
        ("Perfect Essence of Abrasion", 60.0),
        ("Perfect Essence of Haste", 60.0),
        ("Fracturing Orb", 150.0),
        ("Hinekora's Lock", 4000.0),
        ("Omen of Sinistral Exaltation", 30.0),
        ("Omen of Dextral Exaltation", 30.0),
        ("Omen of Greater Exaltation", 80.0),
        ("Omen of Sinistral Coronation", 5.0),
        ("Omen of Dextral Coronation", 5.0),
        ("Omen of Whittling", 60.0),
        ("Omen of Sinistral Erasure", 10.0),
        ("Omen of Dextral Erasure", 10.0),
        ("Omen of Sinistral Annulment", 20.0),
        ("Omen of Dextral Annulment", 20.0),
        ("Omen of Light", 15.0),
        ("Omen of Sinistral Necromancy", 20.0),
        ("Omen of Dextral Necromancy", 20.0),
        ("Omen of Abyssal Echoes", 30.0),
        ("Gnawed Jawbone", 0.5),
        ("Preserved Jawbone", 2.0),
        ("Ancient Jawbone", 8.0),
        ("Gnawed Collarbone", 0.5),
        ("Preserved Collarbone", 2.0),
        ("Ancient Collarbone", 8.0),
    ]))
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn target(fixture: &Path) -> CraftTarget {
    let item = item_parser::parse(&text(fixture)).unwrap();
    CraftTarget::from_item(&item).expect("a rare is crafted")
}

/// What every plan for a target taken from an item must hold.
fn assert_realistic(plans: &CraftPlans, item_level: u32, stats: usize) {
    assert_eq!(plans.target.min_item_level, Some(item_level));
    assert_eq!(plans.target.stats.len(), stats, "{:?}", plans.target.stats);
    for s in &plans.target.stats {
        // A line only an essence gives has no tier: the essence gives its one mod.
        let essence_only = s.origin == StatOrigin::Crafted && s.max_tier.is_none();
        assert!(
            (s.max_tier.is_some() || essence_only) && s.min.is_none(),
            "{} is not a tier target: {s:?}",
            s.template
        );
    }
    let ids: Vec<&str> = plans.options.iter().map(|o| o.id.as_str()).collect();
    assert!(
        ids.iter().any(|id| id.starts_with("fractured_")),
        "no plan starts from the fractured base: {ids:?} (skipped: {:?})",
        plans.skipped
    );
    assert!(
        plans.options.iter().any(|o| o.id.contains("desecrate")
            && o.plan
                .steps
                .iter()
                .any(|s| s.contains("bone") || s.contains("Collarbone") || s.contains("Jawbone"))),
        "no plan desecrates: {ids:?} (skipped: {:?})",
        plans.skipped
    );
    for o in &plans.options {
        for step in &o.plan.steps {
            assert!(
                !step.contains("(at least"),
                "exact-value target in {}: {step}",
                o.id
            );
        }
    }
    assert_ne!(
        ids.first().copied(),
        Some("transmute_regal_exalt"),
        "the plain template must not win when better routes exist"
    );
}

#[test]
fn synthetic_ring_from_an_item_plans_tiers_fractured_base_and_desecration() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut data: Dataset =
        serde_json::from_str(&text(&fixtures.join("synthetic_ops.json"))).unwrap();
    // As the real league's bones: desecration reveals regular mods too.
    for m in &mut data.methods {
        for e in &mut m.effects {
            if let Effect::AddRandom {
                pool: ModKind::Desecrated,
                with_regular,
                ..
            } = e
            {
                *with_regular = true;
            }
        }
    }
    let planner = EnginePlanner::new(Engine::new(data).unwrap(), "synthetic ops");
    let target = target(&fixtures.join("synthetic_ring_fractured_desecrated.txt"));
    assert_eq!(target.min_item_level, Some(75));
    assert!(target.notes.iter().any(|n| n.contains("corrupted")));
    let origin = |t: &str| {
        target
            .stats
            .iter()
            .find(|s| s.template == t)
            .map(|s| s.origin)
    };
    assert_eq!(origin("+# to maximum Life"), Some(StatOrigin::Fractured));
    assert_eq!(
        origin("+#% to Cold Resistance"),
        Some(StatOrigin::Desecrated)
    );
    // Marked crafted, but a mod that rolls: planned as that mod, with a note.
    assert_eq!(
        origin("+#% to Lightning Resistance"),
        Some(StatOrigin::Crafted)
    );

    let request = CraftRequest {
        top: 30,
        time_budget_ms: Some(10_000),
        ..CraftRequest::default()
    };
    let plans = planner
        .plans(&target, &rates(), Some(1.0), &request)
        .unwrap();
    assert_realistic(&plans, 75, 5);
    assert!(
        plans
            .target
            .notes
            .iter()
            .any(|n| n.contains("Lightning Resistance") && n.contains("marked crafted")),
        "{:?}",
        plans.target.notes
    );
    let tier = |t: &str| {
        plans
            .target
            .stats
            .iter()
            .find(|s| s.template == t)
            .and_then(|s| s.max_tier)
    };
    // 25 life is in the 20-29 tier (T1 of 2); 15% fire in the only fire tier that rolls
    // on this base (the essence's 21-25 doesn't), so T1 too.
    assert_eq!(tier("+# to maximum Life"), Some(1));
    assert_eq!(tier("+#% to Fire Resistance"), Some(1));
    let best = plans.best().and_then(|p| p.expected_cost).unwrap();
    assert!(best.is_finite() && best < 1_000.0, "best plan costs {best}");
    // The MDP also plans from the fractured base, priced at what the player said.
    let priced = CraftRequest {
        fractured_base_price: Some(5.0),
        ..request.clone()
    };
    let plans = planner
        .plans(&target, &rates(), Some(1.0), &priced)
        .unwrap();
    let policy = plans
        .options
        .iter()
        .find(|o| o.id == "policy_fractured")
        .unwrap_or_else(|| panic!("no policy from the fractured base: {:?}", plans.skipped));
    assert!(policy.policy && policy.plan.expected_cost.is_some_and(|c| c >= 5.0));
    assert!(
        policy.plan.unpriced.is_empty(),
        "{:?}",
        policy.plan.unpriced
    );

    // A tolerance accepts tiers below the rolled one.
    let loose = CraftRequest {
        tier_tolerance: 1,
        top: 1,
        ..request.clone()
    };
    let plans = planner.plans(&target, &rates(), Some(1.0), &loose).unwrap();
    let life = plans
        .target
        .stats
        .iter()
        .find(|s| s.template == "+# to maximum Life")
        .unwrap();
    assert_eq!(life.max_tier, Some(2));
}

/// The real league: `data/conquerors-of-wraeclast/` or a published folder in `EXILED_CRAFTING_DATA`.
fn real_league() -> Option<League> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/conquerors-of-wraeclast");
    if folder.join("mods.json").is_file() {
        return Some(League::load(&folder).unwrap());
    }
    let dir = PathBuf::from(std::env::var_os("EXILED_CRAFTING_DATA")?);
    let index: serde_json::Value = serde_json::from_str(&text(&dir.join("index.json"))).ok()?;
    let entry = index["leagues"]
        .as_array()?
        .iter()
        .find(|l| l["id"] == "conquerors-of-wraeclast")?;
    let bytes = std::fs::read(dir.join(entry["path"].as_str()?)).ok()?;
    Some(Bundle::parse(&bytes).unwrap().league().unwrap())
}

#[test]
fn real_crossbow_from_the_item_is_planned_realistically() {
    let Some(league) = real_league() else {
        eprintln!(
            "skipped: no real league data (data/conquerors-of-wraeclast/ or EXILED_CRAFTING_DATA)"
        );
        return;
    };
    let has_essences = league
        .dataset
        .methods
        .iter()
        .any(|m| m.id.starts_with("currencyperfectessence"));
    let planner = EnginePlanner::from_league(&league).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../item_parser/tests/fixtures/rare_crossbow_fractured_corrupted_simple.txt");
    let target = target(&fixture);
    let request = CraftRequest {
        // A budget the search needs about a third of on an idle machine, so load can
        // not cut the fractured templates off (the budget is wall-clock).
        top: 30,
        time_budget_ms: Some(180_000),
        ..CraftRequest::default()
    };
    let plans = planner
        .plans(&target, &rates(), Some(1.0), &request)
        .unwrap();
    for o in &plans.options {
        eprintln!(
            "{:<55} mean {:>14.0} p50 {:?} p90 {:?}",
            o.id,
            o.plan.expected_cost.unwrap_or(f64::NAN),
            o.plan.p50,
            o.plan.p90
        );
    }
    // 5 rolled lines and the Onslaught line marked crafted (with real essences, the Perfect
    // Essence of Haste's mod); the runes and the implicit are left out.
    let onslaught = "#% chance to gain Onslaught on Killing Hits with this Weapon";
    let stats = if has_essences { 6 } else { 5 };
    assert_realistic(&plans, 86, stats);
    assert!(
        plans
            .target
            .stats
            .iter()
            .filter(|s| s.template != onslaught)
            .all(|s| s.max_tier == Some(1))
    );
    if has_essences {
        let notes = plans.target.notes.join(" ");
        assert!(
            notes.contains("Perfect Essence of Haste") && notes.contains("marked crafted"),
            "{notes}"
        );
        // The plans get it through that essence.
        let uses = |o: &domain::CraftPlanOption| {
            o.plan
                .steps
                .iter()
                .any(|s| s.contains("Perfect Essence of Haste"))
        };
        assert!(
            plans.options.iter().any(uses),
            "no plan uses the Perfect Essence of Haste: {:?}",
            plans.options.iter().map(|o| &o.id).collect::<Vec<_>>()
        );
    } else {
        assert!(
            plans
                .target
                .notes
                .iter()
                .any(|n| n.contains("Crafted mod left out"))
        );
    }
    // The plain template priced this at ~3.9e9 exalts (~10 million divines); a sane plan
    // stays under the 10,000 divine "not realistic" cap.
    let best = plans.best().and_then(|p| p.expected_cost).unwrap();
    assert!(best < 10_000.0 * 400.0, "best plan costs {best} exalts");
    // With the essences of the game tables (`--essences fetch`), essence plans compete:
    // ranked, or (a debug build's slower search) left for lack of time, never refused.
    if has_essences {
        let ranked = plans.options.iter().any(|o| o.id.contains("essence"));
        let refused: Vec<_> = plans
            .skipped
            .iter()
            .filter(|s| s.id.contains("essence") && s.reason.contains("no price"))
            .collect();
        let reached = plans
            .skipped
            .iter()
            .any(|s| s.id.contains("essence") && s.reason == "time budget ran out");
        assert!(ranked || reached, "no essence plan considered");
        assert!(refused.is_empty(), "essences refused: {refused:?}");
    }
}

/// `omens.json` reaches the engine as omen pairs; an omen for a currency the league lacks
/// is refused.
#[test]
fn omens_file_loads_and_rejects_unknown_currencies() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/synthetic");
    let read = |name: &str| text(&dir.join(name));
    let (manifest, bases, mods, pools, rules, currencies) = (
        read("manifest.json"),
        read("bases.json"),
        read("mods.json"),
        read("pools.json"),
        read("rules.json"),
        read("currencies.json"),
    );
    let essences = std::fs::read_to_string(dir.join("essences.json")).ok();
    let load = |omens: &str| {
        League::from_files(&crafting::loader::LeagueFiles {
            manifest: &manifest,
            bases: &bases,
            mods: &mods,
            pools: &pools,
            rules: &rules,
            currencies: &currencies,
            essences: essences.as_deref(),
            omens: Some(omens),
        })
    };
    let ok = r#"{"source": "test", "omens": [{"id": "sinistral_exaltation",
        "name": "Omen of Sinistral Exaltation", "applies_to": ["exalt"],
        "modifiers": [{"op": "only_affix", "on": "add", "affix": "prefix"}]}]}"#;
    let league = load(ok).unwrap();
    let engine = Engine::new(league.dataset).unwrap();
    assert_eq!(engine.omen_variants("exalt").len(), 1);

    let unknown = ok.replace(r#"["exalt"]"#, r#"["no_such_orb"]"#);
    let e = load(&unknown).unwrap_err();
    assert_eq!(e.file, "omens.json");
    assert!(e.message.contains("no_such_orb"), "{e}");
    assert!(load(r#"{"source": "test", "omens": [{"id": 1}]}"#).is_err());
}

/// The best policy of the real crossbow: a flow of its most common route, the spread of its
/// cost and the planner's time (needs the real league data, else skipped).
#[test]
fn real_crossbow_policy_has_a_flow_and_a_spread_within_the_budget() {
    let Some(league) = real_league() else {
        eprintln!(
            "skipped: no real league data (data/conquerors-of-wraeclast/ or EXILED_CRAFTING_DATA)"
        );
        return;
    };
    let planner = EnginePlanner::from_league(&league).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../item_parser/tests/fixtures/rare_crossbow_fractured_corrupted_simple.txt");
    let target = target(&fixture);
    let request = CraftRequest {
        top: 30,
        time_budget_ms: Some(20_000),
        ..CraftRequest::default()
    };
    let started = std::time::Instant::now();
    let plans = planner
        .plans(&target, &rates(), Some(1.0), &request)
        .unwrap();
    let took = started.elapsed();
    eprintln!("planner took {took:?}, timed out {}", plans.timed_out);
    assert!(took < std::time::Duration::from_secs(21), "{took:?}");
    for o in plans.options.iter().filter(|o| o.policy) {
        let p = &o.plan;
        eprintln!(
            "{}: mean {:?} p10 {:?} p50 {:?} p90 {:?} chance {:?} approx {} flow {} steps",
            o.id,
            p.expected_cost,
            p.p10,
            p.p50,
            p.p90,
            p.success_chance,
            p.flow_approximate,
            p.flow.len()
        );
        assert!(p.p50.is_some() && p.p90.is_some(), "{} has no spread", o.id);
        eprintln!("attempts per craft {:?}", p.expected_attempts);
        assert_eq!(p.cost_quantiles.len(), 19);
        assert!(!p.flow.is_empty());
        for s in &p.flow {
            eprintln!(
                "  {}{:<2} {:?} {:?} {:?} reach {:?} chance {:?} uses {:?} cost {:?}",
                "  ".repeat(s.depth as usize),
                s.id,
                s.kind,
                s.outcome,
                s.method,
                s.reach,
                s.branch_chance,
                s.uses,
                s.cost
            );
        }
    }
}

/// Broadening the real crossbow's target (change `craft-flexible-targets`): the added
/// physical damage replaced by "any flat damage" (physical or an element) can only make the
/// best policy cheaper, within the same time budget. Prints both costs.
#[test]
fn real_crossbow_broadened_target_is_never_more_expensive() {
    let Some(league) = real_league() else {
        eprintln!(
            "skipped: no real league data (data/conquerors-of-wraeclast/ or EXILED_CRAFTING_DATA)"
        );
        return;
    };
    let planner = EnginePlanner::from_league(&league).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../item_parser/tests/fixtures/rare_crossbow_fractured_corrupted_simple.txt");
    let narrow = target(&fixture);
    let request = CraftRequest {
        top: 30,
        time_budget_ms: Some(20_000),
        ..CraftRequest::default()
    };
    let policy_mean = |t: &CraftTarget| -> (f64, std::time::Duration) {
        let started = std::time::Instant::now();
        let plans = planner.plans(t, &rates(), Some(1.0), &request).unwrap();
        let best = plans
            .options
            .iter()
            .filter(|o| o.policy)
            .filter_map(|o| o.plan.expected_cost)
            .fold(f64::INFINITY, f64::min);
        (best, started.elapsed())
    };
    let (before, took_before) = policy_mean(&narrow);

    let phys = "Adds # to # Physical Damage";
    let mut broad = narrow.clone();
    broad.stats.retain(|s| s.template != phys);
    let members = planner
        .presets("Gemini Crossbow", 86, &[])
        .unwrap()
        .into_iter()
        .find(|p| p.id == "flat_damage")
        .expect("flat damage preset")
        .members;
    assert!(
        members.iter().any(|m| m == phys) && members.len() >= 3,
        "{members:?}"
    );
    let template = narrow.stats.iter().find(|s| s.template == phys).unwrap();
    broad.groups.push(domain::CraftGroup {
        count: 1,
        members: members
            .iter()
            .map(|m| domain::StatTarget {
                template: m.clone(),
                ..template.clone()
            })
            .collect(),
        preset: Some("flat_damage".into()),
        label: None,
    });
    let (after, took_after) = policy_mean(&broad);
    eprintln!(
        "crossbow best policy mean: {before:.0} ex ({took_before:?}) narrow, {after:.0} ex ({took_after:?}) with added physical broadened to any flat damage"
    );
    assert!(
        took_after < std::time::Duration::from_secs(21),
        "{took_after:?}"
    );
    assert!(after <= before, "{after} > {before}");
}
