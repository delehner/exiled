//! Magic-only classes (flasks, charms): the exact flask of the bug report plans, caps hold,
//! and no method the class can't use is ever proposed. Synthetic fixture shaped like the real
//! data; the real-data tests skip themselves when `data/forbidden-rites/` is missing (CI has
//! no data).

use std::collections::BTreeMap;
use std::path::Path;

use crafting::data::Rarity;
use crafting::{Engine, EnginePlanner, Item, League};
use domain::{CraftError, CraftPlanner, CraftRequest, CraftTarget, Rates, StatKind, StatTarget};

const FLASK: &str = include_str!("fixtures/synthetic_flask.json");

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
        ("Exalted Orb", 1.0),
        ("Greater Exalted Orb", 3.0),
        ("Orb of Alchemy", 0.3),
        ("Chaos Orb", 0.5),
        ("Orb of Annulment", 2.0),
        ("Divine Orb", 100.0),
        ("Greater Orb of Transmutation", 0.3),
        ("Perfect Orb of Transmutation", 3.0),
        ("Greater Orb of Augmentation", 0.5),
        ("Perfect Orb of Augmentation", 3.0),
    ]))
}

fn stat(template: &str, kind: StatKind, min: f64) -> StatTarget {
    StatTarget {
        template: template.into(),
        min: Some(min),
        values: vec![min],
        max_tier: None,
        kind,
        origin: Default::default(),
        weight: 1.0,
        hybrid: None,
    }
}

/// The flask of the bug report: magic, item level 80, both mods wanted.
fn flask(base: &str, class: &str) -> CraftTarget {
    CraftTarget {
        slot: None,
        item_class: Some(class.into()),
        base_type: Some(base.into()),
        min_item_level: Some(80),
        stats: vec![
            stat("#% of Recovery applied Instantly", StatKind::Prefix, 30.0),
            stat("#% increased Charges gained", StatKind::Suffix, 47.0),
        ],
        groups: Vec::new(),
        notes: Vec::new(),
        effects: Vec::new(),
    }
}

fn request() -> CraftRequest {
    CraftRequest {
        time_budget_ms: Some(20_000),
        ..CraftRequest::default()
    }
}

/// Method names a magic-only item can never use.
const RARE_ONLY: [&str; 4] = ["Regal", "Exalted", "Chaos", "Alchemy"];

fn assert_flask_plan(planner: &EnginePlanner, base_name: &str, class: &str) {
    // The name line of a magic item, as the item parser gives it.
    let name = format!("Bubbling {base_name} of the Bottomless");
    let target = flask(&name, class);
    let plans = planner
        .plans(&target, &rates(), Some(1.0), &request())
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(!plans.options.is_empty(), "{:?}", plans.skipped);
    let best = &plans.options[0].plan;
    eprintln!(
        "{name}: {} (p50 {:?}, chance {:?})",
        best.method, best.p50, best.success_chance
    );
    for option in &plans.options {
        let text = format!("{} {}", option.plan.method, option.plan.steps.join(" "));
        for bad in RARE_ONLY {
            assert!(!text.contains(bad), "proposes {bad}: {text}");
        }
    }
}

#[test]
fn the_reported_flask_is_plannable() {
    let planner = EnginePlanner::new(Engine::from_json(FLASK).unwrap(), "synthetic flask data");
    assert_flask_plan(&planner, "Ultimate Life Flask", "Life Flasks");
    // Magic items carry their affixes in the name line: the base is found inside it.
    let mapped = planner
        .map_target(
            &flask(
                "Bubbling Ultimate Life Flask of the Bottomless",
                "Life Flasks",
            ),
            0,
        )
        .unwrap();
    assert_eq!(mapped.target.requirements.len(), 2);
}

