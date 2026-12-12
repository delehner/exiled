//! Harness for the character detection (change `character-from-log`): realistic, anonymised
//! `Client.txt` fixtures, each test saying which character the overlay must show. If one
//! of these fails, saving or picking the character is broken: do not loosen the assertion.

use log_watcher::{Identity, KnownCharacter, Source, Verdict, parse_line, same_base_class};

fn run(fixture: &str, roster: &[KnownCharacter]) -> (Identity, Vec<Verdict>) {
    run_on(Identity::default(), fixture, roster)
}

fn run_on(mut id: Identity, fixture: &str, roster: &[KnownCharacter]) -> (Identity, Vec<Verdict>) {
    let verdicts = fixture
        .lines()
        .filter_map(parse_line)
        .map(|e| id.observe(&e, roster))
        .collect();
    (id, verdicts)
}

fn known(name: &str, class: &str, level: u32, area: &str, area_level: u32) -> KnownCharacter {
    KnownCharacter {
        name: name.into(),
        class: class.into(),
        level: Some(level),
        last_area: Some(area.into()),
        last_area_level: Some(area_level),
    }
}

/// (name, class, level, source) of the detected character.
fn who(id: &Identity) -> Option<(&str, &str, Option<u32>, Source)> {
    id.current()
        .map(|o| (o.name.as_str(), o.class.as_str(), o.level, o.source))
}

#[test]
fn login_then_level_up_of_a_new_name_is_asked_even_alone() {
    let (id, verdicts) = run(include_str!("fixtures/identity_login.txt"), &[]);
    // No proof it is the player's: asked, never taken on trust.
    assert_eq!(who(&id), None);
    assert!(verdicts.contains(&Verdict::Unsure));
    let ask = id.pending().expect("asks");
    assert_eq!((ask.name.as_str(), ask.level), ("Solo_Monk", 16));
    let mut id = id;
    id.answer(true);
    assert_eq!(
        who(&id),
        Some(("Solo_Monk", "Monk", Some(16), Source::Confirmed))
    );
}

#[test]
fn login_then_own_level_up_of_a_known_character() {
    let roster = [known("Solo_Monk", "Monk", 15, "The Grelwood", 16)];
    let (id, _) = run(include_str!("fixtures/identity_login.txt"), &roster);
    assert_eq!(
        who(&id),
        Some(("Solo_Monk", "Monk", Some(16), Source::LevelUp))
    );
    assert!(id.pending().is_none());
}

#[test]
fn party_member_level_up_is_never_the_player() {
    let roster = [known("Mine_Ranger", "Ranger", 30, "Somewhere", 1)];
    let (id, verdicts) = run(include_str!("fixtures/identity_party.txt"), &roster);
    assert_eq!(
        who(&id),
        Some(("Mine_Ranger", "Deadeye", Some(32), Source::LevelUp))
    );
    assert_eq!(
        verdicts.iter().filter(|v| **v == Verdict::Other).count(),
        2,
        "the party member's level-up and death: {verdicts:?}"
    );
    // Other players' names are never kept, not even in memory.
    let debug = format!("{id:?}");
    assert!(!debug.contains("Party_Pal"), "{debug}");
}

#[test]
fn party_member_already_in_town_levels_up_first() {
    // No join line: the party member was there before the login. Its level-up is only
    // asked about, and never turns the player's own level-ups into "someone else".
    let fixture = include_str!("fixtures/identity_party_present.txt");
    let first = fixture.find(": Mine_Known").unwrap();
    let (early, verdicts) = run(&fixture[..first], &[]);
    assert_eq!(who(&early), None);
    assert_eq!(verdicts.last(), Some(&Verdict::Unsure));
    assert_eq!(early.pending().map(|c| c.name.as_str()), Some("Party_Pal"));

    // Without any record: still nobody, the latest unknown name waits for the answer.
    let (alone, _) = run(fixture, &[]);
    assert_eq!(who(&alone), None);
    assert!(alone.pending().is_some());

    // With the player's record: the player's level-ups count, the party member's do not.
    let roster = [known("Mine_Known", "Ranger", 31, "Somewhere", 1)];
    let (id, verdicts) = run(fixture, &roster);
    assert_eq!(
        who(&id),
        Some(("Mine_Known", "Deadeye", Some(33), Source::LevelUp))
    );
    assert!(id.pending().is_none());
    assert_eq!(verdicts.iter().filter(|v| **v == Verdict::Own).count(), 2);
    assert!(!format!("{id:?}").contains("Party_Pal"));
}

