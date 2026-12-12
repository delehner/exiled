//! A real build code exported from Path of Building (PoE 2) for game version 0.5.0
//! (league "Runes of Aldur"). Identifiers were neutralised before committing: the
//! `<Import lastCharacterHash>` and every item `Unique ID:` are zeros, and the code was
//! re-encoded (same scheme: zlib + URL-safe base64). Everything else is as exported.

use build::{ConfigValue, decode};
use item_parser::{ModKind, Rarity};

const CODE: &str = include_str!("fixtures/real_0_5_0.code");

#[test]
fn decodes_real_build_header_and_tree() {
    let build = decode(CODE).expect("real build code");
    assert_eq!(build.level, Some(97));
    assert_eq!(build.class_name.as_deref(), Some("Mercenary"));
    assert_eq!(build.ascendancy.as_deref(), Some("Witchhunter"));
    // `targetVersion` is PoB's game family, not the patch; the tree version is the patch.
    assert_eq!(build.target_version.as_deref(), Some("0_1"));

    assert_eq!(build.tree.specs.len(), 1);
    let spec = build.active_tree_spec().expect("active spec");
    assert_eq!(spec.tree_version.as_deref(), Some("0_5"));
    assert_eq!(spec.class_id, Some(9));
    assert_eq!(spec.ascend_class_id, Some(2));
    assert_eq!(spec.nodes.len(), 130);
    assert_eq!(spec.nodes[..3], [58038, 58814, 38895]);
    assert_eq!(spec.jewel_sockets.len(), 7);
    for item_id in spec.jewel_sockets.values() {
        assert!(build.items.items.contains_key(item_id), "jewel {item_id}");
    }
    assert!(spec.url.is_some());
}

#[test]
fn decodes_real_build_skills() {
    let build = decode(CODE).expect("real build code");
    assert_eq!(build.skills.sets.len(), 1);
    let set = build.active_skill_set().expect("active skill set");
    assert_eq!(set.groups.len(), 15);
    assert_eq!(set.groups.iter().map(|g| g.gems.len()).sum::<usize>(), 55);

    let main = &set.groups[3];
    let names: Vec<_> = main.gems.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Galvanic Shards",
            "Arjun's Medal",
            "Rapid Attacks II",
            "Fork",
            "Double Barrel III",
            "Defy II",
        ]
    );
    assert_eq!(main.gems[0].level, Some(20));
    assert_eq!(main.gems[0].quality, Some(20));
    assert!(!main.gems[0].support);
    assert!(
        main.gems[1..]
            .iter()
            .all(|g| g.support && g.level == Some(1))
    );

    let from_item = &set.groups[13];
    assert_eq!(from_item.slot.as_deref(), Some("Amulet"));
    assert_eq!(from_item.gems[0].name, "Eternal Rage");

    // Non-gem skill with an empty `nameSpec`: the skill id stands in.
    let explode = &set.groups[14];
    assert_eq!(explode.label.as_deref(), Some("On Kill Monster Explosion"));
    assert_eq!(explode.gems[0].name, "EnemyExplode");
}

#[test]
fn every_real_item_parses() {
    let build = decode(CODE).expect("real build code");
    let items = &build.items;
    assert_eq!(items.items.len(), 25);
    let failed: Vec<_> = items
        .items
        .values()
        .filter(|i| i.parsed.is_none())
        .map(|i| i.id)
        .collect();
    assert!(failed.is_empty(), "items that did not parse: {failed:?}");
    // Neutralised identifiers (23 of the 25 items carry one).
    let ids: Vec<_> = items
        .items
        .values()
        .flat_map(|i| i.raw.lines())
        .filter_map(|l| l.strip_prefix("Unique ID: "))
        .collect();
    assert_eq!(ids.len(), 23);
    assert!(ids.iter().all(|id| id.bytes().all(|b| b == b'0')));

    let set = build.active_item_set().expect("active item set");
    assert_eq!(set.slots.len(), 15);

    // Rare crossbow: four rune lines (two "Bonded:"), one implicit, six explicits.
    let weapon = items.in_slot(set, "Weapon 1").expect("weapon");
    let crossbow = weapon.parsed.as_ref().expect("parsed");
    assert_eq!(crossbow.rarity, Rarity::Rare);
    assert_eq!(crossbow.name.as_deref(), Some("Onslaught Core"));
    assert_eq!(crossbow.base_type, "Gemini Crossbow");
    assert_eq!(crossbow.item_level, Some(86));
    assert_eq!(crossbow.quality, Some(20));
    assert_eq!(crossbow.requirements.level, Some(78));
    assert_eq!(crossbow.sockets.as_deref(), Some("S S S"));
    assert!(crossbow.corrupted);
    let count = |kind| crossbow.modifiers.iter().filter(|m| m.kind == kind).count();
    assert_eq!(count(ModKind::Rune), 4);
    assert_eq!(count(ModKind::Implicit), 1);
    assert_eq!(count(ModKind::Explicit), 6);
    let fractured = crossbow
        .modifiers
        .iter()
        .find(|m| m.fractured)
        .expect("fractured mod");
    assert_eq!(
        fractured.lines[0].text,
        "135% increased Elemental Damage with Attacks"
    );
    assert!(crossbow.modifiers.iter().any(|m| m.desecrated));

    // Unique ring with no requirement: no `Requires: Level 0`.
    let ring = items.in_slot(set, "Ring 2").expect("ring 2");
    let kalandra = ring.parsed.as_ref().expect("parsed");
    assert_eq!(kalandra.name.as_deref(), Some("Kalandra's Touch"));
    assert_eq!(kalandra.requirements.level, None);

    // Unique without an item level in PoB: the placeholder is cleared.
    let mageblood = items
        .items
        .values()
        .filter_map(|i| i.parsed.as_ref())
        .find(|p| p.name.as_deref() == Some("Mageblood"))
        .expect("Mageblood");
    assert_eq!(mageblood.item_level, None);
}

