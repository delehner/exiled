//! Omens, desecration, fracturing, foresight, crafted/desecrated limits and jewel caps on the
//! SYNTHETIC `tests/fixtures/synthetic_ops.json` (made-up numbers). Every expected value is
//! worked out by hand in the comment next to it.
//!
//! Ring pool at item level 50: prefixes life_t2 100, life_t1 50, mana 100, armour 100;
//! suffixes fire 100, cold 100, light 100. Desecrated (ring): des_leech (suffix, ulaman),
//! des_ward (suffix, amanamu, level 45), des_regen (prefix, kurgal).

use std::collections::HashMap;

use crafting::{
    Blocked, Condition, Engine, Error, Item, ItemMod, Rarity, Requirement, SimOptions, Step,
    Strategy, Target,
};

fn engine() -> Engine {
    Engine::from_json(include_str!("fixtures/synthetic_ops.json")).expect("synthetic data is valid")
}

fn item(base: &str, ilvl: u32, rarity: Rarity, mods: &[&str]) -> Item {
    Item {
        base: base.into(),
        item_level: ilvl,
        rarity,
        mods: mods
            .iter()
            .map(|m| ItemMod {
                id: m.trim_end_matches('!').into(),
                values: Vec::new(),
                fractured: m.ends_with('!'),
                desecrated: false,
            })
            .collect(),
    }
}

fn ring(mods: &[&str]) -> Item {
    item("iron_ring", 50, Rarity::Rare, mods)
}

fn target(groups: &[(&str, Option<u32>)]) -> Target {
    Target {
        base: "iron_ring".into(),
        requirements: groups
            .iter()
            .map(|(g, t)| {
                let r = Requirement::group(*g);
                match t {
                    Some(t) => r.max_tier(*t),
                    None => r,
                }
            })
            .collect(),
    }
}

fn p_hit(e: &Engine, it: &Item, method: &str, t: &Target) -> f64 {
    let step = e.step(it, method, Some(t)).unwrap();
    assert_eq!(step.blocked, None, "{method} blocked");
    step.p_hit.unwrap()
}

fn blocked(e: &Engine, it: &Item, method: &str) -> Option<Blocked> {
    e.step(it, method, None).unwrap().blocked
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} vs {b}");
}

#[test]
fn omen_pairs_are_methods_with_both_costs() {
    let e = engine();
    let pair = e
        .methods()
        .iter()
        .find(|m| m.id == "exalt+sinistral_exaltation")
        .expect("pair method");
    assert_eq!(pair.name, "Exalted Orb + Omen of Sinistral Exaltation");
    let costs: Vec<&str> = pair.cost.iter().map(|c| c.item.as_str()).collect();
    assert_eq!(costs, ["Exalted Orb", "Omen of Sinistral Exaltation"]);
    let variants: Vec<&str> = e.omen_variants("annul").iter().map(|(_, id)| *id).collect();
    assert_eq!(
        variants,
        [
            "annul+greater_annulment",
            "annul+sinistral_annulment",
            "annul+dextral_annulment",
            "annul+light"
        ]
    );
}

#[test]
fn exaltation_omens_pick_the_side() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    let t = target(&[("Life", Some(1))]);
    // Plain: life_t1 50 of 250 prefixes + 200 suffixes.
    close(p_hit(&e, &it, "exalt", &t), 50.0 / 450.0);
    // Sinistral: prefixes only, 50 / 250.
    close(p_hit(&e, &it, "exalt+sinistral_exaltation", &t), 0.2);
    // Dextral: suffixes only, never life.
    close(p_hit(&e, &it, "exalt+dextral_exaltation", &t), 0.0);
}

#[test]
fn greater_exaltation_adds_two() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    // life_t1 first (50/450), or a non-Life mod first (300/450) and then life_t1 (50/350).
    let t = target(&[("Life", Some(1))]);
    close(
        p_hit(&e, &it, "exalt+greater_exaltation", &t),
        50.0 / 450.0 + (300.0 / 450.0) * (50.0 / 350.0),
    );
}