#[test]
fn unknown_name_with_another_player_around_is_asked_once() {
    let fixture = include_str!("fixtures/identity_party_first.txt");
    let (id, verdicts) = run(fixture, &[]);
    // The player who joined the area is someone else; the unknown name is asked about.
    assert_eq!(verdicts.iter().filter(|v| **v == Verdict::Other).count(), 1);
    assert_eq!(who(&id), None);
    let ask = id.pending().expect("asks");
    assert_eq!(
        (ask.name.as_str(), ask.class.as_str(), ask.level),
        ("Fresh_Druid", "Druid", 2)
    );

    let mut yes = id.clone();
    yes.answer(true);
    assert_eq!(
        who(&yes),
        Some(("Fresh_Druid", "Druid", Some(2), Source::Confirmed))
    );
    assert!(yes.pending().is_none());

    let mut no = id;
    no.answer(false);
    assert_eq!(who(&no), None);
    assert!(no.pending().is_none());
    // Not asked again in this login.
    let again = parse_line(": Fresh_Druid (Druid) is now level 3").unwrap();
    assert_eq!(no.observe(&again, &[]), Verdict::Other);
    assert!(no.pending().is_none());
    assert!(!format!("{no:?}").contains("Fresh_Druid"));
}

#[test]
fn a_known_character_is_the_player_even_in_a_party() {
    let fixture = include_str!("fixtures/identity_party_first.txt");
    let roster = [known("Fresh_Druid", "Druid", 1, "Somewhere", 1)];
    let (id, _) = run(fixture, &roster);
    assert_eq!(
        who(&id),
        Some(("Fresh_Druid", "Druid", Some(2), Source::LevelUp))
    );
    assert!(id.pending().is_none());
}

#[test]
fn a_known_name_with_another_base_class_is_asked_about() {
    let mut id = Identity::default();
    let roster = [known("Same_Name", "Monk", 40, "Somewhere", 1)];
    id.observe(&parse_line(": Pal has joined the area.").unwrap(), &roster);
    let v = id.observe(
        &parse_line(": Same_Name (Titan) is now level 41").unwrap(),
        &roster,
    );
    assert_eq!(v, Verdict::Unsure);
    // An ascendancy of the saved class is the same character.
    let v = id.observe(
        &parse_line(": Same_Name (Invoker) is now level 41").unwrap(),
        &roster,
    );
    assert_eq!(v, Verdict::Own);
    assert_eq!(who(&id).map(|w| w.1), Some("Invoker"));
    assert!(same_base_class("Monk", "Acolyte of Chayula"));
    assert!(!same_base_class("Monk", "Titan"));
    assert!(same_base_class("Unknown Class", "Titan"));
}

#[test]
fn character_swap_forgets_the_old_one() {
    let fixture = include_str!("fixtures/identity_swap.txt");
    let roster = [
        known("Old_Merc", "Mercenary", 10, "Clearfell Encampment", 11),
        known("New_Witch", "Witch", 96, "Elsewhere", 1),
    ];
    let (id, _) = run(fixture, &roster);
    assert_eq!(
        who(&id),
        Some(("New_Witch", "Blood Mage", Some(97), Source::LevelUp))
    );
    // Between the second login and the new level-up nobody is shown.
    let cut = fixture.find(": New_Witch").unwrap();
    let (mid, _) = run(&fixture[..cut], &roster);
    assert_eq!(who(&mid), None);
    // Unknown names in the same log are asked about, never shown.
    let (unknown, _) = run(fixture, &[]);
    assert_eq!(who(&unknown), None);
    assert_eq!(
        unknown.pending().map(|c| c.name.as_str()),
        Some("New_Witch")
    );
}

