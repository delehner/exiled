//! The vendor search string and the "for your build" verdict with fixture items.

use domain::{
    BuildProfile, CraftBase, SlotTarget, StatKind, StatTarget, TermRole, TermStatus, VendorPreset,
    VerdictKind,
};
use item_parser::Item;
use upgrades::vendor::{SEARCH_LIMIT, crafting_bases, vendor_search, verdict};

fn item(name: &str) -> Item {
    let path = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    item_parser::parse(&text).unwrap()
}

/// Two rings, boots and a unique helmet.
fn profile() -> BuildProfile {
    BuildProfile {
        class_name: Some("Ranger".into()),
        slots: vec![
            SlotTarget::from_item(vec!["Helmet".into()], &item("unique_helmet")),
            SlotTarget::from_item(vec!["Boots".into()], &item("rare_boots")),
            SlotTarget::from_item(vec!["Ring 1".into()], &item("rare_ring_simple")),
            SlotTarget::from_item(vec!["Ring 2".into()], &item("rare_ring_simple")),
        ],
        ..BuildProfile::default()
    }
}

fn bases(boots: Option<u32>, ring: Option<u32>) -> Vec<CraftBase> {
    crafting_bases(&profile(), |t| match t.slot.as_deref() {
        Some("Boots") => boots,
        Some(_) => ring,
        None => None,
    })
}

fn term_ids(search: &domain::VendorSearch, status: TermStatus) -> Vec<String> {
    search
        .terms
        .iter()
        .filter(|t| t.status == status)
        .map(|t| t.id.clone())
        .collect()
}

#[test]
fn upgrades_preset_puts_movement_speed_and_resistances_first() {
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    assert!(search.length <= SEARCH_LIMIT);
    assert_eq!(search.length, search.text.chars().count());
    assert!(
        search.text.starts_with("\"movement speed|"),
        "{}",
        search.text
    );
    // One quoted group of alternatives, then the class filter.
    assert_eq!(search.text.matches('"').count(), 4, "{}", search.text);
    assert!(
        search.text.ends_with("\"class: (helmets|boots|rings)\""),
        "{}",
        search.text
    );
    let ids = term_ids(&search, TermStatus::Included);
    for id in [
        "stat:movement speed",
        "res:fire",
        "res:lightning",
        "res:elemental",
        "stat:life",
        "attr:dex",
        "base:sandsworn sandals",
        "base:sapphire ring",
    ] {
        assert!(ids.contains(&id.to_string()), "{id} missing from {ids:?}");
    }
    // Ring cold resistance is an implicit (the base brings it); the unique helmet's
    // lines are unique mods: neither is a vendor search term.
    assert!(!ids.contains(&"res:cold".to_string()));
    assert!(!ids.iter().any(|id| id.contains("all attributes")));
    assert!(!ids.contains(&"base:runemastered viper cap".to_string()));
    // Fire resistance (boots and two rings) ranks above life (same slots) and life above
    // the bases.
    let pos = |id: &str| search.terms.iter().position(|t| t.id == id).unwrap();
    assert_eq!(pos("class"), 0, "the class filter leads");
    assert_eq!(pos("stat:movement speed"), 1);
    assert!(pos("res:fire") < pos("stat:life"));
    assert!(pos("stat:life") < pos("base:sapphire ring"));
    let fire = &search.terms[pos("res:fire")];
    assert_eq!(fire.slots, ["Boots", "Ring 1", "Ring 2"]);
    // Everything but the class filter is an alternative.
    assert!(
        search
            .terms
            .iter()
            .all(|t| (t.id == "class") == (t.role == TermRole::All))
    );
}

#[test]
fn every_included_pattern_is_in_the_text() {
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    for term in &search.terms {
        assert_eq!(
            search.text.contains(&term.pattern),
            term.status == TermStatus::Included,
            "{}",
            term.id
        );
    }
}

