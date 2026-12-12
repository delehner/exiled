//! The converter on the real PoB 2 export (`crates/build/tests/fixtures/real_0_5_0.code`),
//! checked against GGG's documented `.build` fields (Build Planner, version 1).
//!
//! The offline tests use SYNTHETIC game data (made-up node ids and a few gem rows shaped
//! like the game's); `real_code_ids_exist_in_the_1_0_data` checks every written id against
//! the generated 1.0 data and GGG's passive tree:
//! `EXILED_BUILD_EXPORT_DATA=<build-export-….json> EXILED_PASSIVE_TREE=<passive-tree-….json>
//! cargo test -p build_export -- --ignored`.

use std::collections::BTreeSet;

use build_export::data::{Ascendancy, Gem};
use build_export::{ExportData, Manifest, TreePassive, export};
use serde_json::Value;

const CODE: &str = include_str!("../../build/tests/fixtures/real_0_5_0.code");
const MANIFEST: &str = include_str!("../../../data/build-export/manifest.json");

fn real_build() -> build::Build {
    build::decode(CODE).expect("the real fixture decodes")
}

fn gem(id: &str, name: &str, effects: &[&str]) -> Gem {
    Gem {
        id: id.into(),
        name: name.into(),
        effects: effects.iter().map(|e| e.to_string()).collect(),
    }
}

/// SYNTHETIC data: a few gems of the fixture (ids shaped like the game's), the
/// ascendancies, inventories and one unique name.
fn synthetic_data() -> ExportData {
    ExportData {
        schema: 1,
        game_version: "test".into(),
        source: "synthetic".into(),
        gems: vec![
            gem(
                "Metadata/Items/Gem/SkillGemGalvanicShards",
                "Galvanic Shards",
                &["GalvanicShardsAmmoPlayer"],
            ),
            gem(
                "Metadata/Items/Gems/SupportGemFork",
                "Fork",
                &["SupportForkPlayer"],
            ),
            gem(
                "Metadata/Items/Gems/SkillGemHeraldOfThunder",
                "Herald of Thunder",
                &["HeraldOfThunderPlayer"],
            ),
        ],
        ascendancies: vec![Ascendancy {
            id: "Mercenary2".into(),
            name: "Witchhunter".into(),
        }],
        inventories: ["Amulet1", "BodyArmour1", "Helm1", "Weapon1"]
            .map(String::from)
            .to_vec(),
        unique_names: vec!["Constricting Command".into()],
    }
}

/// SYNTHETIC tree: every node is known, as "node<id>"; node 0 has no game id.
fn synthetic_tree(id: u32) -> Option<TreePassive> {
    (id != 0).then(|| TreePassive {
        game_id: format!("node{id}"),
        ascendancy: None,
    })
}

fn keys(v: &Value) -> BTreeSet<&str> {
    v.as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect()
}

fn subset(v: &Value, allowed: &[&str], required: &[&str], what: &str) {
    let keys = keys(v);
    for k in &keys {
        assert!(
            allowed.contains(k),
            "{what}: field `{k}` is not in GGG's docs"
        );
    }
    for k in required {
        assert!(keys.contains(k), "{what}: required field `{k}` missing");
    }
}

fn level_interval_ok(v: &Value) -> bool {
    match v.get("level_interval") {
        None => true,
        Some(Value::Number(n)) => n.as_u64().is_some(),
        Some(Value::Array(a)) => a.iter().all(|n| n.as_u64().is_some()),
        _ => false,
    }
}

fn string_or_absent(v: &Value, key: &str) -> bool {
    v.get(key).is_none_or(Value::is_string)
}

