//! Magic-only classes (flasks, charms): the exact flask of the bug report plans, caps hold,
//! and no method the class can't use is ever proposed. Synthetic fixture shaped like the real
//! data; the real-data tests skip themselves when `data/conquerors-of-wraeclast/` is missing (CI has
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
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/conquerors-of-wraeclast");
    if !dir.join("mods.json").is_file() {
        eprintln!(
            "skipped: no data/conquerors-of-wraeclast/ (cargo xtask crafting-data --id conquerors-of-wraeclast)"
        );
        return None;
    }
    let league = League::load(&dir).expect("league loads");
    Some(EnginePlanner::new(
        Engine::new(league.dataset).expect("valid dataset"),
        "conquerors-of-wraeclast",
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

/// Waystones: class `Map`, 3+3 as a rare, 1+1 as a magic item (synthetic data shaped like the
/// real data: area mods weighted on the `map` tag).
#[test]
fn waystones_plan_with_rare_caps_and_the_usual_methods() {
    use crafting::data::{Affix, AffixLimit};
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/synthetic.json")).unwrap();
    let lim = |p: u32, s: u32| serde_json::json!({"prefixes": p, "suffixes": s});
    data["classes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "Map", "name": "Waystones", "tags": [],
            "rarities": {"normal": lim(0, 0), "magic": lim(1, 1), "rare": lim(3, 3)},
            "excluded_methods": ["fracturing"]
        }));
    data["methods"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "fracturing", "name": "Fracturing Orb",
            "requires": {"rarity": ["rare"], "min_total_mods": 4, "max_fractured": 0},
            "effects": [{"op": "fracture"}]
        }));
    data["limits"] = serde_json::json!({"crafted": 1, "desecrated": 1});
    data["bases"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "way16", "name": "Waystone (Tier 16)", "class": "Map",
            "tags": ["map_key_highest", "map", "default"]
        }));
    let mods = data["mods"].as_array_mut().unwrap();
    for (i, (affix, group, text)) in [
        (
            "prefix",
            "MapA",
            "Monsters have #% increased Accuracy Rating",
        ),
        ("prefix", "MapB", "Monsters deal #% of Damage as Extra Fire"),
        ("prefix", "MapC", "#% increased Monster Damage"),
        (
            "suffix",
            "MapD",
            "Monsters have #% increased Ailment Threshold",
        ),
        ("suffix", "MapE", "#% less effect of Curses on Monsters"),
        (
            "suffix",
            "MapF",
            "Monsters take #% reduced Extra Damage from Critical Hits",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        mods.push(serde_json::json!({
            "id": format!("way_{i}"), "name": format!("w{i}"), "text": text, "affix": affix,
            "groups": [group], "tier": 1, "level": 1,
            "stats": [{"id": format!("s{i}"), "min": 10, "max": 20}],
            "weights": [{"tag": "map_key_highest", "weight": 1}, {"tag": "default", "weight": 0}]
        }));
    }
    let engine = Engine::from_json(&data.to_string()).unwrap();
    let caps = engine.caps("way16").unwrap();
    assert_eq!(
        caps.rare,
        AffixLimit {
            prefixes: 3,
            suffixes: 3
        }
    );
    assert_eq!(
        caps.magic,
        AffixLimit {
            prefixes: 1,
            suffixes: 1
        }
    );
    assert_eq!(caps.top().of(Affix::Prefix), 3);
    // Currency that makes a rare works on a waystone (it can hold one).
    for id in ["regal", "exalt", "chaos", "alchemy", "transmute", "annul"] {
        assert!(engine.usable_on("way16", id), "{id}");
    }
    // The class excludes the Fracturing Orb (data: `excluded_methods`), even on a full rare;
    // Divine is allowed; a class that doesn't exclude it (the ring) can use it.
    assert!(!engine.usable_on("way16", "fracturing"));
    assert!(engine.usable_on("way16", "divine"));
    assert!(engine.usable_on("iron_ring", "fracturing"));
    let full = Item {
        rarity: Rarity::Rare,
        mods: (0..4)
            .map(|i| crafting::ItemMod {
                id: format!("way_{}", [0, 1, 3, 4][i]),
                values: vec![],
                fractured: false,
                desecrated: false,
            })
            .collect(),
        ..Item::normal("way16", 82)
    };
    assert!(
        engine
            .step(&full, "fracturing", None)
            .unwrap()
            .blocked
            .is_some()
    );
    assert!(
        engine
            .step(&full, "divine", None)
            .unwrap()
            .blocked
            .is_none()
    );
    // Bones are for weapons, armour and jewellery by tag: not for waystones.
    let planner = EnginePlanner::new(engine, "synthetic waystone data");
    let target = CraftTarget {
        slot: None,
        item_class: Some("Waystones".into()),
        base_type: Some("Waystone (Tier 16)".into()),
        min_item_level: Some(82),
        stats: (0..6)
            .map(|i| {
                let text = [
                    "Monsters have #% increased Accuracy Rating",
                    "Monsters deal #% of Damage as Extra Fire",
                    "#% increased Monster Damage",
                    "Monsters have #% increased Ailment Threshold",
                    "#% less effect of Curses on Monsters",
                    "Monsters take #% reduced Extra Damage from Critical Hits",
                ][i];
                stat(
                    text,
                    if i < 3 {
                        StatKind::Prefix
                    } else {
                        StatKind::Suffix
                    },
                    10.0,
                )
            })
            .collect(),
        groups: Vec::new(),
        notes: Vec::new(),
        effects: Vec::new(),
    };
    let mapped = planner.map_target(&target, 0).unwrap();
    assert_eq!(mapped.target.requirements.len(), 6);
}