#[test]
fn the_limit_drops_the_lowest_priority_terms() {
    let full = vendor_search(
        Some(&profile()),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    let limit = 80;
    let short = vendor_search(Some(&profile()), VendorPreset::Upgrades, &[], &[], limit);
    assert!(short.length <= limit, "{}", short.text);
    assert_eq!(short.limit, limit);
    assert!(short.text.contains("movement speed"));
    let left_out = term_ids(&short, TermStatus::OverLimit);
    assert!(!left_out.is_empty());
    assert!(left_out.contains(&"base:sapphire ring".to_string()));
    assert!(short.notes.iter().any(|n| n.contains("80-character")));
    // The full search keeps everything this build has.
    assert!(term_ids(&full, TermStatus::OverLimit).is_empty());
}

#[test]
fn a_large_build_stays_within_the_game_limit_by_priority() {
    // Many slots with many distinct mods: far more than 250 characters of terms.
    let wordy = [
        "#% increased Spell Damage",
        "#% increased Cast Speed",
        "#% increased Critical Hit Chance for Spells",
        "+# to Level of all Spell Skills",
        "#% increased Mana Regeneration Rate",
        "Adds # to # Lightning Damage to Attacks",
        "Adds # to # Cold Damage to Attacks",
        "#% increased Rarity of Items found",
        "#% increased Energy Shield",
        "#% increased Stun Threshold",
        "#% of Damage taken Recouped as Life",
        "Gain #% of Damage as Extra Fire Damage",
    ];
    let mut slots = Vec::new();
    for (i, slot) in ["Helmet", "Body Armour", "Gloves", "Amulet", "Belt", "Boots"]
        .iter()
        .enumerate()
    {
        let mut stats: Vec<StatTarget> = wordy
            .iter()
            .skip(i)
            .take(6)
            .map(|t| stat(t, 10.0))
            .collect();
        stats.push(stat("+#% to Chaos Resistance", 13.0));
        if *slot == "Boots" {
            stats.push(stat("#% increased Movement Speed", 30.0));
        }
        slots.push(SlotTarget {
            slots: vec![slot.to_string()],
            name: format!("{slot} item"),
            item_class: None,
            base_type: Some(format!("Long Base Name of the {slot}")),
            rarity: Some("rare".into()),
            unique_name: None,
            stats,
            item_level: None,
            corrupted: false,
            effects: Vec::new(),
        });
    }
    let profile = BuildProfile {
        slots,
        ..BuildProfile::default()
    };
    let search = vendor_search(
        Some(&profile),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    assert!(search.length <= SEARCH_LIMIT, "{}", search.length);
    assert!(
        search.length > SEARCH_LIMIT - 40,
        "room left: {}",
        search.text
    );
    assert!(
        search.text.starts_with("\"movement speed|to chaos resi|"),
        "{}",
        search.text
    );
    let over = term_ids(&search, TermStatus::OverLimit);
    assert!(!over.is_empty());
    // The top terms always make it: movement speed ranks above every left-out term.
    let max_left = search
        .terms
        .iter()
        .filter(|t| t.status == TermStatus::OverLimit)
        .map(|t| t.priority)
        .fold(f64::MIN, f64::max);
    let movement = search
        .terms
        .iter()
        .find(|t| t.id == "stat:movement speed")
        .unwrap();
    assert!(movement.priority > max_left);
    // Deterministic.
    let again = vendor_search(
        Some(&profile),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    assert_eq!(again, search);
}

fn stat(template: &str, min: f64) -> StatTarget {
    StatTarget {
        template: template.into(),
        min: Some(min),
        values: vec![min],
        max_tier: None,
        kind: StatKind::Explicit,
        origin: Default::default(),
        weight: 1.0,
        hybrid: None,
    }
}

#[test]
fn turned_off_terms_are_left_out() {
    let off = vec!["stat:movement speed".to_string(), "res:fire".to_string()];
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::Upgrades,
        &[],
        &off,
        SEARCH_LIMIT,
    );
    assert!(!search.text.contains("movement speed"));
    assert!(!search.text.contains("fire.*resi"));
    assert_eq!(term_ids(&search, TermStatus::Off), off);
    // Unknown ids change nothing.
    let same = vendor_search(
        Some(&profile()),
        VendorPreset::Upgrades,
        &[],
        &["nope".to_string()],
        SEARCH_LIMIT,
    );
    assert!(same.text.contains("movement speed"));
}

#[test]
fn base_types_are_escaped() {
    let mut target = SlotTarget::from_item(vec!["Boots".into()], &item("rare_boots"));
    target.base_type = Some("Odd \"Base\" (Test) v1.0".into());
    let profile = BuildProfile {
        slots: vec![target],
        ..BuildProfile::default()
    };
    let search = vendor_search(
        Some(&profile),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    assert!(
        search.text.contains("odd base \\(test\\) v1\\.0"),
        "{}",
        search.text
    );
    // The only quotes are the two groups': the alternatives and the class filter.
    assert_eq!(search.text.matches('"').count(), 4);
}

#[test]
fn crafting_preset_filters_rarity_and_item_level() {
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::CraftingBases,
        &bases(Some(75), Some(82)),
        &[],
        SEARCH_LIMIT,
    );
    assert_eq!(
        search.text,
        "\"sandsworn sandals|sapphire ring\" \"y: (n|m)\" \"m level: (7[5-9]|[8-9]\\d)\""
    );
    let ring = search
        .terms
        .iter()
        .find(|t| t.id == "base:sapphire ring")
        .unwrap();
    assert_eq!(ring.slots, ["Ring 1", "Ring 2"]);
    assert!(search.notes.iter().any(|n| n.contains("75+")));
    // Filters can be turned off too.
    let no_level = vendor_search(
        Some(&profile()),
        VendorPreset::CraftingBases,
        &bases(Some(75), Some(82)),
        &["ilvl".to_string()],
        SEARCH_LIMIT,
    );
    assert_eq!(
        no_level.text,
        "\"sandsworn sandals|sapphire ring\" \"y: (n|m)\""
    );
}

#[test]
fn crafting_preset_without_planner_levels_says_so() {
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::CraftingBases,
        &bases(None, None),
        &[],
        SEARCH_LIMIT,
    );
    assert_eq!(
        search.text,
        "\"sandsworn sandals|sapphire ring\" \"y: (n|m)\""
    );
    assert!(search.notes.iter().any(|n| n.contains("not loaded")));
}

#[test]
fn no_build_gives_an_empty_search_with_a_note() {
    for preset in [VendorPreset::Upgrades, VendorPreset::CraftingBases] {
        let search = vendor_search(None, preset, &[], &[], SEARCH_LIMIT);
        assert!(search.text.is_empty());
        assert_eq!(search.length, 0);
        assert!(search.terms.is_empty());
        assert!(search.notes[0].contains("Import a build"));
    }
}

#[test]
fn unique_slots_have_no_crafting_base() {
    let bases = bases(Some(1), Some(1));
    assert!(bases.iter().all(|b| b.slot != "Helmet"));
    assert_eq!(bases.len(), 3);
}

#[test]
fn verdict_upgrade_for_a_better_ring() {
    let v = verdict(&profile(), &item("rare_ring_better"), &bases(None, None)).unwrap();
    assert_eq!(v.kind, VerdictKind::Upgrade);
    assert_eq!(v.slot.as_deref(), Some("Ring 1"));
    assert!(v.reason.starts_with("Upgrade for Ring 1"), "{}", v.reason);
}

#[test]
fn verdict_useful_for_levelling_boots() {
    let v = verdict(&profile(), &item("rare_boots_vendor"), &bases(None, None)).unwrap();
    assert_eq!(v.kind, VerdictKind::Useful, "{}", v.reason);
    assert_eq!(v.slot.as_deref(), Some("Boots"));
    assert!(v.reason.contains("3 of the 3 stats"), "{}", v.reason);
}

#[test]
fn verdict_not_useful_for_a_weak_ring() {
    let v = verdict(&profile(), &item("rare_ring_worse"), &bases(None, None)).unwrap();
    assert_eq!(v.kind, VerdictKind::NotUseful, "{}", v.reason);
    assert!(v.reason.contains("Ring 1"), "{}", v.reason);
}

#[test]
fn verdict_crafting_base_by_item_level() {
    let good = verdict(
        &profile(),
        &item("normal_boots_ilvl80"),
        &bases(Some(75), Some(82)),
    )
    .unwrap();
    assert_eq!(good.kind, VerdictKind::CraftingBase, "{}", good.reason);
    assert_eq!(good.slot.as_deref(), Some("Boots"));
    assert!(good.reason.contains("item level 80"), "{}", good.reason);

    let low = verdict(
        &profile(),
        &item("normal_boots_ilvl45"),
        &bases(Some(75), Some(82)),
    )
    .unwrap();
    assert_eq!(low.kind, VerdictKind::NotUseful);
    assert!(low.reason.contains("below the 75"), "{}", low.reason);

    let unknown = verdict(&profile(), &item("normal_boots_ilvl45"), &bases(None, None)).unwrap();
    assert_eq!(unknown.kind, VerdictKind::CraftingBase);
    assert!(unknown.reason.contains("not checked"), "{}", unknown.reason);

    let corrupted = verdict(
        &profile(),
        &item("normal_boots_corrupted"),
        &bases(Some(75), Some(82)),
    )
    .unwrap();
    assert_eq!(corrupted.kind, VerdictKind::NotUseful);
    assert!(corrupted.reason.contains("corrupted"));
}

#[test]
fn verdict_none_for_currency_and_no_slot_for_other_classes() {
    assert!(verdict(&profile(), &item("currency_chaos_orb"), &[]).is_none());
    let mut wand = item("rare_ring_simple");
    wand.item_class = Some("Belts".into());
    let v = verdict(&profile(), &wand, &[]).unwrap();
    assert_eq!(v.kind, VerdictKind::NotUseful);
    assert!(v.reason.contains("no slot for Belts"), "{}", v.reason);
}

#[test]
fn crafting_preset_with_every_base_off_is_empty_not_filters_only() {
    let off = vec![
        "base:sandsworn sandals".to_string(),
        "base:sapphire ring".to_string(),
    ];
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::CraftingBases,
        &bases(Some(75), Some(82)),
        &off,
        SEARCH_LIMIT,
    );
    assert_eq!(search.text, "");
    assert_eq!(search.length, 0);
    assert!(
        search.notes.iter().any(|n| n.contains("Every base")),
        "{:?}",
        search.notes
    );
}

