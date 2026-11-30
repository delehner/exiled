//! `Build::profile`: the real export as the shared domain layer sees it.

use build::decode;

const CODE: &str = include_str!("fixtures/real_0_5_0.code");

#[test]
fn real_build_profile_has_header_and_slot_targets() {
    let build = decode(CODE).expect("real build code");
    let profile = build.profile();
    assert_eq!(profile.class_name.as_deref(), Some("Mercenary"));
    assert_eq!(profile.ascendancy.as_deref(), Some("Witchhunter"));
    assert_eq!(profile.level, Some(97));

    let parsed = build
        .equipped_items()
        .iter()
        .filter(|e| e.item.is_some())
        .count();
    assert!(parsed > 0);
    assert_eq!(profile.slots.len(), parsed);

    // Canonical order, same as the overlay's equipment list.
    let ranks: Vec<usize> = profile
        .slots
        .iter()
        .map(|t| domain::slot::slot_rank(t.slot().unwrap()))
        .collect();
    assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{ranks:?}");

    // Rares carry stat minimums; uniques are bought, never crafted.
    for target in &profile.slots {
        if target.is_unique() {
            assert!(domain::CraftTarget::from_slot(target).is_none());
        } else {
            assert!(domain::CraftTarget::from_slot(target).is_some());
        }
    }
    assert!(
        profile
            .slots
            .iter()
            .any(|t| !t.is_unique() && t.stats.iter().any(|s| s.min.is_some()))
    );
}