#[test]
fn relog_zone_is_only_a_suggestion_until_a_level_up() {
    let fixture = include_str!("fixtures/identity_relog.txt");
    let login = fixture.rfind("Async connecting").unwrap();
    let login = fixture[..login].rfind('\n').unwrap() + 1;
    let roster = [
        known("Relog_Lich", "Lich", 88, "Test Hideout", 65),
        known("Other_Alt", "Monk", 20, "Clearfell Encampment", 15),
    ];
    let (id, _) = run(&fixture[login..], &roster);
    // Never active on a guess (change `character-profiles`): unsure, with a suggestion.
    assert_eq!(who(&id), None);
    assert!(id.unsure());
    assert_eq!(id.suggestion(), Some("Relog_Lich"));
    // The next level-up of the same character confirms it.
    let mut id = id;
    let v = id.observe(
        &parse_line(": Relog_Lich (Lich) is now level 89").unwrap(),
        &roster,
    );
    assert_eq!(v, Verdict::Own);
    assert_eq!(
        who(&id),
        Some(("Relog_Lich", "Lich", Some(89), Source::LevelUp))
    );
}

#[test]
fn a_zone_guess_and_an_unknown_level_up_ask_before_changing() {
    let fixture = include_str!("fixtures/identity_relog.txt");
    let login = fixture.rfind("Async connecting").unwrap();
    let login = fixture[..login].rfind('\n').unwrap() + 1;
    let roster = [known("Relog_Lich", "Lich", 88, "Test Hideout", 65)];
    let (mut id, _) = run(&fixture[login..], &roster);
    let v = id.observe(
        &parse_line(": Brand_New (Huntress) is now level 2").unwrap(),
        &roster,
    );
    assert_eq!(v, Verdict::Unsure);
    assert_eq!(who(&id), None);
    assert_eq!(id.suggestion(), Some("Relog_Lich"));
    id.answer(true);
    assert_eq!(
        who(&id),
        Some(("Brand_New", "Huntress", Some(2), Source::Confirmed))
    );
}

#[test]
fn two_characters_last_seen_in_the_same_zone_are_not_guessed() {
    let fixture = include_str!("fixtures/identity_relog.txt");
    let login = fixture.rfind("Async connecting").unwrap();
    let login = fixture[..login].rfind('\n').unwrap() + 1;
    let roster = [
        known("Relog_Lich", "Lich", 88, "Test Hideout", 65),
        known("Hideout_Alt", "Monk", 70, "Test Hideout", 65),
    ];
    let (id, _) = run(&fixture[login..], &roster);
    assert_eq!(who(&id), None);
    assert_eq!(id.suggestion(), None);
}

#[test]
fn a_pick_by_hand_holds_and_an_unknown_level_up_is_asked_about() {
    let mut id = Identity::default();
    id.observe(&log_watcher::Event::CharacterSelect, &[]);
    id.pick("Hand_Picked", "Sorceress", Some(50));
    assert_eq!(
        who(&id),
        Some(("Hand_Picked", "Sorceress", Some(50), Source::Picked))
    );
    let v = id.observe(
        &parse_line(": Someone_Else (Warrior) is now level 9").unwrap(),
        &[],
    );
    assert_eq!(v, Verdict::Unsure);
    assert_eq!(who(&id).map(|w| w.0), Some("Hand_Picked"));
    let v = id.observe(
        &parse_line(": Hand_Picked (Stormweaver) is now level 51").unwrap(),
        &[],
    );
    assert_eq!(v, Verdict::Own);
    assert_eq!(who(&id).map(|w| w.2), Some(Some(51)));
}

#[test]
fn unknown_language_and_chat_lines_name_nobody() {
    let (id, verdicts) = run(include_str!("fixtures/identity_unknown_language.txt"), &[]);
    assert_eq!(who(&id), None);
    assert!(id.pending().is_none());
    assert!(
        verdicts.iter().all(|v| *v == Verdict::Neutral),
        "{verdicts:?}"
    );
}

#[test]
fn a_death_line_of_a_known_character_names_it() {
    let roster = [known("Dead_Again", "Ranger", 33, "Nowhere", 1)];
    let mut id = Identity::default();
    id.observe(&log_watcher::Event::CharacterSelect, &roster);
    assert_eq!(
        id.observe(&parse_line(": Stranger has been slain.").unwrap(), &roster),
        Verdict::Neutral
    );
    assert_eq!(
        id.observe(
            &parse_line(": Dead_Again has been slain.").unwrap(),
            &roster
        ),
        Verdict::Own
    );
    assert_eq!(
        who(&id),
        Some(("Dead_Again", "Ranger", Some(33), Source::Death))
    );
}