#[test]
fn greater_exalt_min_level_only_rolls_high_tiers() {
    let e = engine();
    // Only life_t1 (level 40) is at least level 35.
    let it = ring(&["mana", "fire"]);
    close(
        p_hit(&e, &it, "greater_exalt", &target(&[("Life", Some(1))])),
        1.0,
    );
}

#[test]
fn annulment_omens() {
    let e = engine();
    let keep_mana = target(&[("Mana", None)]);
    // Greater: two of three removed, mana survives 1/3.
    close(
        p_hit(
            &e,
            &ring(&["mana", "fire", "cold"]),
            "annul+greater_annulment",
            &keep_mana,
        ),
        1.0 / 3.0,
    );
    // Sinistral: one of the two prefixes; fire always stays.
    let it = ring(&["mana", "armour", "fire"]);
    close(p_hit(&e, &it, "annul+sinistral_annulment", &keep_mana), 0.5);
    close(
        p_hit(
            &e,
            &it,
            "annul+sinistral_annulment",
            &target(&[("FireRes", None)]),
        ),
        1.0,
    );
    // Light: only the desecrated mod goes.
    let it = ring(&["mana", "fire", "des_leech"]);
    close(
        p_hit(
            &e,
            &it,
            "annul+light",
            &target(&[("Mana", None), ("FireRes", None)]),
        ),
        1.0,
    );
    assert_eq!(
        blocked(&e, &ring(&["mana", "fire"]), "annul+light"),
        Some(Blocked::NothingToDo)
    );
}

#[test]
fn whittling_removes_the_lowest_level_mod() {
    let e = engine();
    // mana is level 1, light 10, life_t1 40: mana goes, the other two stay.
    let it = ring(&["mana", "light", "life_t1"]);
    close(
        p_hit(
            &e,
            &it,
            "chaos+whittling",
            &target(&[("Life", Some(1)), ("LightRes", None)]),
        ),
        1.0,
    );
    // Tie between mana and armour (both level 1): each removed half the time.
    let it = ring(&["mana", "armour", "life_t1"]);
    let step = e
        .step(&it, "chaos+whittling", Some(&target(&[("Armour", None)])))
        .unwrap();
    // Armour stays when mana goes (1/2); when armour goes, the addition brings it back with
    // armour 100 of (armour 100 + three suffixes 300), Life and Mana being taken: 1/4.
    close(step.p_hit.unwrap(), 0.5 + 0.5 * 0.25);
}

#[test]
fn erasure_removes_one_side() {
    let e = engine();
    let it = ring(&["mana", "fire", "cold"]);
    close(
        p_hit(&e, &it, "chaos+dextral_erasure", &target(&[("Mana", None)])),
        1.0,
    );
}

#[test]
fn sinistral_alchemy_fills_prefixes_first() {
    let e = engine();
    let it = item("iron_ring", 50, Rarity::Normal, &[]);
    // Three prefixes need one mod of each prefix group; the Life one is tier 1 in 50 of 150.
    let t = target(&[("Life", Some(1)), ("Mana", None), ("Armour", None)]);
    close(p_hit(&e, &it, "alchemy+sinistral_alchemy", &t), 1.0 / 3.0);
    // And always exactly one suffix, each 1/3.
    close(
        p_hit(
            &e,
            &it,
            "alchemy+sinistral_alchemy",
            &target(&[("FireRes", None)]),
        ),
        1.0 / 3.0,
    );
}

#[test]
fn coronation_regal_adds_a_prefix() {
    let e = engine();
    let it = item("iron_ring", 50, Rarity::Magic, &["fire"]);
    close(
        p_hit(
            &e,
            &it,
            "regal+sinistral_coronation",
            &target(&[("Life", Some(1))]),
        ),
        50.0 / 350.0,
    );
}

