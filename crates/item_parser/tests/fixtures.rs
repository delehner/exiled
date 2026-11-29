use item_parser::{ModKind, ParseError, Rarity, parse};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn rare_bow_advanced() {
    let item = parse(&fixture("rare_bow_advanced")).unwrap();
    assert_eq!(item.item_class.as_deref(), Some("Bows"));
    assert_eq!(item.rarity, Rarity::Rare);
    assert_eq!(item.name.as_deref(), Some("Gale Song"));
    assert_eq!(item.base_type, "Dualstring Bow");
    assert_eq!(item.item_level, Some(78));
    assert_eq!(item.quality, Some(12));
    assert_eq!(item.requirements.level, Some(60));
    assert_eq!(item.requirements.dex, Some(128));
    assert!(item.advanced);

    let phys = item
        .properties
        .iter()
        .find(|p| p.name == "Physical Damage")
        .unwrap();
    assert_eq!(phys.value, "41-77");
    assert!(phys.augmented);
    let ele = item
        .properties
        .iter()
        .find(|p| p.name == "Elemental Damage")
        .unwrap();
    assert_eq!(ele.value, "18-31 (fire), 4-66 (lightning)");

    let prefixes: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Prefix)
        .collect();
    let suffixes: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Suffix)
        .collect();
    assert_eq!(prefixes.len(), 3);
    assert_eq!(suffixes.len(), 2);

    // Hybrid prefix: two lines under one header.
    let robust = prefixes
        .iter()
        .find(|m| m.name.as_deref() == Some("Robust"))
        .unwrap();
    assert_eq!(robust.tier, Some(3));
    assert_eq!(robust.tags, ["Damage", "Physical", "Attack"]);
    assert_eq!(robust.lines.len(), 2);
    assert_eq!(robust.lines[0].template, "#% increased Physical Damage");
    assert_eq!(robust.lines[1].text, "+88 to Accuracy Rating");
    assert_eq!(robust.lines[1].values[0].min, Some(77.0));
}

#[test]
fn magic_item_keeps_full_name_as_base() {
    let item = parse(&fixture("magic_mace_advanced")).unwrap();
    assert_eq!(item.rarity, Rarity::Magic);
    assert_eq!(item.name, None);
    assert_eq!(item.base_type, "Humming Forge Maul of the Bear");
    assert_eq!(item.modifiers.len(), 2);
    assert_eq!(item.modifiers[1].lines[0].template, "+# to Strength");
}

#[test]
fn unique_ignores_flavour_text() {
    let item = parse(&fixture("unique_focus_advanced")).unwrap();
    assert_eq!(item.rarity, Rarity::Unique);
    assert_eq!(item.name.as_deref(), Some("Whisper of the Tide"));
    assert_eq!(item.modifiers.len(), 3);
    assert!(item.modifiers.iter().all(|m| m.kind == ModKind::Unique));
    assert_eq!(item.modifiers[2].lines[0].values[0].min, None);
}

#[test]
fn simple_text_splits_implicit_and_explicit() {
    let item = parse(&fixture("rare_ring_simple")).unwrap();
    assert!(!item.advanced);
    assert_eq!(item.requirements.level, Some(52));

    let implicit: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Implicit)
        .collect();
    assert_eq!(implicit.len(), 1);
    assert_eq!(implicit[0].lines[0].text, "+24% to Cold Resistance");

    let explicit: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Explicit)
        .collect();
    assert_eq!(explicit.len(), 4);
    assert_eq!(explicit[0].lines[0].template, "+# to maximum Life");
    assert_eq!(explicit[0].lines[0].values[0].value, 68.0);
}

