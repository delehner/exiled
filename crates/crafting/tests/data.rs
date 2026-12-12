//! Invalid datasets and items are refused with a message saying why.

use crafting::{Engine, Error, Item, ItemMod, Rarity};
use serde_json::Value;

const SYNTHETIC: &str = include_str!("fixtures/synthetic.json");

fn with(edit: impl FnOnce(&mut Value)) -> Result<Engine, Error> {
    let mut v: Value = serde_json::from_str(SYNTHETIC).unwrap();
    edit(&mut v);
    Engine::from_json(&v.to_string())
}

fn invalid(edit: impl FnOnce(&mut Value), needle: &str) {
    match with(edit) {
        Err(Error::InvalidData(msg)) => assert!(msg.contains(needle), "{msg:?} lacks {needle:?}"),
        other => panic!("expected InvalidData containing {needle:?}, got {other:?}"),
    }
}

#[test]
fn synthetic_fixture_is_valid_and_marked() {
    let e = Engine::from_json(SYNTHETIC).unwrap();
    assert!(e.data().source.starts_with("SYNTHETIC"));
}

#[test]
fn rejects_bad_datasets() {
    invalid(|v| v["schema_version"] = 99.into(), "schema_version 99");
    invalid(|v| v["source"] = "".into(), "source");
    invalid(
        |v| v["mods"][1]["id"] = "life_t2".into(),
        "duplicate mod id `life_t2`",
    );
    invalid(
        |v| v["bases"][0]["class"] = "amulet".into(),
        "unknown class `amulet`",
    );
    invalid(|v| v["mods"][0]["stats"][0]["min"] = 50.into(), "min > max");
    invalid(|v| v["mods"][0]["tier"] = 0.into(), "tier starts at 1");
    invalid(
        |v| v["mods"][0]["groups"] = Value::Array(vec![]),
        "no group",
    );
    invalid(
        |v| v["methods"][9]["effects"][1]["mods"][0]["mod"] = "nope".into(),
        "unknown mod `nope`",
    );
    invalid(
        |v| v["methods"][0]["effects"] = Value::Array(vec![]),
        "no effects",
    );
    invalid(
        |v| v["methods"][0]["effects"][1]["count"] = 0.into(),
        "add_random count 0",
    );
    // Unknown fields and operations are refused, not ignored.
    invalid(
        |v| v["mods"][0]["weight"] = 5.into(),
        "unknown field `weight`",
    );
    invalid(
        |v| v["methods"][0]["effects"][0]["op"] = "mirror".into(),
        "unknown variant `mirror`",
    );
}

fn ring(rarity: Rarity, mods: &[(&str, Vec<i32>)]) -> Item {
    Item {
        base: "iron_ring".into(),
        item_level: 50,
        rarity,
        mods: mods
            .iter()
            .map(|(id, values)| ItemMod {
                id: (*id).into(),
                values: values.clone(),
                fractured: false,
                desecrated: false,
            })
            .collect(),
    }
}

#[test]
fn rejects_impossible_items() {
    let e = Engine::from_json(SYNTHETIC).unwrap();
    let err = |item: Item| e.pool(&item, 0).unwrap_err();
    assert!(matches!(
        err(ring(Rarity::Magic, &[("life_t2", vec![]), ("mana_t1", vec![])])),
        Error::InvalidItem(m) if m.contains("2 prefixes on a magic item")
    ));
    assert!(matches!(
        err(ring(Rarity::Rare, &[("fire_t1", vec![]), ("hybrid_res", vec![])])),
        Error::InvalidItem(m) if m.contains("share a mod group")
    ));
    assert!(matches!(
        err(ring(Rarity::Rare, &[("life_t2", vec![1, 2])])),
        Error::InvalidItem(m) if m.contains("2 values")
    ));
    assert_eq!(
        err(ring(Rarity::Rare, &[("mirror_mod", vec![])])),
        Error::Unknown {
            kind: "mod",
            id: "mirror_mod".into()
        }
    );
    assert_eq!(
        err(Item::normal("gold_ring", 1)),
        Error::Unknown {
            kind: "base",
            id: "gold_ring".into()
        }
    );
}