#[test]
fn verdict_useful_needs_at_least_two_stats() {
    // Ring 1 wants one stat only (life): a ring with 30 of the 68 life is 44% of the
    // item, but a single stat is never "useful".
    let mut target = SlotTarget::from_item(vec!["Ring 1".into()], &item("rare_ring_simple"));
    target
        .stats
        .retain(|s| s.template.to_lowercase().contains("maximum life"));
    assert_eq!(target.stats.len(), 1);
    let profile = BuildProfile {
        slots: vec![target],
        ..BuildProfile::default()
    };
    let v = verdict(&profile, &item("rare_ring_worse"), &[]).unwrap();
    assert_eq!(v.kind, VerdictKind::NotUseful, "{}", v.reason);
    assert!(v.reason.contains("Only 1 of the 1 stats"), "{}", v.reason);
}

/// The game's search for the few regex tokens the resistance patterns use: literal text,
/// `.*` and one leading `(a|b)` group. Case-insensitive, within one line.
fn game_matches(pattern: &str, line: &str) -> bool {
    let line = line.to_lowercase();
    if let Some(rest) = pattern.strip_prefix('(') {
        let (group, tail) = rest.split_once(')').unwrap();
        return group
            .split('|')
            .any(|alt| game_matches(&format!("{alt}{tail}"), &line));
    }
    let mut from = 0;
    for part in pattern.split(".*") {
        match line[from..].find(part) {
            Some(at) => from += at + part.len(),
            None => return false,
        }
    }
    true
}

