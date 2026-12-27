//! The strategy library and the optimizer on the SYNTHETIC `tests/fixtures/synthetic_ops.json`
//! (made-up numbers).

use std::collections::HashMap;
use std::time::Duration;

use crafting::strategies::candidates;
use crafting::{Engine, Item, ItemMod, OptimizeRequest, PartialBase, Rarity, Requirement, Target};

fn engine() -> Engine {
    Engine::from_json(include_str!("fixtures/synthetic_ops.json")).expect("synthetic data is valid")
}

fn prices() -> HashMap<String, f64> {
    let mut p: HashMap<String, f64> = [
        ("Orb of Transmutation", 1.0),
        ("Orb of Augmentation", 1.0),
        ("Regal Orb", 3.0),
        ("Exalted Orb", 8.0),
        ("Greater Exalted Orb", 30.0),
        ("Orb of Alchemy", 2.0),
        ("Chaos Orb", 4.0),
        ("Orb of Annulment", 10.0),
        ("Divine Orb", 50.0),
        ("Essence of Flames", 5.0),
        ("Perfect Essence of Flames", 40.0),
        ("Frost Alloy", 20.0),
        ("Mind Alloy", 20.0),
        ("Fracturing Orb", 60.0),
        ("Hinekora's Lock", 80.0),
        ("Gnawed Collarbone", 6.0),
        ("Ancient Collarbone", 25.0),
        ("Preserved Jawbone", 6.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    for omen in engine().data().omens.iter() {
        p.insert(omen.name.clone(), 5.0);
    }
    p
}

fn target() -> Target {
    Target {
        base: "iron_ring".into(),
        requirements: vec![
            Requirement::group("Life").max_tier(1),
            Requirement::group("FireRes"),
        ],
    }
}

fn request() -> OptimizeRequest {
    let mut r = OptimizeRequest::new(target(), 50, 2.0);
    r.top = 100;
    r.time_budget = Some(Duration::from_secs(60));
    r
}

#[test]
fn the_library_builds_every_template_the_data_allows() {
    let e = engine();
    let (cands, skipped) = candidates(&e, &target(), 50, 2.0, &[]).unwrap();
    let ids: Vec<&str> = cands.iter().map(|c| c.id.as_str()).collect();
    for want in [
        "transmute_regal_exalt",
        "transmute_regal_exalt_omens",
        "essence_spam:essence_fire",
        "essence_exalt_omens:essence_fire",
        "two_stage_essence:essence_fire",
        "alchemy_annul_exalt",
        "chaos_spam",
        "chaos_whittling",
        "chaos_erasure",
        "perfect_essence_into_rare:perfect_essence_fire",
        "omen_annul_reexalt",
        "high_tier_exalt:greater_exalt",
        "fracture_then_build:fracturing",
        "hinekora_slams:hinekora",
    ] {
        assert!(ids.contains(&want), "missing {want} in {ids:?}");
    }
    // No desecrated target mod: no desecration plan.
    assert!(!ids.iter().any(|i| i.starts_with("desecration_finish")));
    assert!(skipped.is_empty(), "{skipped:?}");
    // Every guide renders, and its codes say exactly its English lines; every name too.
    let catalog = domain::catalog::english();
    for c in &cands {
        let g = e.guide(&c.strategy, &target(), &c.start).unwrap();
        assert!(g.contains("1."), "{}", c.id);
        let name = crafting::texts::coded("name", &c.name);
        assert_ne!(name.code, "plain", "{}", c.name);
        let texts = e
            .guide_texts(&c.strategy, name, &target(), &c.start)
            .unwrap();
        let lines: Vec<&str> = g.lines().filter(|l| !l.trim().is_empty()).collect();
        let rendered: Vec<String> = texts
            .iter()
            .map(|t| domain::catalog::render(t, &catalog).expect("known code"))
            .collect();
        assert_eq!(rendered, lines, "{}", c.id);
        for note in &c.notes {
            assert_ne!(crafting::texts::coded("note", note).code, "plain", "{note}");
        }
    }
}

#[test]
fn desecration_plans_when_the_target_has_a_desecrated_mod() {
    let e = engine();
    let t = Target {
        base: "iron_ring".into(),
        requirements: vec![Requirement::group("Life"), Requirement::group("Ward")],
    };
    let (cands, _) = candidates(&e, &t, 50, 2.0, &[]).unwrap();
    let ids: Vec<&str> = cands.iter().map(|c| c.id.as_str()).collect();
    for want in [
        "desecration_finish:gnawed_collarbone",
        "desecration_finish:gnawed_collarbone+liege",
        "desecration_finish:gnawed_collarbone+abyssal_echoes",
        "desecration_finish:ancient_collarbone",
    ] {
        assert!(ids.contains(&want), "missing {want} in {ids:?}");
    }
    let mut req = OptimizeRequest::new(t, 50, 2.0);
    req.top = 100;
    req.time_budget = Some(Duration::from_secs(60));
    req.policy = false;
    let out = e.optimize(&req, &prices()).unwrap();
    // The Liege guarantees an Amanamu (ward) mod: its plan beats the plain bone.
    let cost = |id: &str| {
        out.ranked
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| r.expected_cost)
            .unwrap_or_else(|| panic!("{id} not ranked: {:?}", out.skipped))
    };
    assert!(
        cost("desecration_finish:gnawed_collarbone+liege")
            < cost("desecration_finish:gnawed_collarbone")
    );
    // The jawbone is for weapons: priced to zero hits, so skipped.
    assert!(
        out.skipped
            .iter()
            .any(|s| s.id == "desecration_finish:preserved_jawbone")
    );
}

#[test]
fn optimizer_ranks_and_the_policy_is_never_worse() {
    let e = engine();
    let out = e.optimize(&request(), &prices()).unwrap();
    assert!(!out.timed_out);
    assert!(out.ranked.len() > 5, "{:?}", out.skipped);
    for w in out.ranked.windows(2) {
        assert!(w[0].expected_cost.unwrap() <= w[1].expected_cost.unwrap());
    }
    let policy = out
        .ranked
        .iter()
        .find(|r| r.policy)
        .unwrap_or_else(|| panic!("no policy: {:?}", out.skipped));
    let best = policy.expected_cost.unwrap();
    // Every template from a normal base, Hinekora's aside, is one of the policies the solver
    // considers.
    for r in out
        .ranked
        .iter()
        .filter(|r| !r.policy && !r.id.starts_with("hinekora"))
    {
        if r.exact {
            assert!(
                best <= r.expected_cost.unwrap() * (1.0 + 1e-6),
                "policy {best} vs {} {}",
                r.id,
                r.expected_cost.unwrap()
            );
        }
    }
    assert!(policy.guide.contains("If the item is"));
    // Deterministic.
    let again = e.optimize(&request(), &prices()).unwrap();
    assert_eq!(out, again);
}

#[test]
fn budget_and_risk_are_reported() {
    let e = engine();
    let mut req = request();
    req.budget = Some(60.0);
    let out = e.optimize(&req, &prices()).unwrap();
    for r in &out.ranked {
        let p = r.p_within_budget.unwrap();
        assert!((0.0..=1.0).contains(&p), "{}", r.id);
        if !r.policy {
            assert!(r.p50_cost.is_some(), "{}", r.id);
        }
    }
}

#[test]
fn only_available_currencies_are_used() {
    let e = engine();
    let mut req = request();
    req.policy = false;
    req.available = Some(
        [
            "Orb of Transmutation",
            "Orb of Augmentation",
            "Regal Orb",
            "Exalted Orb",
            "Orb of Alchemy",
            "Chaos Orb",
        ]
        .map(String::from)
        .to_vec(),
    );
    let out = e.optimize(&req, &prices()).unwrap();
    let ids: Vec<&str> = out.ranked.iter().map(|r| r.id.as_str()).collect();
    assert!(ids.contains(&"transmute_regal_exalt"));
    assert!(ids.contains(&"chaos_spam"));
    assert!(
        !ids.iter()
            .any(|i| i.contains("omens") || i.contains("essence"))
    );
    assert!(
        out.skipped
            .iter()
            .any(|s| s.id == "chaos_whittling" && s.reason.contains("not available"))
    );
}

#[test]
fn a_partial_base_is_priced_with_its_price() {
    let e = engine();
    let mut req = request();
    req.policy = false;
    let item = Item {
        base: "iron_ring".into(),
        item_level: 50,
        rarity: Rarity::Rare,
        mods: vec![ItemMod {
            id: "life_t1".into(),
            values: vec![],
            fractured: false,
            desecrated: false,
        }],
    };
    req.partial_bases = vec![PartialBase {
        item,
        price: 15.0,
        label: Some("listing #1".into()),
    }];
    let out = e.optimize(&req, &prices()).unwrap();
    let r = out.ranked.iter().find(|r| r.id == "buy_partial:0").unwrap();
    // At least the price of one listing.
    assert!(r.expected_cost.unwrap() >= 15.0);
    assert!(r.guide.contains("listing #1"));
}

#[test]
fn impossible_targets_and_time_budgets() {
    let e = engine();
    let t = Target {
        base: "iron_ring".into(),
        requirements: ["Life", "Mana", "Armour", "Regen"]
            .map(Requirement::group)
            .to_vec(),
    };
    let out = e
        .optimize(&OptimizeRequest::new(t, 50, 1.0), &prices())
        .unwrap();
    assert!(out.ranked.is_empty());
    assert!(out.skipped[0].reason.contains("4 prefixes"));

    let mut req = request();
    req.time_budget = Some(Duration::ZERO);
    let out = e.optimize(&req, &prices()).unwrap();
    assert!(out.timed_out);
    assert!(out.ranked.is_empty());
    assert!(
        out.skipped
            .iter()
            .any(|s| s.reason == "time budget ran out")
    );
}

/// A budget that runs out part-way (upgrades give each slot 1.5 s) keeps what was priced: every
/// ranked plan has the same figures as with all the time, every other candidate is listed as
/// skipped (none silently dropped), and `timed_out` says the search stopped early.
#[test]
fn a_short_budget_keeps_the_plans_priced_so_far() {
    let e = engine();
    let full = e.optimize(&request(), &prices()).unwrap();
    assert!(!full.timed_out);
    for ms in [1, 5, 20, 80] {
        let mut req = request();
        req.time_budget = Some(Duration::from_millis(ms));
        let out = e.optimize(&req, &prices()).unwrap();
        let ran_out = out
            .skipped
            .iter()
            .any(|s| s.reason == "time budget ran out");
        assert_eq!(out.timed_out, ran_out, "{ms} ms");
        for r in &out.ranked {
            let cost = r.expected_cost.expect("a ranked plan has a cost");
            assert!(cost.is_finite() && cost > 0.0, "{ms} ms: {}", r.id);
            if r.exact {
                let same = full
                    .ranked
                    .iter()
                    .find(|f| f.id == r.id)
                    .expect("ranked with all the time");
                assert_eq!(same.expected_cost, r.expected_cost, "{ms} ms: {}", r.id);
            }
        }
        assert!(
            out.ranked
                .windows(2)
                .all(|w| w[0].expected_cost.unwrap() <= w[1].expected_cost.unwrap()),
            "{ms} ms: cheapest first"
        );
        let seen = out.ranked.len() + out.skipped.len();
        assert!(
            seen >= full.ranked.len(),
            "{ms} ms: {seen} of {} candidates accounted for",
            full.ranked.len()
        );
    }
}

#[test]
fn the_policy_falls_back_to_lumped_states() {
    let e = engine();
    let mut req = request();
    // Too few states for concrete items (several thousand here), enough for lumped ones.
    req.policy_max_states = 1_500;
    let out = e.optimize(&req, &prices()).unwrap();
    let policy = out
        .ranked
        .iter()
        .find(|r| r.policy)
        .unwrap_or_else(|| panic!("no policy: {:?}", out.skipped));
    assert!(policy.notes[0].contains("lumped"), "{:?}", policy.notes);
    assert!(policy.guide.contains("target mods"));
    let sol = out.policy.unwrap();
    assert!(sol.states <= 1_500);
}

#[test]
fn tiers_are_read_per_base() {
    let e = engine();
    // `fire` is tier 2 in the data but the best fire mod that rolls on a ring: tier 1 there.
    assert_eq!(e.tier("iron_ring", "fire").unwrap(), 1);
    let t = Target {
        base: "iron_ring".into(),
        requirements: vec![Requirement::group("FireRes").max_tier(1)],
    };
    let mut req = OptimizeRequest::new(t, 50, 2.0);
    req.top = 100;
    req.policy = false;
    req.time_budget = Some(Duration::from_secs(60));
    let out = e.optimize(&req, &prices()).unwrap();
    assert!(
        out.ranked.iter().any(|r| r.id == "transmute_regal_exalt"),
        "{:?}",
        out.skipped
    );
}

#[test]
fn salvage_and_prices_are_validated() {
    let e = engine();
    for (salvage, base) in [
        (3.0, 2.0),
        (-1.0, 2.0),
        (f64::NAN, 2.0),
        (0.0, f64::INFINITY),
    ] {
        let mut req = OptimizeRequest::new(target(), 50, base);
        req.salvage = salvage;
        assert!(
            matches!(
                e.optimize(&req, &prices()),
                Err(crafting::Error::InvalidStrategy(_))
            ),
            "salvage {salvage}, base {base}"
        );
    }
    // Selling a failed item at the base's full price is allowed and never earns money.
    let mut req = request();
    req.salvage = 2.0;
    let out = e.optimize(&req, &prices()).unwrap();
    let policy = out.ranked.iter().find(|r| r.policy).unwrap();
    assert!(policy.expected_cost.unwrap() > 0.0);
}

/// Paths in `text` where a part fell back to `plain` (only a mod's own text is data).
fn plain_parts(text: &domain::Text, path: &str, out: &mut Vec<String>) {
    if text.code == "plain" {
        out.push(format!("{path}: {:?}", text.params.get("text")));
        return;
    }
    for (name, part) in &text.nested {
        if name == "mod" && part.code == "plain" {
            continue;
        }
        plain_parts(part, &format!("{path}.{name}"), out);
    }
    for (i, part) in text.items.iter().enumerate() {
        plain_parts(part, &format!("{path}[{i}]"), out);
    }
}

#[test]
fn real_library_plans_never_fall_back_to_english() {
    let e = engine();
    let catalog = domain::catalog::english();
    let desecrated = Target {
        base: "iron_ring".into(),
        requirements: vec![Requirement::group("Life"), Requirement::group("Ward")],
    };
    let mut lumped = request();
    lumped.policy_max_states = 1_500;
    let mut desecration = OptimizeRequest::new(desecrated, 50, 2.0);
    desecration.top = 100;
    desecration.time_budget = Some(Duration::from_secs(60));
    let mut seen_policy = 0;
    for req in [request(), lumped, desecration] {
        let out = e.optimize(&req, &prices()).unwrap();
        let mut fallbacks = Vec::new();
        for r in &out.ranked {
            seen_policy += usize::from(r.policy);
            let mut texts = vec![crafting::texts::coded("name", &r.name)];
            texts.extend(crafting::texts::coded_all("note", &r.notes));
            texts.extend(r.guide_texts.iter().cloned());
            for t in &texts {
                plain_parts(t, &r.id, &mut fallbacks);
                assert!(
                    domain::catalog::render(t, &catalog).is_some(),
                    "{}: {t:?}",
                    r.id
                );
            }
            let lines: Vec<&str> = r.guide.lines().filter(|l| !l.trim().is_empty()).collect();
            assert_eq!(r.guide_texts.len(), lines.len(), "{}", r.id);
        }
        for s in &out.skipped {
            plain_parts(
                &crafting::texts::coded("skip", &s.reason),
                &s.id,
                &mut fallbacks,
            );
        }
        assert!(fallbacks.is_empty(), "{fallbacks:#?}");
    }
    assert!(seen_policy >= 2, "the policy guides are covered");
}