#[test]
fn level_ups_held_while_asking_are_replayed_on_yes_and_dropped_on_no() {
    let lines = [
        ": Pal has joined the area.",
        ": New_One (Druid) is now level 2",
        ": New_One (Druid) is now level 3",
    ];
    let mut id = Identity::default();
    for l in lines {
        id.observe(&parse_line(l).unwrap(), &[]);
    }
    // Held without the name (only class and level), so a "no" leaves no name behind.
    let mut no = id.clone();
    assert!(no.answer(false).is_empty());
    assert!(!format!("{no:?}").contains("New_One"));
    // A "yes" gives the held level-ups back, in log order, as the player's.
    let replay = id.answer(true);
    assert_eq!(
        replay,
        vec![
            log_watcher::Event::LevelUp {
                character: "New_One".into(),
                class: "Druid".into(),
                level: 2
            },
            log_watcher::Event::LevelUp {
                character: "New_One".into(),
                class: "Druid".into(),
                level: 3
            },
        ]
    );
    assert_eq!(who(&id).map(|w| w.2), Some(Some(3)));
}

#[test]
fn held_level_ups_are_bounded_and_dropped_by_a_login_or_another_candidate() {
    let mut id = Identity::default();
    for level in 2..40 {
        id.observe(
            &parse_line(&format!(": Grinder (Monk) is now level {level}")).unwrap(),
            &[],
        );
    }
    let mut bounded = id.clone();
    let replay = bounded.answer(true);
    assert_eq!(replay.len(), log_watcher::HELD_MAX);
    assert!(matches!(
        replay.last(),
        Some(log_watcher::Event::LevelUp { level: 39, .. })
    ));

    let mut other = id.clone();
    other.observe(
        &parse_line(": Someone (Witch) is now level 7").unwrap(),
        &[],
    );
    assert_eq!(other.answer(true).len(), 1);

    id.observe(&log_watcher::Event::CharacterSelect, &[]);
    assert!(id.answer(true).is_empty());
    assert!(!format!("{id:?}").contains("Grinder"));
}

#[test]
fn a_pick_keeps_the_saved_base_class() {
    use log_watcher::pick_class;
    assert_eq!(pick_class(Some("Monk"), None), Ok("Monk".into()));
    assert_eq!(
        pick_class(Some("Monk"), Some(" Invoker ")),
        Ok("Invoker".into())
    );
    assert!(pick_class(Some("Monk"), Some("Titan")).is_err());
    assert_eq!(pick_class(None, Some("Titan")), Ok("Titan".into()));
    assert!(pick_class(None, None).is_err());
    assert!(pick_class(None, Some("  ")).is_err());
}

// PoE 2 1.0 (change `poe2-1-0-compat`): the new classes are known, and a class this build
// does not know never proves a saved name is the player's.

#[test]
fn a_duelist_level_up_of_a_saved_character_is_the_player() {
    let roster = [known("Blade_Duel", "Duelist", 15, "Elsewhere", 1)];
    let (id, _) = run(include_str!("fixtures/identity_duelist.txt"), &roster);
    assert_eq!(
        who(&id),
        Some(("Blade_Duel", "Duelist", Some(16), Source::LevelUp))
    );
    assert!(id.pending().is_none());
}

#[test]
fn an_unknown_class_is_asked_never_taken() {
    let roster = [known("Old_Monk", "Monk", 19, "Elsewhere", 1)];
    let (id, verdicts) = run(include_str!("fixtures/identity_unknown_class.txt"), &roster);
    assert_eq!(who(&id), None, "an unknown class proves nothing");
    assert_eq!(verdicts.last(), Some(&Verdict::Unsure));
    let ask = id.pending().expect("asks");
    assert_eq!(
        (ask.name.as_str(), ask.class.as_str(), ask.level),
        ("Old_Monk", "Brand New Class", 20)
    );
}