#[test]
fn resistance_patterns_skip_penetration_lines() {
    let search = vendor_search(
        Some(&profile()),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    let pattern = |id: &str| {
        search
            .terms
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.pattern.clone())
            .unwrap_or_else(|| panic!("{id} missing"))
    };
    let fire = pattern("res:fire");
    let lightning = pattern("res:lightning");
    let elemental = pattern("res:elemental");
    for line in [
        "+31% to Fire Resistance",
        "+12% to Fire and Cold Resistances",
        "+10% to Fire and Lightning Resistances",
    ] {
        assert!(game_matches(&fire, line), "{fire} vs {line}");
    }
    for line in [
        "+12% to Lightning Resistance",
        "+10% to Fire and Lightning Resistances",
        "+10% to Cold and Lightning Resistances",
    ] {
        assert!(game_matches(&lightning, line), "{lightning} vs {line}");
    }
    assert!(game_matches(&elemental, "+8% to all Elemental Resistances"));
    for line in [
        "Damage Penetrates 15% Fire Resistance",
        "Damage Penetrates 10% Lightning Resistance",
        "Damage Penetrates 10% Elemental Resistances",
    ] {
        for p in [&fire, &lightning, &elemental] {
            assert!(!game_matches(p, line), "{p} vs {line}");
        }
    }
}