#[test]
fn crystallisation_makes_room_on_the_essence_side() {
    let e = engine();
    // Full: three prefixes, three suffixes (one desecrated). Plain: half the time a prefix
    // is removed and the suffix essence mod has no room.
    let it = ring(&["life_t2", "mana", "armour", "cold", "light", "des_leech"]);
    let t = target(&[("FireRes", Some(1))]);
    close(p_hit(&e, &it, "perfect_essence_fire", &t), 0.5);
    close(
        p_hit(&e, &it, "perfect_essence_fire+dextral_crystallisation", &t),
        1.0,
    );
}

#[test]
fn one_crafted_mod_per_item() {
    let e = engine();
    let it = ring(&["mana", "fire", "light"]);
    // A random mod goes, the crafted cold always lands.
    close(
        p_hit(&e, &it, "alloy_cold", &target(&[("ColdRes", None)])),
        1.0,
    );
    let with_crafted = ring(&["armour", "fire", "crafted_cold"]);
    assert_eq!(
        blocked(&e, &with_crafted, "alloy_mana"),
        Some(Blocked::Limit)
    );
}

#[test]
fn jewels_have_two_and_two() {
    let e = engine();
    let jewel = item("ruby", 50, Rarity::Rare, &["mana", "crit"]);
    let t = Target {
        base: "ruby".into(),
        requirements: vec![Requirement::group("FireRes")],
    };
    // No prefix room: fire or speed, 1/2.
    close(p_hit(&e, &jewel, "exalt", &t), 0.5);
    let too_many = item(
        "ruby",
        50,
        Rarity::Rare,
        &["mana", "crit", "fire", "speed", "ess_fire"],
    );
    assert!(matches!(
        e.step(&too_many, "exalt", None),
        Err(Error::InvalidItem(_))
    ));
    assert_eq!(e.caps("ruby").unwrap().rare.prefixes, 2);
}

#[test]
fn fracturing() {
    let e = engine();
    let it = ring(&["mana", "armour", "fire", "cold"]);
    let step = e.step(&it, "fracturing", None).unwrap();
    assert_eq!(step.blocked, None);
    // Each of the four is the fractured one 1/4: check through a follow-up annul strategy.
    let three = ring(&["mana", "armour", "fire"]);
    assert_eq!(blocked(&e, &three, "fracturing"), Some(Blocked::ModCount));
    let already = ring(&["mana!", "armour", "fire", "cold"]);
    assert_eq!(blocked(&e, &already, "fracturing"), Some(Blocked::ModCount));
    // Fractured mods are never removed.
    let it = ring(&["mana!", "fire"]);
    close(p_hit(&e, &it, "annul", &target(&[("Mana", None)])), 1.0);

    // Fracture then annul: mana survives when it was fractured (1/4) or, if not, when the
    // annul (one of three removable) misses it (2/3): 1/4 + 3/4 · 2/3 = 3/4.
    let s = Strategy {
        name: "fracture, annul".into(),
        stop_on_hit: false,
        steps: vec![
            Step::Use {
                method: "fracturing".into(),
            },
            Step::Use {
                method: "annul".into(),
            },
        ],
    };
    let est = e
        .evaluate_exact(
            &it_four(),
            &s,
            &target(&[("Mana", None)]),
            &HashMap::new(),
            Some(0.0),
        )
        .unwrap();
    close(est.p_hit, 0.75);
    let s = Strategy {
        name: "fracture".into(),
        stop_on_hit: false,
        steps: vec![
            Step::Use {
                method: "fracturing".into(),
            },
            Step::If {
                condition: !Condition::TargetModFractured,
                then: vec![Step::Restart],
                otherwise: vec![],
            },
        ],
    };
    let est = e
        .evaluate_exact(
            &it_four(),
            &s,
            &target(&[("Mana", None)]),
            &HashMap::new(),
            Some(0.0),
        )
        .unwrap();
    close(est.p_hit, 0.25);
}

fn it_four() -> Item {
    ring(&["mana", "armour", "fire", "cold"])
}