#[test]
fn the_hyphenated_master_at_arms_is_a_duelist() {
    let roster = [known("Hyph_Duel", "Duelist", 39, "Elsewhere", 1)];
    let (id, _) = run(
        include_str!("fixtures/identity_master_at_arms.txt"),
        &roster,
    );
    assert_eq!(
        who(&id),
        Some(("Hyph_Duel", "Master-at-Arms", Some(40), Source::LevelUp))
    );
    for (class, base) in [
        ("Master at Arms", "Duelist"),
        ("master-AT-arms", "Duelist"),
        ("Knight", "Duelist"),
        ("Assassin", "Shadow"),
        ("Infiltrator", "Shadow"),
        ("Shadow", "Shadow"),
        ("Spirit Walker", "Huntress"),
        ("Martial Artist", "Monk"),
    ] {
        assert_eq!(log_watcher::base_class(class), Some(base), "{class}");
    }
    assert!(!log_watcher::surely_same_base_class(
        "Monk",
        "Brand New Class"
    ));
    assert!(log_watcher::surely_same_base_class(
        "Duelist",
        "Master-at-Arms"
    ));
}

// ── Zone re-confirmation after a login (change `auto-reconfirm-character`) ──

/// The relog fixture from its last login on (the part after the player logged back in).
fn last_login(fixture: &str) -> &str {
    let login = fixture.rfind("Async connecting").unwrap();
    &fixture[fixture[..login].rfind('\n').unwrap() + 1..]
}

#[test]
fn relog_with_the_previous_character_in_its_last_zone_reconfirms_it() {
    let roster = [
        known("Relog_Lich", "Lich", 88, "Test Hideout", 65),
        known("Other_Alt", "Monk", 20, "Clearfell Encampment", 15),
    ];
    let (id, _) = run(include_str!("fixtures/identity_relog.txt"), &roster);
    // Proven by the level-up before the logout, back on the login's first zone.
    assert_eq!(
        who(&id),
        Some(("Relog_Lich", "Lich", Some(88), Source::Zone))
    );
    assert!(!id.unsure());
    assert!(!id.asking());
    assert_eq!(id.suggestion(), None);
}

#[test]
fn relog_into_another_zone_asks() {
    // The previous character was last seen in a map, not in the hideout the login opens.
    let roster = [known("Relog_Lich", "Lich", 88, "Alpha Map", 68)];
    let (id, _) = run(include_str!("fixtures/identity_relog.txt"), &roster);
    assert_eq!(who(&id), None);
    assert!(id.unsure());
    assert!(id.asking());
    assert_eq!(id.suggestion(), None);
}

#[test]
fn relog_with_two_characters_last_seen_in_the_same_zone_asks() {
    let roster = [
        known("Relog_Lich", "Lich", 88, "Test Hideout", 65),
        known("Hideout_Alt", "Monk", 70, "Test Hideout", 65),
    ];
    let (id, _) = run(include_str!("fixtures/identity_relog.txt"), &roster);
    // The risk Denilson accepted is avoided: never a guess between two.
    assert_eq!(who(&id), None);
    assert!(id.asking());
    // The picker still puts the one played before first.
    assert_eq!(id.suggestion(), Some("Relog_Lich"));
}

#[test]
fn a_login_with_no_previous_character_asks() {
    let roster = [known("Relog_Lich", "Lich", 88, "Test Hideout", 65)];
    let (id, _) = run(
        last_login(include_str!("fixtures/identity_relog.txt")),
        &roster,
    );
    assert_eq!(who(&id), None);
    assert!(id.asking());
    assert_eq!(id.suggestion(), Some("Relog_Lich"));
}

#[test]
fn the_active_profile_at_start_counts_as_the_previous_character() {
    let roster = [known("Relog_Lich", "Lich", 88, "Test Hideout", 65)];
    let (id, _) = run_on(
        Identity::with_previous(Some("Relog_Lich".into())),
        last_login(include_str!("fixtures/identity_relog.txt")),
        &roster,
    );
    assert_eq!(
        who(&id),
        Some(("Relog_Lich", "Lich", Some(88), Source::Zone))
    );
    // Another area level in the same zone is another instance: not recognized.
    let roster = [known("Relog_Lich", "Lich", 88, "Test Hideout", 70)];
    let (id, _) = run_on(
        Identity::with_previous(Some("Relog_Lich".into())),
        last_login(include_str!("fixtures/identity_relog.txt")),
        &roster,
    );
    assert_eq!(who(&id), None);
    assert!(id.asking());
}

