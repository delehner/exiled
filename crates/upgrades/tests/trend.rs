//! The mini HUD's arrow with fixture rings and boots.

use domain::{BuildProfile, GearTrend, SlotTarget};
use item_parser::Item;
use upgrades::gear_trend;

fn item(name: &str) -> Item {
    let path = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    item_parser::parse(&text).unwrap()
}

/// Two rings of the "simple" kind and boots.
fn profile() -> BuildProfile {
    BuildProfile {
        slots: vec![
            SlotTarget::from_item(vec!["Boots".into()], &item("rare_boots")),
            SlotTarget::from_item(vec!["Ring 1".into()], &item("rare_ring_simple")),
            SlotTarget::from_item(vec!["Ring 2".into()], &item("rare_ring_simple")),
        ],
        ..BuildProfile::default()
    }
}

fn trend(equipped: &[(String, Item)], name: &str) -> Option<GearTrend> {
    gear_trend(&profile(), equipped, &item(name)).map(|v| v.trend)
}

#[test]
fn against_the_build_items() {
    assert_eq!(trend(&[], "rare_ring_better"), Some(GearTrend::Upgrade));
    assert_eq!(trend(&[], "rare_ring_simple"), Some(GearTrend::Same));
    assert_eq!(trend(&[], "rare_ring_worse"), Some(GearTrend::Worse));
}

#[test]
fn against_the_captured_items() {
    // The player wears two weak rings: even the build's ring is an upgrade.
    let weak = vec![
        ("Ring 1".to_string(), item("rare_ring_worse")),
        ("Ring 2".to_string(), item("rare_ring_worse")),
    ];
    assert_eq!(trend(&weak, "rare_ring_simple"), Some(GearTrend::Upgrade));
    assert_eq!(trend(&weak, "rare_ring_worse"), Some(GearTrend::Same));
}

#[test]
fn the_weaker_ring_slot_is_the_one_compared() {
    let mixed = vec![
        ("Ring 1".to_string(), item("rare_ring_better")),
        ("Ring 2".to_string(), item("rare_ring_worse")),
    ];
    let v = gear_trend(&profile(), &mixed, &item("rare_ring_simple")).unwrap();
    assert_eq!((v.slot.as_str(), v.trend), ("Ring 2", GearTrend::Upgrade));
}

#[test]
fn not_gear_or_no_slot_has_no_arrow() {
    assert_eq!(trend(&[], "currency_chaos_orb"), None);
    // A crossbow, but the build has no weapon slot.
    assert_eq!(trend(&[], "rare_crossbow"), None);
}
