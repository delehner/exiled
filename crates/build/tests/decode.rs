//! Decodes the synthetic fixture after encoding it the way PoB does
//! (`common.base64.encode(Deflate(xml)):gsub("+","-"):gsub("/","_")`).

use std::io::Write;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use build::{ConfigValue, DecodeError, decode, parse_xml};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use item_parser::{ModKind, Rarity};

const SYNTHETIC: &str = include_str!("fixtures/synthetic_witch.xml");

fn encode(xml: &str) -> String {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(xml.as_bytes()).expect("write to Vec");
    URL_SAFE.encode(enc.finish().expect("finish to Vec"))
}

#[test]
fn decodes_synthetic_build() {
    let build = decode(&encode(SYNTHETIC)).expect("valid build code");

    assert_eq!(build.level, Some(92));
    assert_eq!(build.class_name.as_deref(), Some("Witch"));
    assert_eq!(build.ascendancy.as_deref(), Some("Infernalist"));
    assert_eq!(build.target_version.as_deref(), Some("0_1"));

    // Tree
    assert_eq!(build.tree.specs.len(), 2);
    let spec = build.active_tree_spec().expect("active spec");
    assert_eq!(spec.title.as_deref(), Some("Endgame"));
    assert_eq!(spec.tree_version.as_deref(), Some("0_5"));
    assert_eq!(spec.nodes, [4739, 10364, 44683, 55193, 61834]);
    assert_eq!(spec.ascend_class_id, Some(1));
    assert_eq!(
        spec.weapon_sets.get(&1).map(Vec::as_slice),
        Some(&[44683][..])
    );
    assert_eq!(spec.jewel_sockets.len(), 1, "empty sockets are skipped");
    assert_eq!(spec.jewel_sockets.get(&61834), Some(&3));
    assert!(spec.url.as_deref().is_some_and(|u| u.ends_with("/BBBB")));

    // Skills
    assert_eq!(build.skills.sets.len(), 2);
    let set = build.active_skill_set().expect("active skill set");
    assert_eq!(set.title.as_deref(), Some("Mapping"));
    let main = &set.groups[0];
    assert!(main.enabled);
    assert_eq!(main.main_active_skill, Some(1));
    let names: Vec<_> = main.gems.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Fireball", "Focused Curse"]);
    assert_eq!(main.gems[0].level, Some(20));
    assert_eq!(main.gems[0].quality, Some(20));
    assert!(main.gems[0].enabled && !main.gems[0].support);
    assert!(!main.gems[1].enabled && main.gems[1].support);
    let item_group = &set.groups[1];
    assert!(!item_group.enabled);
    assert_eq!(item_group.slot.as_deref(), Some("Weapon 1"));
    assert_eq!(item_group.main_active_skill, None, "\"nil\" is absent");
    assert!(
        item_group.gems[0].enabled,
        "missing `enabled` means enabled"
    );

    // Items
    assert_eq!(build.items.items.len(), 4);
    let items = &build.items;
    let active = build.active_item_set().expect("active item set");
    let slots: Vec<_> = active.slots.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        slots,
        ["Ring 1", "Ring 2", "Body Armour"],
        "empty slots are skipped"
    );

    let ring = items.in_slot(active, "Ring 1").expect("ring");
    assert!(ring.raw.starts_with("Rarity: RARE\nDoom Coil\nGold Ring"));
    let parsed = ring.parsed.as_ref().expect("rare ring parses");
    assert_eq!(parsed.rarity, Rarity::Rare);
    assert_eq!(parsed.name.as_deref(), Some("Doom Coil"));
    assert_eq!(parsed.item_level, Some(82));
    assert!(parsed.corrupted);
    assert_eq!(parsed.modifiers.len(), 4);
    assert_eq!(parsed.modifiers[0].kind, ModKind::Implicit);
    assert!(parsed.modifiers[2].fractured);

    let unique = items.in_slot(active, "Ring 2").expect("unique");
    let parsed = unique.parsed.as_ref().expect("unique parses");
    assert_eq!(parsed.rarity, Rarity::Unique);
    assert_eq!(parsed.item_level, None, "placeholder item level is cleared");
    let lines: Vec<_> = parsed
        .modifiers
        .iter()
        .flat_map(|m| m.lines.iter().map(|l| l.text.as_str()))
        .collect();
    assert_eq!(
        lines.len(),
        2,
        "only the selected variant is kept: {lines:?}"
    );
    assert!(lines[1].contains("(20-30) to Strength"));

    let garbage = items.items.get(&3).expect("item 3");
    assert_eq!(garbage.raw, "This is not PoB item text");
    assert!(
        garbage.parsed.is_none(),
        "raw text is kept when parsing fails"
    );

    let robe = items.in_slot(active, "Body Armour").expect("robe");
    let parsed = robe.parsed.as_ref().expect("normal robe parses");
    assert_eq!(parsed.rarity, Rarity::Normal);
    assert_eq!(parsed.base_type, "Simple Robe");
    assert!(
        robe.raw.starts_with("Rarity: NORMAL"),
        "ModRange is not text"
    );

    // Config
    let config = &build.config.sets[0];
    assert_eq!(build.config.active_config_set, Some(1));
    assert_eq!(
        config.inputs.get("enemyIsBoss"),
        Some(&ConfigValue::String("Pinnacle".into()))
    );
    assert_eq!(
        config.inputs.get("conditionStationary"),
        Some(&ConfigValue::Boolean(true))
    );
    assert_eq!(
        config.inputs.get("multiplierPowerCharge"),
        Some(&ConfigValue::Number(3.0))
    );
    assert_eq!(config.inputs.len(), 3, "placeholders are not inputs");
}