#[test]
fn decodes_real_build_config() {
    let build = decode(CODE).expect("real build code");
    let config = &build.config.sets[0];
    assert_eq!(config.inputs.len(), 19);
    assert_eq!(
        config.inputs.get("multiplierRage"),
        Some(&ConfigValue::Number(50.0))
    );
    assert_eq!(
        config.inputs.get("buffOnslaught"),
        Some(&ConfigValue::Boolean(true))
    );
}

#[test]
fn summarizes_real_build() {
    let build = decode(CODE).expect("real build code");
    assert_eq!(build.main_socket_group, Some(2));
    let summary = build.summary();
    assert_eq!(summary.class_name.as_deref(), Some("Mercenary"));
    assert_eq!(summary.ascendancy.as_deref(), Some("Witchhunter"));
    assert_eq!(summary.level, Some(97));
    assert_eq!(summary.main_skill.as_deref(), Some("Sorcery Ward"));
    assert_eq!(summary.skill_groups.len(), 15);
    assert!(summary.skill_groups[1].main);
    assert_eq!(
        summary.skill_groups.iter().filter(|g| g.main).count(),
        1,
        "one main group"
    );
    let galvanic = &summary.skill_groups[3];
    assert_eq!(galvanic.skills, ["Galvanic Shards"]);
    assert_eq!(galvanic.supports.len(), 5);

    // 15 equipped slots, but the swap weapon is the main weapon: 14 items.
    let equipment = &summary.equipment;
    assert_eq!(equipment.len(), 14);
    assert_eq!(equipment[0].slots, ["Weapon 1", "Weapon 1 Swap"]);
    assert_eq!(equipment[0].name, "Onslaught Core");
    let slots: Vec<&str> = equipment.iter().map(|e| e.slots[0].as_str()).collect();
    assert_eq!(
        slots,
        [
            "Weapon 1",
            "Helmet",
            "Body Armour",
            "Gloves",
            "Boots",
            "Amulet",
            "Ring 1",
            "Ring 2",
            "Belt",
            "Flask 1",
            "Flask 2",
            "Charm 1",
            "Charm 2",
            "Charm 3",
        ]
    );
    assert!(equipment.iter().all(|e| e.item.is_some()));
}

#[test]
fn captured_gear_goes_on_top_of_an_imported_build_and_nothing_else_changes() {
    let build = decode(CODE).expect("real build code");
    let before = build.equipped_items();
    assert!(before.len() > 3);

    // No gear: the same build.
    let same = build.clone().with_equipment(&[], &[]);
    assert_eq!(same.equipped_items(), before);
    assert_eq!(same.profile(), build.profile());

    // One captured helmet replaces the build's helmet; the other slots, the tree and the
    // skills stay.
    let helmet = item_parser::parse(
        "Item Class: Helmets\nRarity: Rare\nDoom Crown\nIron Hat\n--------\nItem Level: 80\n",
    )
    .expect("helmet");
    let over = build
        .clone()
        .with_equipment(&[("Helmet".to_string(), helmet)], &[]);
    let after = over.equipped_items();
    assert_eq!(after.len(), before.len());
    let slot = |items: &[build::EquippedItem], s: &str| {
        items
            .iter()
            .find(|e| e.slots[0] == s)
            .map(|e| e.name.clone())
    };
    assert_eq!(slot(&after, "Helmet").as_deref(), Some("Doom Crown"));
    for s in ["Body Armour", "Boots", "Weapon 1"] {
        assert_eq!(slot(&after, s), slot(&before, s), "{s}");
    }
    assert_eq!(over.tree, build.tree);
    assert_eq!(over.skills, build.skills);
}