#[test]
fn flask_and_charm_classes_map() {
    let planner = EnginePlanner::new(Engine::from_json(FLASK).unwrap(), "synthetic flask data");
    for (base, class) in [
        ("Ultimate Life Flask", "Life Flasks"),
        ("Ultimate Mana Flask", "Mana Flasks"),
    ] {
        let mapped = planner.map_target(&flask(base, class), 0).unwrap();
        assert!(
            mapped
                .target
                .base
                .contains(if base.contains("Life") { "f1" } else { "f2" })
        );
    }
    let charm = CraftTarget {
        stats: vec![stat("#% increased Charges gained", StatKind::Suffix, 47.0)],
        ..flask("Ruby Charm", "Charms")
    };
    assert!(planner.map_target(&charm, 0).is_ok());
}

#[test]
fn magic_only_caps_and_methods_are_respected() {
    let engine = Engine::from_json(FLASK).unwrap();
    let caps = engine.caps("f1").unwrap();
    assert_eq!((caps.magic.prefixes, caps.magic.suffixes), (1, 1));
    assert_eq!((caps.rare.prefixes, caps.rare.suffixes), (0, 0));
    let magic = Item {
        rarity: Rarity::Magic,
        ..Item::normal("f1", 80)
    };
    // Regal, Alchemy (and Exalted/Chaos by rarity) are blocked; Annulment and Divine are not
    // blocked by the class.
    for id in ["regal", "alchemy", "exalt", "chaos"] {
        let step = engine.step(&magic, id, None).unwrap();
        assert!(step.blocked.is_some(), "{id} must be blocked on a flask");
    }
    let normal = Item::normal("f1", 80);
    assert!(
        engine
            .step(&normal, "alchemy", None)
            .unwrap()
            .blocked
            .is_some()
    );
    assert!(
        engine
            .step(&normal, "transmute", None)
            .unwrap()
            .blocked
            .is_none()
    );
    // Transmute then Augment fills 1 prefix + 1 suffix, never more.
    let one = Item {
        rarity: Rarity::Magic,
        mods: vec![crafting::ItemMod {
            id: "inst3".into(),
            values: vec![],
            fractured: false,
            desecrated: false,
        }],
        ..Item::normal("f1", 80)
    };
    let step = engine.step(&one, "augment", None).unwrap();
    assert!(step.blocked.is_none());
    // Only suffixes are free: every addition is one of the suffix mods.
    assert!(
        step.added.iter().all(|a| a.id.starts_with("chg")),
        "{:?}",
        step.added
    );
    let full = Item {
        mods: vec![
            one.mods[0].clone(),
            crafting::ItemMod {
                id: "chg4".into(),
                ..one.mods[0].clone()
            },
        ],
        ..one
    };
    assert!(
        engine
            .step(&full, "augment", None)
            .unwrap()
            .blocked
            .is_some()
    );
}

#[test]
fn a_flask_target_over_the_caps_is_refused() {
    let planner = EnginePlanner::new(Engine::from_json(FLASK).unwrap(), "synthetic flask data");
    let mut target = flask("Ultimate Life Flask", "Life Flasks");
    target.stats.push(stat(
        "Grants #% of Life Recovery to Minions",
        StatKind::Prefix,
        51.0,
    ));
    let result = planner.plan(&target, &rates(), Some(1.0));
    assert!(
        matches!(result, Err(CraftError::Infeasible(_))),
        "{result:?}"
    );
}

fn real_planner() -> Option<EnginePlanner> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/forbidden-rites");
    if !dir.join("mods.json").is_file() {
        eprintln!(
            "skipped: no data/forbidden-rites/ (cargo xtask crafting-data --id forbidden-rites)"
        );
        return None;
    }
    let league = League::load(&dir).expect("league loads");
    Some(EnginePlanner::new(
        Engine::new(league.dataset).expect("valid dataset"),
        "forbidden-rites",
    ))
}