#[test]
fn desecration_reveal_keeps_the_best_of_three() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    let ward = target(&[("Ward", None)]);
    // Three independent draws among leech, ward, regen (1/3 each): ward shows up 1 - (2/3)^3.
    close(p_hit(&e, &it, "gnawed_collarbone", &ward), 19.0 / 27.0);
    // Abyssal Echoes rerolls once when no option helps: 1 - (8/27)^2.
    close(
        p_hit(&e, &it, "gnawed_collarbone+abyssal_echoes", &ward),
        1.0 - (8.0f64 / 27.0).powi(2),
    );
    // Without a target there is nothing to choose for: the plain draw, 1/3 each.
    let step = e.step(&it, "gnawed_collarbone", None).unwrap();
    assert_eq!(step.added.len(), 3);
    for m in &step.added {
        close(m.probability, 1.0 / 3.0);
    }
    // Faction and side omens narrow the pool.
    close(p_hit(&e, &it, "gnawed_collarbone+liege", &ward), 1.0);
    close(
        p_hit(
            &e,
            &it,
            "gnawed_collarbone+sinistral_necromancy",
            &target(&[("Regen", None)]),
        ),
        1.0,
    );
    // Ancient: minimum modifier level 40, only ward.
    close(p_hit(&e, &it, "ancient_collarbone", &ward), 1.0);
}

#[test]
fn desecration_gates() {
    let e = engine();
    let high = item("iron_ring", 70, Rarity::Rare, &["mana", "fire"]);
    assert_eq!(
        blocked(&e, &high, "gnawed_collarbone"),
        Some(Blocked::ItemLevel)
    );
    assert_eq!(
        blocked(&e, &ring(&["mana", "fire"]), "preserved_jawbone"),
        Some(Blocked::ItemClass)
    );
    assert_eq!(
        blocked(&e, &ring(&["mana", "des_leech"]), "gnawed_collarbone"),
        Some(Blocked::Limit)
    );
}

#[test]
fn desecration_makes_room_on_a_full_item() {
    let e = engine();
    let full = ring(&["life_t2", "mana", "armour", "fire", "cold", "light"]);
    // A suffix goes half the time; then ward vs leech, best of three: 1 - (1/2)^3.
    close(
        p_hit(&e, &full, "gnawed_collarbone", &target(&[("Ward", None)])),
        0.5 * 7.0 / 8.0,
    );
}