fn crossbow_build() -> BuildProfile {
    let mut build = profile();
    build.slots.push(SlotTarget::from_item(
        vec!["Weapon 1".into()],
        &item("rare_crossbow"),
    ));
    build.slots.retain(|t| t.slot() != Some("Helmet"));
    build
}

#[test]
fn a_crossbow_build_never_matches_other_weapon_classes() {
    let search = vendor_search(
        Some(&crossbow_build()),
        VendorPreset::Upgrades,
        &[],
        &[],
        SEARCH_LIMIT,
    );
    assert!(search.length <= SEARCH_LIMIT);
    let filter = search
        .terms
        .iter()
        .find(|t| t.id == "class")
        .expect("class term");
    assert_eq!(filter.role, TermRole::All);
    assert_eq!(filter.status, TermStatus::Included);
    assert!(filter.pattern.contains("crossbows"), "{}", filter.pattern);
    let inner = filter.pattern.trim_start_matches("class: ");
    let classes: Vec<&str> = inner
        .trim_matches(|c| c == '(' || c == ')')
        .split('|')
        .collect();
    assert_eq!(classes, ["boots", "rings", "crossbows"]);
    // ANDed with the alternatives: two quoted groups, the class one separate.
    assert_eq!(search.text.matches('"').count(), 4, "{}", search.text);
    assert!(search.text.contains(&format!("\"{}\"", filter.pattern)));
    // "class: " precedes the name, so "bows" can't match the Crossbows line.
    assert!(filter.pattern.starts_with("class: "));
}

#[test]
fn the_length_limit_keeps_the_class_filter_and_drops_alternatives() {
    for limit in [60, 80, 120] {
        let search = vendor_search(
            Some(&crossbow_build()),
            VendorPreset::Upgrades,
            &[],
            &[],
            limit,
        );
        assert!(search.length <= limit, "{limit}: {}", search.text);
        assert!(search.text.contains("class: "), "{limit}: {}", search.text);
        let filter = search.terms.iter().find(|t| t.id == "class").unwrap();
        assert_eq!(filter.status, TermStatus::Included);
    }
    let tight = vendor_search(
        Some(&crossbow_build()),
        VendorPreset::Upgrades,
        &[],
        &[],
        60,
    );
    assert!(
        tight
            .terms
            .iter()
            .any(|t| t.status == TermStatus::OverLimit),
        "a tight limit drops alternatives, not the class"
    );
}

#[test]
fn only_the_class_filter_left_gives_no_search() {
    let build = crossbow_build();
    let all = vendor_search(Some(&build), VendorPreset::Upgrades, &[], &[], SEARCH_LIMIT);
    let off: Vec<String> = all
        .terms
        .iter()
        .filter(|t| t.id != "class")
        .map(|t| t.id.clone())
        .collect();
    let search = vendor_search(
        Some(&build),
        VendorPreset::Upgrades,
        &[],
        &off,
        SEARCH_LIMIT,
    );
    assert_eq!(search.text, "");
    assert!(search.notes.iter().any(|n| n.contains("Every search term")));
}

#[test]
fn the_player_can_turn_the_class_filter_off() {
    let search = vendor_search(
        Some(&crossbow_build()),
        VendorPreset::Upgrades,
        &[],
        &["class".to_string()],
        SEARCH_LIMIT,
    );
    assert!(!search.text.contains("class: "));
}

/// A PoB item has no `Item Class:` line.
fn pob_weapon(base: &str) -> SlotTarget {
    let mut weapon = item("rare_crossbow");
    weapon.item_class = None;
    weapon.base_type = base.into();
    SlotTarget::from_item(vec!["Weapon 1".into()], &weapon)
}