/// Checks a `.build` file against GGG's "Build Planner (PoE2 only)", version 1: the
/// fields of `Build`, `BuildPassive`, `BuildSkill`, `BuildSupport` and
/// `BuildInventorySlot`, their types, and the ones that are required.
fn assert_ggg_shape(file: &Value) {
    subset(
        file,
        &[
            "name",
            "author",
            "link",
            "description",
            "ascendancy",
            "passives",
            "skills",
            "inventory_slots",
        ],
        &["name"],
        "Build",
    );
    assert!(file["name"].is_string());
    for key in ["author", "link", "description", "ascendancy"] {
        assert!(string_or_absent(file, key), "Build.{key} is a string");
    }
    for p in file["passives"].as_array().expect("passives[]") {
        if p.is_string() {
            continue;
        }
        subset(
            p,
            &["id", "level_interval", "weapon_set", "additional_text"],
            &["id"],
            "BuildPassive",
        );
        assert!(p["id"].is_string());
        assert!(level_interval_ok(p));
        if let Some(w) = p.get("weapon_set") {
            assert!(w.as_u64().is_some_and(|w| w <= 2), "weapon_set 0..=2");
        }
        assert!(string_or_absent(p, "additional_text"));
    }
    for s in file["skills"].as_array().expect("skills[]") {
        if s.is_string() {
            continue;
        }
        subset(
            s,
            &["id", "level_interval", "additional_text", "support_skills"],
            &["id"],
            "BuildSkill",
        );
        assert!(
            s["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("Metadata/"))
        );
        assert!(level_interval_ok(s));
        assert!(string_or_absent(s, "additional_text"));
        for sup in s
            .get("support_skills")
            .map(|v| v.as_array().expect("support_skills[]").clone())
            .unwrap_or_default()
        {
            if sup.is_string() {
                continue;
            }
            subset(
                &sup,
                &["id", "level_interval", "additional_text"],
                &["id"],
                "BuildSupport",
            );
            assert!(
                sup["id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("Metadata/"))
            );
            assert!(level_interval_ok(&sup));
            assert!(string_or_absent(&sup, "additional_text"));
        }
    }
    for slot in file["inventory_slots"]
        .as_array()
        .expect("inventory_slots[]")
    {
        subset(
            slot,
            &[
                "inventory_id",
                "slot_x",
                "slot_y",
                "level_interval",
                "unique_name",
                "additional_text",
            ],
            &["inventory_id"],
            "BuildInventorySlot",
        );
        assert!(slot["inventory_id"].is_string());
        for k in ["slot_x", "slot_y"] {
            assert!(slot.get(k).is_none_or(|v| v.as_u64().is_some()));
        }
        assert!(level_interval_ok(slot));
        assert!(string_or_absent(slot, "unique_name"));
        assert!(string_or_absent(slot, "additional_text"));
    }
}

#[test]
fn real_code_to_the_documented_build_shape() {
    let build = real_build();
    let data = synthetic_data();
    let out = export(
        &build,
        "Witchhunter Galvanic Shards",
        synthetic_tree,
        Some(&data),
    );
    let json: Value = serde_json::from_str(&out.to_json()).unwrap();
    assert_ggg_shape(&json);

    assert_eq!(json["name"], "Witchhunter Galvanic Shards");
    assert_eq!(json["ascendancy"], "Mercenary2");

    // Every allocated node of the active spec, once, with its weapon set.
    let spec = build.active_tree_spec().unwrap();
    let nodes: BTreeSet<u32> = spec.nodes.iter().copied().collect();
    assert_eq!(out.file.passives.len(), nodes.len());
    assert_eq!(out.report.passives as usize, nodes.len());
    assert_eq!(out.report.passives_skipped, 0);
    for (set, ids) in &spec.weapon_sets {
        for id in ids {
            let p = out
                .file
                .passives
                .iter()
                .find(|p| p.id == format!("node{id}"))
                .unwrap();
            assert_eq!(p.weapon_set, *set);
        }
    }

    // Only gems the data knows; the rest are counted, never written.
    let skills = json["skills"].as_array().unwrap();
    let galvanic = skills
        .iter()
        .find(|s| s["id"] == "Metadata/Items/Gem/SkillGemGalvanicShards")
        .expect("Galvanic Shards");
    assert_eq!(galvanic["additional_text"], "Level 20, 20% Quality");
    assert_eq!(
        galvanic["support_skills"],
        serde_json::json!([{ "id": "Metadata/Items/Gems/SupportGemFork" }])
    );
    assert!(
        skills
            .iter()
            .any(|s| s["id"] == "Metadata/Items/Gems/SkillGemHeraldOfThunder")
    );
    assert_eq!(skills.len(), 2);
    assert_eq!(out.report.gems, 3);
    assert!(out.report.gems_skipped > 40, "{:?}", out.report);
    // Sorcery Ward from the tree, the amulet's skill and PoB's "On Kill Monster Explosion".
    assert_eq!(out.report.granted, 3);

    // Slots: only inventories the data has; the unique's name only when the game has it.
    let slots = json["inventory_slots"].as_array().unwrap();
    let ids: Vec<&str> = slots
        .iter()
        .map(|s| s["inventory_id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&"Weapon1") && ids.contains(&"Helm1"),
        "{ids:?}"
    );
    let helm = slots.iter().find(|s| s["inventory_id"] == "Helm1").unwrap();
    assert_eq!(helm["unique_name"], "Constricting Command");
    let text = helm["additional_text"].as_str().unwrap();
    assert!(
        text.starts_with("<rgb(175,96,37)>{<b>{Constricting Command\nRunemastered Viper Cap}}\n"),
        "{text}"
    );
    let weapon = slots
        .iter()
        .find(|s| s["inventory_id"] == "Weapon1")
        .unwrap();
    assert!(weapon.get("unique_name").is_none());
    assert!(out.report.slots_skipped > 0);
    assert!(!out.report.no_game_data);
    assert!(!out.report.ascendancy_skipped);
}

#[test]
fn without_game_data_only_passives_are_written() {
    let build = real_build();
    let out = export(&build, "x", synthetic_tree, None);
    assert!(out.report.no_game_data);
    assert!(!out.file.passives.is_empty());
    assert!(out.file.skills.is_empty());
    assert!(out.file.inventory_slots.is_empty());
    assert!(out.report.gems_skipped > 0 && out.report.slots_skipped > 0);
    // No ascendancy node in the synthetic tree and no table to look the name up.
    assert_eq!(out.file.ascendancy, None);
    assert!(out.report.ascendancy_skipped);
    assert_ggg_shape(&serde_json::from_str(&out.to_json()).unwrap());
}

#[test]
fn unknown_passives_are_skipped_and_counted() {
    let build = real_build();
    let out = export(&build, "x", |_| None, Some(&synthetic_data()));
    assert!(out.file.passives.is_empty());
    assert!(out.report.passives_skipped > 100);
    assert!(out.report.skipped() >= out.report.passives_skipped);
}

#[test]
fn ascendancy_from_the_tree_nodes_when_the_name_is_unknown() {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Mercenary" ascendClassName="Renamed"/>
        <Tree><Spec nodes="1,2"/></Tree></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let tree = |id: u32| {
        Some(TreePassive {
            game_id: format!("n{id}"),
            ascendancy: (id == 2).then(|| "Mercenary2".to_string()),
        })
    };
    let out = export(&build, "x", tree, Some(&synthetic_data()));
    assert_eq!(out.file.ascendancy.as_deref(), Some("Mercenary2"));
    // An ascendancy the game's table lacks is never written.
    let tree = |id: u32| {
        Some(TreePassive {
            game_id: format!("n{id}"),
            ascendancy: Some("Nope9".to_string()),
        })
    };
    let out = export(&build, "x", tree, Some(&synthetic_data()));
    assert_eq!(out.file.ascendancy, None);
    assert!(out.report.ascendancy_skipped);
}

#[test]
fn a_shared_effect_picks_the_gem_by_name() {
    // The game's penetration supports share one granted effect.
    let data = ExportData {
        gems: vec![
            gem(
                "Metadata/Items/Gems/SupportGemColdPenetration",
                "Cold Penetration",
                &["SupportElementalPenetrationPlayer"],
            ),
            gem(
                "Metadata/Items/Gems/SupportGemFirePenetration",
                "Fire Penetration",
                &["SupportElementalPenetrationPlayer"],
            ),
            gem(
                "Metadata/Items/Gems/SkillGemFireball",
                "Fireball",
                &["FireballPlayer"],
            ),
        ],
        ..synthetic_data()
    };
    let xml = r#"<PathOfBuilding2><Build level="10" className="Witch"/>
        <Skills activeSkillSet="1"><SkillSet id="1">
          <Skill enabled="true" mainActiveSkill="1">
            <Gem nameSpec="Fireball" skillId="FireballPlayer" gemId="Metadata/Items/Gems/SkillGemFireball" level="5"/>
            <Gem nameSpec="Cold Penetration" skillId="SupportElementalPenetrationPlayer" gemId="Metadata/Items/Gems/SupportGemColdPenetration" level="1"/>
            <Gem nameSpec="Mystery" skillId="SupportElementalPenetrationPlayer" gemId="Metadata/Items/Gems/SupportGemUnknown" level="1"/>
          </Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let out = export(&build, "x", synthetic_tree, Some(&data));
    assert_eq!(out.file.skills.len(), 1);
    let skill = &out.file.skills[0];
    assert_eq!(skill.id, "Metadata/Items/Gems/SkillGemFireball");
    assert_eq!(skill.additional_text.as_deref(), Some("Level 5"));
    let ids: Vec<&str> = skill.support_skills.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["Metadata/Items/Gems/SupportGemColdPenetration"]);
    // Level 1 support without quality: no hint (PoB).
    assert_eq!(skill.support_skills[0].additional_text, None);
    assert_eq!(out.report.gems_skipped, 1);
}

#[test]
fn committed_manifest_is_valid() {
    let m = Manifest::from_json(MANIFEST).unwrap();
    assert!(
        m.file
            .starts_with(&format!("build-export-{}-", m.game_version))
    );
    assert!(m.file.contains(&m.sha256[..12]));
    assert_eq!(m.sha256.len(), 64);
    assert!(
        m.url()
            .starts_with("https://exiledoverlay.com/updates/data/build-export/")
    );
    assert!(m.game_version.starts_with("1."), "the 1.0 data");
}

#[test]
fn data_is_checked_against_the_manifest() {
    let bytes = synthetic_data().to_bytes().unwrap();
    let m = Manifest {
        sha256: build_export::data::sha256_hex(&bytes),
        ..Manifest::from_json(MANIFEST).unwrap()
    };
    assert!(ExportData::from_verified_bytes(&bytes, &m).is_ok());
    let mut other = bytes.clone();
    other.insert(0, b' ');
    assert!(ExportData::from_verified_bytes(&other, &m).is_err());
}

/// Every id written for the real build exists in the 1.0 data: passives in GGG's tree
/// export, gems, ascendancy, inventories and unique names in the game's tables.
#[test]
#[ignore = "needs the generated 1.0 files (EXILED_BUILD_EXPORT_DATA, EXILED_PASSIVE_TREE)"]
fn real_code_ids_exist_in_the_1_0_data() {
    let manifest = Manifest::from_json(MANIFEST).unwrap();
    let bytes = std::fs::read(std::env::var("EXILED_BUILD_EXPORT_DATA").unwrap()).unwrap();
    let data = ExportData::from_verified_bytes(&bytes, &manifest).expect("the pinned file");
    let tree: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("EXILED_PASSIVE_TREE").unwrap()).unwrap(),
    )
    .unwrap();
    let nodes = tree["nodes"].as_object().unwrap();
    let lookup = |id: u32| {
        let n = nodes.get(&id.to_string())?;
        Some(TreePassive {
            game_id: n["game_id"].as_str().unwrap_or_default().to_string(),
            ascendancy: n["ascendancy"].as_str().map(str::to_string),
        })
    };
    let out = export(&real_build(), "real", lookup, Some(&data));
    assert_ggg_shape(&serde_json::from_str(&out.to_json()).unwrap());

    let tree_ids: BTreeSet<&str> = nodes
        .values()
        .filter_map(|n| n["game_id"].as_str())
        .collect();
    for p in &out.file.passives {
        assert!(tree_ids.contains(p.id.as_str()), "passive {}", p.id);
    }
    let gem_ids: BTreeSet<&str> = data.gems.iter().map(|g| g.id.as_str()).collect();
    for s in &out.file.skills {
        assert!(gem_ids.contains(s.id.as_str()), "skill {}", s.id);
        for sup in &s.support_skills {
            assert!(gem_ids.contains(sup.id.as_str()), "support {}", sup.id);
        }
    }
    let asc = out.file.ascendancy.as_deref().expect("Witchhunter");
    assert!(data.ascendancies.iter().any(|a| a.id == asc));
    for slot in &out.file.inventory_slots {
        assert!(data.inventories.contains(&slot.inventory_id));
        if let Some(u) = &slot.unique_name {
            assert!(data.unique_names.contains(u), "unique {u}");
        }
    }
    for id in build_export::convert::slot_inventory_ids() {
        assert!(data.inventories.iter().any(|i| i == id), "inventory {id}");
    }
    // The real build: every node and gem of 0.5's PoB export maps in 1.0.
    eprintln!("{:?}", out.report);
    assert_eq!(out.report.passives_skipped, 0);
    assert_eq!(out.report.gems_skipped, 0);
    assert!(out.report.gems >= 50 && out.report.slots >= 10);
}