#[test]
fn rune_desecrated_and_fractured_markers() {
    let item = parse(&fixture("crossbow_marked_advanced")).unwrap();
    assert_eq!(item.sockets.as_deref(), Some("S S"));
    assert_eq!(item.requirements.str, Some(81));
    assert_eq!(item.requirements.dex, Some(81));

    let rune = item
        .modifiers
        .iter()
        .find(|m| m.kind == ModKind::Rune)
        .unwrap();
    assert_eq!(rune.lines[0].text, "30% increased Physical Damage");

    let implicit = item
        .modifiers
        .iter()
        .find(|m| m.kind == ModKind::Implicit)
        .unwrap();
    assert_eq!(
        implicit.lines[0].text,
        "Grenade Skills Fire an additional Projectile"
    );

    let gleaming = item
        .modifiers
        .iter()
        .find(|m| m.name.as_deref() == Some("Gleaming"))
        .unwrap();
    assert!(gleaming.desecrated);
    assert_eq!(gleaming.lines[0].text, "Adds 21 to 39 Physical Damage");

    let celebration = item
        .modifiers
        .iter()
        .find(|m| m.name.as_deref() == Some("of Celebration"))
        .unwrap();
    assert!(celebration.fractured);
    assert_eq!(celebration.tier, None);
}

#[test]
fn corrupted_waystone_with_note() {
    let item = parse(&fixture("waystone_advanced")).unwrap();
    assert_eq!(item.waystone_tier, Some(15));
    assert!(item.corrupted);
    assert_eq!(item.note.as_deref(), Some("~price 3 exalted"));
    assert_eq!(item.modifiers.len(), 2);
    assert_eq!(
        item.modifiers[0].lines[0].text,
        "Area has patches of Ignited Ground"
    );
    let pack = item
        .properties
        .iter()
        .find(|p| p.name == "Pack Size")
        .unwrap();
    assert_eq!(pack.value, "+21%");
}

#[test]
fn currency_stack() {
    let item = parse(&fixture("currency_stack")).unwrap();
    assert_eq!(item.rarity, Rarity::Currency);
    assert_eq!(item.base_type, "Exalted Orb");
    let stack = item.stack_size.unwrap();
    assert_eq!((stack.current, stack.max), (7, 20));
    assert!(item.modifiers.is_empty());
}

#[test]
fn normal_item() {
    let item = parse(&fixture("normal_helmet")).unwrap();
    assert_eq!(item.rarity, Rarity::Normal);
    assert_eq!(item.base_type, "Expert Warrior Greathelm");
    assert_eq!(item.quality, Some(7));
    assert_eq!(item.requirements.str, Some(151));
    assert!(item.modifiers.is_empty());
}

#[test]
fn unidentified_rare_has_no_mods() {
    let item = parse(&fixture("unidentified_rare")).unwrap();
    assert!(item.unidentified);
    assert_eq!(item.name, None);
    assert_eq!(item.base_type, "Expert Hexer's Robe");
    assert!(item.modifiers.is_empty());
}

#[test]
fn legacy_requirements_block() {
    let item = parse(&fixture("legacy_requirements")).unwrap();
    assert_eq!(item.requirements.level, Some(45));
    assert_eq!(item.requirements.str, Some(78));
    assert_eq!(item.modifiers.len(), 2);
}

#[test]
fn windows_line_endings() {
    let crlf = fixture("rare_bow_advanced").replace('\n', "\r\n");
    let lf = parse(&fixture("rare_bow_advanced")).unwrap();
    assert_eq!(parse(&crlf).unwrap(), lf);
}

#[test]
fn rejects_non_item_text() {
    assert_eq!(parse(""), Err(ParseError::Empty));
    assert_eq!(parse("   \n\n"), Err(ParseError::Empty));
    assert_eq!(parse("hunter2"), Err(ParseError::MissingRarity));
    assert_eq!(
        parse("Rarity: Rare\n--------\nItem Level: 3"),
        Err(ParseError::MissingBaseType)
    );
}

#[test]
fn serializes_to_json() {
    let item = parse(&fixture("rare_ring_simple")).unwrap();
    let json = serde_json::to_value(&item).unwrap();
    assert_eq!(json["rarity"], "rare");
    assert_eq!(json["modifiers"][0]["kind"], "implicit");
}