#[test]
fn a_pob_crossbow_without_an_item_class_line_still_filters_crossbows() {
    let mut build = profile();
    build.slots.push(pob_weapon("Gemini Crossbow"));
    assert_eq!(build.slots.last().unwrap().item_class, None);
    let search = vendor_search(Some(&build), VendorPreset::Upgrades, &[], &[], SEARCH_LIMIT);
    let filter = search.terms.iter().find(|t| t.id == "class").unwrap();
    assert!(filter.pattern.contains("crossbows"), "{}", filter.pattern);
    assert!(!search.notes.iter().any(|n| n.contains("item class of")));
}

#[test]
fn an_unknown_weapon_base_drops_the_class_filter_and_says_so() {
    let mut build = profile();
    build.slots.push(pob_weapon("Mystery Thing"));
    let search = vendor_search(Some(&build), VendorPreset::Upgrades, &[], &[], SEARCH_LIMIT);
    assert!(search.terms.iter().all(|t| t.id != "class"));
    assert!(!search.text.contains("class: "), "{}", search.text);
    assert!(!search.text.is_empty(), "the alternatives stay");
    assert!(
        search
            .notes
            .iter()
            .any(|n| n.contains("Weapon 1") && n.contains("item class")),
        "{:?}",
        search.notes
    );
}

#[test]
fn off_hands_and_two_handers_are_known_by_their_base() {
    for (base, class) in [
        ("Tower Shield", "shields"),
        ("Twig Focus", "foci"),
        ("Fine Quiver", "quivers"),
        ("Gothic Quarterstaff", "quarterstaves"),
    ] {
        let mut build = profile();
        build.slots.push(pob_weapon(base));
        let search = vendor_search(Some(&build), VendorPreset::Upgrades, &[], &[], SEARCH_LIMIT);
        let filter = search.terms.iter().find(|t| t.id == "class").unwrap();
        assert!(filter.pattern.contains(class), "{base}: {}", filter.pattern);
    }
}

#[test]
fn a_filter_that_does_not_fit_leaves_no_alternatives_in_the_search() {
    let mut build = profile();
    build.slots.push(pob_weapon("Gemini Crossbow"));
    for limit in [0, 10, 20, 30] {
        let search = vendor_search(Some(&build), VendorPreset::Upgrades, &[], &[], limit);
        assert!(search.length <= limit, "{limit}: {}", search.text);
        let filter = search.terms.iter().find(|t| t.id == "class").unwrap();
        assert_eq!(filter.status, TermStatus::OverLimit, "{limit}");
        assert_eq!(
            search.text, "",
            "{limit}: alternatives without the class filter"
        );
        assert!(
            search
                .terms
                .iter()
                .filter(|t| t.role == TermRole::Any)
                .all(|t| t.status == TermStatus::OverLimit),
            "{limit}"
        );
    }
}

/// The unique helmet fixture with another life roll (the same unique as the build's helmet).
fn helmet_with_life(life: u32) -> Item {
    let path = format!(
        "{}/tests/fixtures/unique_helmet.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)
        .unwrap()
        .replace("+95(80-120)", &format!("+{life}(80-120)"));
    item_parser::parse(&text).unwrap()
}

#[test]
fn a_unique_the_build_uses_is_compared_by_its_rolls() {
    // Better rolled than the build's own copy: an upgrade for the slot.
    let better = verdict(&profile(), &helmet_with_life(118), &bases(None, None)).unwrap();
    assert_eq!(better.kind, VerdictKind::Upgrade, "{}", better.reason);
    assert_eq!(better.slot.as_deref(), Some("Helmet"));
    // Worse rolled: never an upgrade, and the reason names the slot it was compared with.
    let worse = verdict(&profile(), &helmet_with_life(82), &bases(None, None)).unwrap();
    assert_ne!(worse.kind, VerdictKind::Upgrade, "{}", worse.reason);
    assert_eq!(worse.slot.as_deref(), Some("Helmet"));
    assert!(worse.reason.contains("Helmet"), "{}", worse.reason);
}