#[test]
fn a_fresh_start_is_never_reconfirmed() {
    let lines = "\
2026/12/01 20:00:00 1 cff94598 [INFO Client 1] Async connecting to sao.login.pathofexile2.com:21271
2026/12/01 20:00:05 2 1186a0e0 [DEBUG Client 1] Generating level 1 area \"G1_1\" with seed 1
2026/12/01 20:00:05 2 cff94598 [INFO Client 1] : You have entered The Riverbank.
";
    let roster = [known("Old_Start", "Monk", 1, "The Riverbank", 1)];
    let (id, _) = run_on(
        Identity::with_previous(Some("Old_Start".into())),
        lines,
        &roster,
    );
    assert_eq!(who(&id), None);
    assert!(id.asking());
}

#[test]
fn a_level_up_after_a_zone_reconfirmation_corrects_or_proves_it() {
    let roster = [
        known("Relog_Lich", "Lich", 88, "Test Hideout", 65),
        known("Other_Alt", "Monk", 20, "Clearfell Encampment", 15),
    ];
    let fixture = include_str!("fixtures/identity_relog.txt");

    // Wrong guess: another known character levels up and wins at once.
    let (mut id, _) = run(fixture, &roster);
    let v = id.observe(
        &parse_line(": Other_Alt (Invoker) is now level 21").unwrap(),
        &roster,
    );
    assert_eq!(v, Verdict::Own);
    assert_eq!(
        who(&id),
        Some(("Other_Alt", "Invoker", Some(21), Source::LevelUp))
    );

    // An unknown name is asked about (maybe a new character), not taken for a party member.
    let (mut id, _) = run(fixture, &roster);
    let v = id.observe(
        &parse_line(": Brand_New (Huntress) is now level 2").unwrap(),
        &roster,
    );
    assert_eq!(v, Verdict::Unsure);
    assert_eq!(id.pending().map(|c| c.name.as_str()), Some("Brand_New"));
    assert_eq!(who(&id).map(|w| w.3), Some(Source::Zone));
    id.answer(true);
    assert_eq!(
        who(&id),
        Some(("Brand_New", "Huntress", Some(2), Source::Confirmed))
    );

    // A known character's death names it too.
    let (mut id, _) = run(fixture, &roster);
    id.observe(&parse_line(": Other_Alt has been slain.").unwrap(), &roster);
    assert_eq!(
        who(&id).map(|w| (w.0, w.3)),
        Some(("Other_Alt", Source::Death))
    );

    // Right guess: its own level-up turns the zone match into a proof.
    let (mut id, _) = run(fixture, &roster);
    id.observe(
        &parse_line(": Relog_Lich (Lich) is now level 89").unwrap(),
        &roster,
    );
    assert_eq!(
        who(&id),
        Some(("Relog_Lich", "Lich", Some(89), Source::LevelUp))
    );
}

#[test]
fn asking_ends_with_a_pick_a_proof_or_a_login() {
    let roster = [known("Relog_Lich", "Lich", 88, "Alpha Map", 68)];
    let fixture = include_str!("fixtures/identity_relog.txt");
    let (mut id, _) = run(fixture, &roster);
    assert!(id.asking());
    id.pick("Relog_Lich", "Lich", Some(88));
    assert!(!id.asking());
    // "Nobody" by hand: the question does not come back for this login.
    id.clear();
    assert!(!id.asking());

    let (mut id, _) = run(fixture, &roster);
    id.observe(
        &parse_line(": Relog_Lich (Lich) is now level 89").unwrap(),
        &roster,
    );
    assert!(!id.asking());

    let (mut id, _) = run(fixture, &roster);
    id.observe(&log_watcher::Event::CharacterSelect, &roster);
    // A new login: nothing asked before its first zone.
    assert!(!id.asking());
    assert!(id.unsure());
}

#[test]
fn nobody_chosen_before_the_first_zone_is_not_overridden_by_it() {
    let roster = [known("Relog_Lich", "Lich", 88, "Test Hideout", 65)];
    let fixture = include_str!("fixtures/identity_relog.txt");
    let login = last_login(fixture);
    let zone = login.find("Generating level").unwrap();
    let zone = login[..zone].rfind('\n').unwrap() + 1;
    let (mut id, _) = run_on(
        Identity::with_previous(Some("Relog_Lich".into())),
        &login[..zone],
        &roster,
    );
    id.clear();
    let (id, _) = run_on(id, &login[zone..], &roster);
    assert_eq!(who(&id), None);
    assert!(!id.asking());
}