#[test]
fn accepts_standard_alphabet_whitespace_and_missing_padding() {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(SYNTHETIC.as_bytes()).expect("write to Vec");
    let standard = STANDARD.encode(enc.finish().expect("finish to Vec"));
    let wrapped: String = standard
        .trim_end_matches('=')
        .as_bytes()
        .chunks(76)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("\r\n");
    let build = decode(&format!("  {wrapped}\n")).expect("lenient decode");
    assert_eq!(build.level, Some(92));
}

#[test]
fn build_serializes_to_json() {
    let build = parse_xml(SYNTHETIC).expect("valid XML");
    let json = serde_json::to_value(&build).expect("serializes");
    assert_eq!(json["class_name"], "Witch");
    assert_eq!(
        json["config"]["sets"][0]["inputs"]["multiplierPowerCharge"],
        3.0
    );
}

#[test]
fn legacy_skills_without_skill_sets() {
    let xml = r#"<PathOfBuilding2><Build level="1"/>
        <Skills><Skill enabled="true"><Gem nameSpec="Spark" level="1" quality="0"/></Skill></Skills>
        </PathOfBuilding2>"#;
    let build = parse_xml(xml).expect("valid XML");
    let set = build.active_skill_set().expect("implicit set");
    assert_eq!(set.groups[0].gems[0].name, "Spark");
}

#[test]
fn minimal_build_has_empty_sections() {
    let build = parse_xml("<PathOfBuilding2><Build/></PathOfBuilding2>").expect("valid XML");
    assert_eq!(build.level, None);
    assert!(build.tree.specs.is_empty());
    assert!(build.active_item_set().is_none());
}

#[test]
fn rejects_poe1_build() {
    let err = decode(&encode(
        "<PathOfBuilding><Build level=\"90\"/></PathOfBuilding>",
    ))
    .expect_err("PoE 1 root");
    assert!(matches!(err, DecodeError::WrongRoot(ref r) if r == "PathOfBuilding"));
}

#[test]
fn rejects_missing_build_element() {
    let err = parse_xml("<PathOfBuilding2><Tree/></PathOfBuilding2>").expect_err("no Build");
    assert!(matches!(err, DecodeError::MissingBuild));
}

#[test]
fn rejects_malformed_xml() {
    let err = decode(&encode("<PathOfBuilding2><Build>")).expect_err("unclosed");
    assert!(matches!(err, DecodeError::Xml(_)));
}

#[test]
fn rejects_dtd_entities() {
    let xml = r#"<?xml version="1.0"?><!DOCTYPE lolz [<!ENTITY lol "lol">]>
        <PathOfBuilding2><Build className="&lol;"/></PathOfBuilding2>"#;
    assert!(matches!(parse_xml(xml), Err(DecodeError::Xml(_))));
}

#[test]
fn rejects_malformed_numbers() {
    let err = parse_xml(r#"<PathOfBuilding2><Build level="ninety"/></PathOfBuilding2>"#)
        .expect_err("bad level");
    assert!(matches!(
        err,
        DecodeError::InvalidAttribute {
            attribute: "level",
            ..
        }
    ));

    let xml = r#"<PathOfBuilding2><Build/><Tree activeSpec="1">
        <Spec nodes="1,two,3"/></Tree></PathOfBuilding2>"#;
    let err = parse_xml(xml).expect_err("bad node id");
    assert!(matches!(
        err,
        DecodeError::InvalidAttribute { attribute: "nodes", ref element, .. } if element == "Spec"
    ));
}

#[test]
fn malformed_secondary_gem_fields_are_absent() {
    let xml = r#"<PathOfBuilding2><Build/><Skills><SkillSet id="1">
        <Skill enabled="true" mainActiveSkill="x"><Gem nameSpec="Spark" level="20a" quality="q"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
    let build = parse_xml(xml).expect("lenient gem fields");
    let group = &build.skills.sets[0].groups[0];
    assert_eq!(group.main_active_skill, None);
    assert_eq!(group.gems[0].level, None);
    assert_eq!(group.gems[0].quality, None);
}

#[test]
fn summary_of_synthetic_build() {
    let build = decode(&encode(SYNTHETIC)).expect("valid build code");
    assert_eq!(build.main_socket_group, Some(1));
    let summary = build.summary();
    assert!(summary.skill_groups[0].main);
    assert!(summary.main_skill.is_some());
    assert!(!summary.equipment.is_empty());
}

#[test]
fn summary_without_skills_or_items_is_empty() {
    let build =
        parse_xml(r#"<PathOfBuilding2><Build level="1" mainSocketGroup="5"/></PathOfBuilding2>"#)
            .expect("minimal build");
    let summary = build.summary();
    assert_eq!(summary.main_skill, None);
    assert!(summary.skill_groups.is_empty());
    assert!(summary.equipment.is_empty());
}

#[test]
fn decode_errors_have_codes_for_the_overlay() {
    let empty = build::decode("").unwrap_err();
    assert_eq!(empty.text().code, "build_empty");
    let bad = build::decode("!!!not base64!!!").unwrap_err();
    assert_eq!(bad.text().code, "build_base64");
    let long = build::decode(&"A".repeat(build::MAX_CODE_LEN + 1)).unwrap_err();
    let text = long.text();
    assert_eq!(text.code, "build_too_long");
    assert_eq!(text.params["limit"], build::MAX_CODE_LEN.to_string());
}