#[test]
fn real_data_covers_flasks_and_charms() {
    let Some(planner) = real_planner() else {
        return;
    };
    let data = planner.engine().data();
    for class in ["LifeFlask", "ManaFlask", "UtilityFlask"] {
        let rare = data
            .classes
            .iter()
            .find(|c| c.id == class)
            .unwrap_or_else(|| panic!("class {class} missing"))
            .rarities
            .expect("flask caps")
            .rare;
        assert_eq!(
            (rare.prefixes, rare.suffixes),
            (0, 0),
            "{class} is magic-only"
        );
        assert!(
            data.bases.iter().any(|b| b.class == class),
            "{class} has bases"
        );
    }
    // Bases and pools come from the game data: life flasks roll their own mods.
    assert!(
        data.mods
            .iter()
            .any(|m| m.text.contains("Recovery applied Instantly"))
    );
    assert_flask_plan(&planner, "Ultimate Life Flask", "Life Flasks");
}

#[test]
fn relics_say_they_cannot_be_crafted_with_currency() {
    let planner = EnginePlanner::new(Engine::from_json(FLASK).unwrap(), "synthetic flask data");
    let relic = CraftTarget {
        item_class: Some("Relics".into()),
        base_type: Some("Urn Relic".into()),
        ..flask("Urn Relic", "Relics")
    };
    assert_eq!(
        planner.plan(&relic, &rates(), None),
        Err(CraftError::NotCraftable("Relics".into()))
    );
}

/// Every method of the data that reaches a rare (orbs, essences, fracturing, desecration)
/// is unusable on a flask: `usable_on` says no and a step on it is blocked.
#[test]
fn every_method_that_reaches_rare_is_blocked_on_flasks() {
    use crafting::data::Effect;
    let engine = Engine::from_json(FLASK).unwrap();
    let methods = engine.methods();
    let rare_ids: Vec<&str> = methods
        .iter()
        .filter(|m| {
            m.requires.rarity == [Rarity::Rare]
                || m.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::SetRarity {
                            rarity: Rarity::Rare
                        }
                    )
                })
        })
        .map(|m| m.id.as_str())
        .collect();
    for needed in [
        "regal",
        "alchemy",
        "exalt",
        "chaos",
        "essence_flask",
        "perfect_essence_flask",
        "fracturing",
        "desecrate_flask",
    ] {
        assert!(
            rare_ids.contains(&needed),
            "{needed} missing from the fixture"
        );
    }
    let magic = Item {
        rarity: Rarity::Magic,
        mods: vec![crafting::ItemMod {
            id: "inst3".into(),
            values: vec![],
            fractured: false,
            desecrated: false,
        }],
        ..Item::normal("f1", 80)
    };
    for id in &rare_ids {
        assert!(
            !engine.usable_on("f1", id),
            "{id} must not be usable on a flask"
        );
        assert!(
            engine.step(&magic, id, None).unwrap().blocked.is_some(),
            "{id} must be blocked on a magic flask"
        );
        let normal = Item::normal("f1", 80);
        assert!(
            engine.step(&normal, id, None).unwrap().blocked.is_some(),
            "{id} must be blocked on a normal flask"
        );
    }
    for id in ["transmute", "augment", "annul", "divine"] {
        assert!(engine.usable_on("f1", id), "{id} is usable on a flask");
    }
}

#[test]
fn a_desecrated_flask_mod_has_no_method() {
    let planner = EnginePlanner::new(Engine::from_json(FLASK).unwrap(), "synthetic flask data");
    let mut target = flask("Ultimate Life Flask", "Life Flasks");
    target.stats = vec![StatTarget {
        origin: domain::StatOrigin::Desecrated,
        ..stat("Abyssal flask mod #%", StatKind::Suffix, 5.0)
    }];
    match planner.plan(&target, &rates(), Some(1.0)) {
        Err(CraftError::Infeasible(issues)) => assert!(
            issues
                .iter()
                .any(|i| matches!(i, domain::CraftIssue::NoDesecration { .. })),
            "{issues:?}"
        ),
        other => panic!("{other:?}"),
    }
}
