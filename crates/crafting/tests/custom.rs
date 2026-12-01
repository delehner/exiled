//! Custom craft targets on the SYNTHETIC `tests/fixtures/synthetic_ops.json`: the catalog,
//! the mod pool of a base at an item level, and the checks on a target built by hand.

use crafting::custom::CustomIssue;
use crafting::{Affix, Engine, EnginePlanner};
use domain::{CraftTarget, StatKind, StatOrigin, StatTarget};

fn planner() -> EnginePlanner {
    EnginePlanner::new(
        Engine::from_json(include_str!("fixtures/synthetic_ops.json")).unwrap(),
        "synthetic test data",
    )
}

fn stat(template: &str, kind: StatKind, tier: Option<u32>, origin: StatOrigin) -> StatTarget {
    StatTarget {
        template: template.into(),
        min: None,
        values: Vec::new(),
        max_tier: tier,
        kind,
        origin,
        weight: 1.0,
        hybrid: None,
    }
}

fn target(level: u32, stats: Vec<StatTarget>) -> CraftTarget {
    CraftTarget {
        slot: None,
        item_class: Some("Ring".into()),
        base_type: Some("Iron Ring".into()),
        min_item_level: Some(level),
        stats,
        groups: Vec::new(),
        notes: Vec::new(),
        effects: Vec::new(),
    }
}

const LIFE: &str = "+# to maximum Life";
const FIRE: &str = "+#% to Fire Resistance";
const COLD: &str = "+#% to Cold Resistance";

fn rolled(t: &str, kind: StatKind, tier: Option<u32>) -> StatTarget {
    stat(t, kind, tier, StatOrigin::Rolled)
}

#[test]
fn the_catalog_lists_classes_and_bases() {
    let c = planner().catalog();
    assert!(c.classes.contains(&"Ring".to_string()));
    assert!(
        c.bases
            .iter()
            .any(|b| b.name == "Iron Ring" && b.class == "Ring")
    );
}

#[test]
fn the_pool_follows_the_base_and_the_item_level() {
    let p = planner();
    let low = p.mod_pool("Iron Ring", 10, &[]).unwrap();
    let life = low.iter().find(|m| m.template == LIFE).unwrap();
    // Tier 1 life needs item level 40.
    assert_eq!(
        (life.tiers, life.best_tier, life.affix),
        (2, 2, Affix::Prefix)
    );
    let high = p.mod_pool("Iron Ring", 50, &[]).unwrap();
    assert_eq!(
        high.iter().find(|m| m.template == LIFE).unwrap().best_tier,
        1
    );
    // Jewel-only mods and essence-only mods are not on a ring; desecrated ones are marked.
    assert!(!high.iter().any(|m| m.template.contains("Attack Speed")));
    assert!(high.iter().any(|m| m.desecrated));
    assert!(p.mod_pool("No Such Base", 50, &[]).is_none());
    // A desecrated mod above the item level is not offered.
    assert!(!low.iter().any(|m| m.template.contains("Ward")));
}

#[test]
fn a_sound_target_has_no_issues() {
    let t = target(
        50,
        vec![
            rolled(LIFE, StatKind::Prefix, Some(1)),
            rolled(FIRE, StatKind::Suffix, None),
        ],
    );
    assert_eq!(planner().validate_custom(&t), Vec::new());
}

#[test]
fn unknown_base_level_and_empty_targets_are_refused() {
    let p = planner();
    let mut t = target(50, vec![rolled(LIFE, StatKind::Prefix, None)]);
    t.base_type = Some("Nope".into());
    assert_eq!(p.validate_custom(&t), vec![CustomIssue::UnknownBase]);
    assert_eq!(
        p.validate_custom(&target(50, vec![])),
        vec![CustomIssue::NoStats]
    );
    let t = target(0, vec![rolled(LIFE, StatKind::Prefix, None)]);
    assert!(
        p.validate_custom(&t)
            .contains(&CustomIssue::ItemLevel { min: 1, max: 100 })
    );
}

#[test]
fn a_mod_the_base_cannot_roll_or_a_tier_the_level_denies_is_refused() {
    let p = planner();
    let t = target(
        50,
        vec![rolled("#% increased Attack Speed", StatKind::Suffix, None)],
    );
    assert!(matches!(
        p.validate_custom(&t)[..],
        [CustomIssue::NotInPool { .. }]
    ));
    let t = target(10, vec![rolled(LIFE, StatKind::Prefix, Some(1))]);
    assert_eq!(
        p.validate_custom(&t),
        vec![CustomIssue::TierUnreachable {
            template: LIFE.into(),
            best: 2
        }]
    );
}

#[test]
fn mods_of_one_group_exclude_each_other() {
    let t = target(
        50,
        vec![
            rolled(FIRE, StatKind::Suffix, None),
            rolled(FIRE, StatKind::Suffix, Some(2)),
        ],
    );
    assert_eq!(
        planner().validate_custom(&t),
        vec![CustomIssue::SameGroup {
            a: FIRE.into(),
            b: FIRE.into()
        }]
    );
}