fn prices() -> HashMap<String, f64> {
    [
        ("Exalted Orb", 10.0),
        ("Omen of Sinistral Exaltation", 4.0),
        ("Hinekora's Lock", 50.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

fn locked(options: &[&str]) -> Strategy {
    Strategy {
        name: "Hinekora".into(),
        stop_on_hit: true,
        steps: vec![Step::Foresee {
            lock: "hinekora".into(),
            options: options.iter().map(|o| o.to_string()).collect(),
            accept: Condition::TargetHit,
            otherwise: vec![Step::Stop],
        }],
    }
}

#[test]
fn foresight_pays_only_for_the_applied_currency() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    let t = target(&[("Life", Some(1))]);
    let est = e
        .evaluate_exact(&it, &locked(&["exalt"]), &t, &prices(), Some(0.0))
        .unwrap();
    let p = 50.0 / 450.0;
    close(est.p_hit, p);
    // Lock always, exalt only when its preview hits.
    close(est.cost_per_attempt, 50.0 + p * 10.0);

    // Two previews: sinistral first (0.2), then the plain exalt (p).
    let est = e
        .evaluate_exact(
            &it,
            &locked(&["exalt+sinistral_exaltation", "exalt"]),
            &t,
            &prices(),
            Some(0.0),
        )
        .unwrap();
    close(est.p_hit, 0.2 + 0.8 * p);
    close(est.cost_per_attempt, 50.0 + 0.2 * 14.0 + 0.8 * p * 10.0);
    // The simulation agrees.
    let sim = e
        .simulate(
            &it,
            &locked(&["exalt+sinistral_exaltation", "exalt"]),
            &t,
            &prices(),
            Some(0.0),
            &SimOptions {
                runs: 4_000,
                seed: 7,
                max_attempts: 1_000,
                ..SimOptions::default()
            },
        )
        .unwrap();
    assert!((sim.p_hit - est.p_hit).abs() < 0.02, "{}", sim.p_hit);
}

#[test]
fn foresee_needs_a_foresight_method() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    let mut s = locked(&["exalt"]);
    if let Step::Foresee { lock, .. } = &mut s.steps[0] {
        *lock = "exalt".into();
    }
    let err = e
        .evaluate_exact(&it, &s, &target(&[("Life", None)]), &prices(), None)
        .unwrap_err();
    assert!(matches!(err, Error::InvalidStrategy(_)), "{err}");
}

#[test]
fn repeat_matches_use_until() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    let t = target(&[("Life", Some(1)), ("ColdRes", None)]);
    let until = Strategy {
        name: "until".into(),
        stop_on_hit: true,
        steps: vec![Step::UseUntil {
            method: "chaos".into(),
            until: Condition::TargetHit,
            max_uses: 5,
        }],
    };
    let repeat = Strategy {
        name: "repeat".into(),
        stop_on_hit: true,
        steps: vec![Step::Repeat {
            steps: vec![Step::Use {
                method: "chaos".into(),
            }],
            until: Condition::TargetHit,
            max_times: 5,
        }],
    };
    let prices: HashMap<String, f64> = [("Chaos Orb".to_string(), 3.0)].into_iter().collect();
    let a = e
        .evaluate_exact(&it, &until, &t, &prices, Some(1.0))
        .unwrap();
    let b = e
        .evaluate_exact(&it, &repeat, &t, &prices, Some(1.0))
        .unwrap();
    close(a.p_hit, b.p_hit);
    close(a.cost_per_attempt, b.cost_per_attempt);

    let mut too_long = repeat.clone();
    if let Step::Repeat { max_times, .. } = &mut too_long.steps[0] {
        *max_times = 65;
    }
    assert!(matches!(
        e.evaluate_exact(&it, &too_long, &t, &prices, None),
        Err(Error::InvalidStrategy(_))
    ));
}

#[test]
fn unwanted_and_missing_conditions() {
    let e = engine();
    // Missing a target prefix → sinistral exalt; else stop.
    let s = Strategy {
        name: "directed".into(),
        stop_on_hit: true,
        steps: vec![Step::If {
            condition: Condition::MissingTarget {
                affix: crafting::Affix::Prefix,
            },
            then: vec![Step::Use {
                method: "exalt+sinistral_exaltation".into(),
            }],
            otherwise: vec![Step::Restart],
        }],
    };
    let t = target(&[("Life", Some(1)), ("FireRes", None)]);
    let est = e
        .evaluate_exact(&ring(&["mana", "fire"]), &s, &t, &prices(), Some(0.0))
        .unwrap();
    close(est.p_hit, 0.2);

    let s = Strategy {
        name: "clean".into(),
        stop_on_hit: false,
        steps: vec![Step::If {
            condition: Condition::UnwantedMods {
                affix: Some(crafting::Affix::Prefix),
                at_least: 2,
            },
            then: vec![Step::Stop],
            otherwise: vec![Step::Restart],
        }],
    };
    // mana and armour are both unwanted prefixes for a fire target: the attempt "hits" only
    // because Stop checks the target (fire is there).
    let est = e
        .evaluate_exact(
            &ring(&["mana", "armour", "fire"]),
            &s,
            &target(&[("FireRes", None)]),
            &prices(),
            Some(0.0),
        )
        .unwrap();
    close(est.p_hit, 1.0);
    let est = e
        .evaluate_exact(
            &ring(&["mana", "life_t1", "fire"]),
            &s,
            &target(&[("FireRes", None), ("Life", None)]),
            &prices(),
            Some(0.0),
        )
        .unwrap();
    close(est.p_hit, 0.0);
}