#[test]
fn flasks_and_charms_share_one_inventory_by_slot_x() {
    let mut data = synthetic_data();
    data.inventories.push("Flask1".into());
    let build = real_build();
    let out = export(&build, "x", synthetic_tree, Some(&data));
    let set = build.active_item_set().unwrap();
    let expected: Vec<u32> = [
        ("Flask 1", 0),
        ("Flask 2", 1),
        ("Charm 1", 2),
        ("Charm 2", 3),
        ("Charm 3", 4),
    ]
    .into_iter()
    .filter(|(slot, _)| build.items.in_slot(set, slot).is_some())
    .map(|(_, x)| x)
    .collect();
    let got: Vec<u32> = out
        .file
        .inventory_slots
        .iter()
        .filter(|s| s.inventory_id == "Flask1")
        .map(|s| s.slot_x)
        .collect();
    assert!(!expected.is_empty(), "the fixture has flasks or charms");
    assert_eq!(got, expected);
}

#[test]
fn a_group_without_an_active_gem_counts_its_supports() {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Witch"/>
        <Skills activeSkillSet="1"><SkillSet id="1">
          <Skill enabled="true">
            <Gem nameSpec="Fork" skillId="SupportForkPlayer" gemId="Metadata/Items/Gems/SupportGemFork" level="1"/>
          </Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let out = export(&build, "x", synthetic_tree, Some(&synthetic_data()));
    assert!(out.file.skills.is_empty());
    assert_eq!(out.report.gems_skipped, 1);
}