#[test]
fn more_affixes_than_a_rare_holds_are_refused() {
    // A rare ring holds 3 suffixes: fire, cold, lightning and one more.
    let t = target(
        60,
        vec![
            rolled(FIRE, StatKind::Suffix, None),
            rolled(COLD, StatKind::Suffix, None),
            rolled("+#% to Lightning Resistance", StatKind::Suffix, None),
            stat(
                "#% of damage leeched as Life",
                StatKind::Suffix,
                None,
                StatOrigin::Desecrated,
            ),
        ],
    );
    let issues = planner().validate_custom(&t);
    assert!(
        issues.contains(&CustomIssue::TooMany {
            affix: Affix::Suffix,
            max: 3,
            have: 4
        }),
        "{issues:?}"
    );
}

#[test]
fn only_one_fractured_mod_is_allowed() {
    let t = target(
        50,
        vec![
            stat(LIFE, StatKind::Prefix, None, StatOrigin::Fractured),
            stat(FIRE, StatKind::Suffix, None, StatOrigin::Fractured),
        ],
    );
    assert!(
        planner()
            .validate_custom(&t)
            .contains(&CustomIssue::TooManyOrigin {
                origin: "fractured".into(),
                max: 1
            })
    );
}

#[test]
fn a_desecrated_mod_is_found_in_the_desecrated_pool() {
    let t = target(
        50,
        vec![
            rolled(LIFE, StatKind::Prefix, None),
            stat(
                "#% of damage leeched as Life",
                StatKind::Suffix,
                None,
                StatOrigin::Desecrated,
            ),
        ],
    );
    assert_eq!(planner().validate_custom(&t), Vec::new());
}

#[test]
fn a_regular_mod_marked_desecrated_is_not_in_the_desecrated_pool() {
    let t = target(
        50,
        vec![stat(LIFE, StatKind::Prefix, None, StatOrigin::Desecrated)],
    );
    assert_eq!(
        planner().validate_custom(&t),
        vec![CustomIssue::NotInPool {
            template: LIFE.into()
        }]
    );
    // And a desecrated-only mod marked as a plain roll is refused too.
    let t = target(
        50,
        vec![rolled(
            "#% of damage leeched as Life",
            StatKind::Suffix,
            None,
        )],
    );
    assert!(matches!(
        planner().validate_custom(&t)[..],
        [CustomIssue::NotInPool { .. }]
    ));
}

#[test]
fn the_size_of_a_custom_target_is_bounded() {
    let many = (0..17)
        .map(|_| rolled(LIFE, StatKind::Prefix, None))
        .collect();
    assert_eq!(
        planner().validate_custom(&target(50, many)),
        vec![CustomIssue::TooManyStats { max: 16 }]
    );
    let long = "x".repeat(201);
    assert_eq!(
        planner().validate_custom(&target(50, vec![rolled(&long, StatKind::Prefix, None)])),
        vec![CustomIssue::TooLong { max: 200 }]
    );
    let mut t = target(50, vec![rolled(LIFE, StatKind::Prefix, None)]);
    t.base_type = Some(long);
    assert_eq!(
        planner().validate_custom(&t),
        vec![CustomIssue::TooLong { max: 200 }]
    );
}

#[test]
fn runes_added_to_a_custom_item_extend_its_pool_and_caps() {
    use domain::ItemEffect;
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/synthetic_ops.json")).unwrap();
    data["mods"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "FooInfluenceEnergy1", "name": "Fooish", "affix": "suffix", "groups": ["Energy"],
            "text": "+# to maximum Energy", "tier": 1, "level": 1,
            "stats": [{"id": "maximum_energy", "min": 5, "max": 9}],
            "weights": [{"tag": "foo", "weight": 1}, {"tag": "default", "weight": 0}]
        }));
    let p = EnginePlanner::new(
        Engine::from_json(&data.to_string()).unwrap(),
        "synthetic test data",
    );
    assert_eq!(p.catalog().families, ["Foo"]);
    let rune = [ItemEffect::CanRoll {
        family: "Foo".into(),
    }];
    let plain = p.mod_pool("Iron Ring", 50, &[]).unwrap();
    let runed = p.mod_pool("Iron Ring", 50, &rune).unwrap();
    assert!(plain.iter().all(|m| m.template != "+# to maximum Energy"));
    assert!(runed.iter().any(|m| m.template == "+# to maximum Energy"));
    // The checks on the target use the same effects.
    let mut t = target(
        50,
        vec![stat(
            "+# to maximum Energy",
            StatKind::Suffix,
            None,
            StatOrigin::Rolled,
        )],
    );
    assert!(
        p.validate_custom(&t)
            .iter()
            .any(|i| matches!(i, CustomIssue::NotInPool { .. }))
    );
    t.effects = rune.to_vec();
    assert!(p.validate_custom(&t).is_empty());
}