#[test]
fn invalid_omens_and_methods_are_refused() {
    let base: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/synthetic_ops.json")).unwrap();
    let check = |edit: &dyn Fn(&mut serde_json::Value), needle: &str| {
        let mut v = base.clone();
        edit(&mut v);
        let err = Engine::from_json(&v.to_string()).unwrap_err().to_string();
        assert!(err.contains(needle), "{err} should mention {needle}");
    };
    check(
        &|v| v["omens"][0]["applies_to"] = serde_json::json!(["nope"]),
        "unknown method `nope`",
    );
    check(
        &|v| {
            v["omens"][0]["modifiers"] =
                serde_json::json!([{"op": "only_affix", "on": "remove", "affix": "prefix"}])
        },
        "changes none",
    );
    check(
        &|v| v["omens"][1]["id"] = serde_json::json!("sinistral_exaltation"),
        "duplicate omen id",
    );
    check(
        &|v| {
            v["methods"][14]["effects"] =
                serde_json::json!([{"op": "foresee"}, {"op": "reroll_values"}])
        },
        "only effect",
    );
    check(
        &|v| {
            v["methods"][3]["effects"] =
                serde_json::json!([{"op": "add_random", "pool": "crafted"}])
        },
        "add_guaranteed",
    );
    check(
        &|v| {
            v["omens"][21]["applies_to"] = serde_json::json!(["exalt"]);
        },
        "changes none",
    );
    // Counts are bounded.
    check(
        &|v| v["omens"][2]["modifiers"][0]["count"] = serde_json::json!(17),
        "set_count must be 1 to 16",
    );
    check(
        &|v| v["omens"][21]["modifiers"][0]["times"] = serde_json::json!(1_000_000),
        "reroll_choices must be at most 16",
    );
    check(
        &|v| v["methods"][15]["effects"][0]["choose_from"] = serde_json::json!(100),
        "choose_from must be at most 16",
    );
    check(
        &|v| v["methods"][5]["effects"][1]["count"] = serde_json::json!(4_000_000_000u32),
        "add_random count must be 1 to 16",
    );
}

#[test]
fn nested_repeats_are_refused_before_they_grow() {
    let e = engine();
    let mut steps = vec![Step::Use {
        method: "chaos".into(),
    }];
    // 64^4 instructions once unrolled: refused, not allocated.
    for _ in 0..4 {
        steps = vec![Step::Repeat {
            steps,
            until: Condition::TargetHit,
            max_times: 64,
        }];
    }
    let s = Strategy {
        name: "nested".into(),
        stop_on_hit: true,
        steps,
    };
    let err = e
        .evaluate_exact(
            &ring(&["mana", "fire"]),
            &s,
            &target(&[("Life", None)]),
            &HashMap::new(),
            None,
        )
        .unwrap_err();
    assert!(matches!(err, Error::InvalidStrategy(_)), "{err}");
}

#[test]
fn foresight_flow_charges_the_lock_and_the_applied_option() {
    let e = engine();
    let it = ring(&["mana", "fire"]);
    let t = target(&[("Life", Some(1))]);
    let strategy = locked(&["exalt+sinistral_exaltation", "exalt"]);
    let base = 7.0;
    let options = SimOptions {
        runs: 600,
        seed: 11,
        max_attempts: 1_000,
        ..SimOptions::default()
    };
    let ev = e
        .evaluate(&it, &strategy, &t, &prices(), Some(base), &options)
        .unwrap();
    let step = &ev.flow[0];
    assert_eq!(step.uses, Some(1.0), "one preview per attempt");
    let taken = step.taken.unwrap();
    assert!(taken > 0.0 && taken < 1.0, "{taken}");
    let sim = &ev.simulated;
    let per_attempt = sim.mean_cost.unwrap() * sim.hits as f64 / sim.attempts as f64;
    let steps: f64 = ev.flow.iter().filter_map(|s| s.cost).sum();
    close(steps + base, per_attempt);
    assert!(steps > 50.0, "the lock alone costs 50: {steps}");
}