#[test]
fn real_data_plans_a_waystone_target() {
    let Some(planner) = real_planner() else {
        return;
    };
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../item_parser/tests/fixtures/rare_waystone_tier_16_corrupted.txt"),
    )
    .unwrap();
    let item = item_parser::parse(&text).unwrap();
    let target = CraftTarget::from_item(&item).expect("a rare waystone is crafted");
    // Corrupted sources are planned as the uncorrupted item, and the plan says so.
    assert!(
        target.notes.iter().any(|n| n.contains("corrupted")),
        "{:?}",
        target.notes
    );
    let mapped = planner.map_target(&target, 1).unwrap();
    assert!(!mapped.target.requirements.is_empty());
    assert_eq!(
        mapped.target.base,
        planner
            .engine()
            .data()
            .bases
            .iter()
            .find(|b| b.name == "Waystone (Tier 16)")
            .unwrap()
            .id
    );
}

/// A synthetic rare tablet in the clipboard layout (made-up mods and numbers).
const TABLET_TEXT: &str = "Item Class: Tablet
Rarity: Rare
Test Sigil
Ritual Tablet
--------
Uses Remaining: 8
--------
Item Level: 81
--------
{ Implicit Modifier }
Adds Ritual Altars to a Map
--------
{ Prefix Modifier \"Test\" }
(10-15)% increased Rarity of Items found in Map
{ Suffix Modifier \"of Testing\" }
(10-20)% increased Pack Size in Map
";

#[test]
fn a_tablet_text_gives_its_base_and_leaves_the_implicit_out() {
    let item = item_parser::parse(TABLET_TEXT).unwrap();
    assert_eq!(item.base_type, "Ritual Tablet");
    let target = CraftTarget::from_item(&item).expect("a rare tablet is crafted");
    assert_eq!(target.base_type.as_deref(), Some("Ritual Tablet"));
    assert!(
        target.stats.iter().all(|s| !s.template.contains("Altars")),
        "{:?}",
        target.stats
    );
    assert_eq!(target.stats.len(), 2, "{:?}", target.stats);
}

#[test]
fn real_data_maps_every_tablet_type() {
    let Some(planner) = real_planner() else {
        return;
    };
    let data = planner.engine().data();
    let tablets: Vec<_> = data
        .bases
        .iter()
        .filter(|b| b.class == "TowerAugmentation")
        .collect();
    assert!(tablets.len() >= 8, "{} tablet bases", tablets.len());
    for base in &tablets {
        // Two prefixes and two suffixes this base rolls (rare 2+2), from the data's own pool.
        let tags = planner.engine().base_tags(&base.id).unwrap();
        let rolls = |m: &&crafting::data::ModDef| {
            m.weights
                .iter()
                .find(|w| w.tag == "default" || tags.contains(&w.tag))
                .is_some_and(|w| w.weight > 0)
                && m.kind == crafting::data::ModKind::Regular
                && m.stats.len() == 1
        };
        let pick = |affix: crafting::Affix| -> Vec<String> {
            let mut seen = Vec::new();
            let mut out = Vec::new();
            for m in data.mods.iter().filter(rolls).filter(|m| m.affix == affix) {
                if !seen.contains(&m.groups) && !out.contains(&m.text) {
                    seen.push(m.groups.clone());
                    out.push(m.text.clone());
                }
                if out.len() == 2 {
                    break;
                }
            }
            out
        };
        let (prefixes, suffixes) = (pick(crafting::Affix::Prefix), pick(crafting::Affix::Suffix));
        assert!(!suffixes.is_empty(), "{} rolls no suffix", base.name);
        let mut stats: Vec<StatTarget> = Vec::new();
        for t in &prefixes {
            stats.push(stat(t, StatKind::Prefix, 1.0));
        }
        for t in &suffixes {
            stats.push(stat(t, StatKind::Suffix, 1.0));
        }
        let target = CraftTarget {
            slot: None,
            item_class: Some("Tablet".into()),
            base_type: Some(base.name.clone()),
            min_item_level: Some(81),
            stats,
            groups: Vec::new(),
            notes: Vec::new(),
            effects: Vec::new(),
        };
        let mapped = planner.map_target(&target, 5);
        assert!(mapped.is_ok(), "{}: {:?}", base.name, mapped.err());
    }
}
