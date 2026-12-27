//! The event → prompt mapping, fed with synthetic `Client.txt` lines (no real names or
//! chat): `log_watcher` parses them as the app does.

use super::*;
use domain::GuideStep;

const H: &str = "2026/12/01 20:00:00 1000 abcd1234 [INFO Client 77]";

fn line(text: &str) -> String {
    format!("{H} {text}")
}

/// The shell's conversion (`src-tauri/src/active_guide.rs`, `signal`).
fn signal(event: log_watcher::Event) -> Option<Signal> {
    use log_watcher::Event as E;
    match event {
        E::ZoneEntered { area } => Some(Signal::Zone(area)),
        E::LevelUp { level, class, .. } => Some(Signal::Level { level, class }),
        E::PassiveAllocated { .. } => Some(Signal::Allocated),
        E::PassiveUnallocated { .. } => Some(Signal::Unallocated),
        E::CharacterSelect | E::ClientOpened => Some(Signal::Login),
        E::NpcLine { speaker, text } => Some(Signal::Npc { speaker, text }),
        E::SystemLine { text } => Some(Signal::System(text)),
        E::AreaGenerated { .. } | E::Death { .. } | E::OtherPlayer { .. } => None,
    }
}

struct Run {
    guide: ActiveGuide,
    cfg: Config,
    now: u64,
    build: Vec<GuideStep>,
    /// Whether the prompts made are shown (the HUD was free).
    show: bool,
}

impl Run {
    fn new() -> Self {
        // A confirmed character (the shell's job; `without_a_known_character_…` tests none).
        let mut guide = ActiveGuide::new();
        guide.set_owner_known(true);
        Self {
            guide,
            cfg: Config::default(),
            now: 1_000,
            build: Vec::new(),
            show: true,
        }
    }

    /// Feeds lines as live log lines, `step` seconds apart; the prompts they produced.
    fn live(&mut self, lines: &[&str]) -> Vec<Prompt> {
        self.feed(lines, true)
    }

    fn backfill(&mut self, lines: &[&str]) -> Vec<Prompt> {
        self.feed(lines, false)
    }

    fn feed(&mut self, lines: &[&str], live: bool) -> Vec<Prompt> {
        let mut out = Vec::new();
        for l in lines {
            self.now += 5;
            let Some(event) = log_watcher::parse_line(&line(l)) else {
                continue;
            };
            let Some(s) = signal(event) else { continue };
            let made = self
                .guide
                .observe(&s, self.now, live, &self.cfg, &self.build);
            // As the HUD does: each prompt is shown (starting its cooldown).
            if self.show {
                for p in &made {
                    self.guide.shown(p, self.now);
                }
            }
            out.extend(made);
        }
        out
    }
}

fn kinds(prompts: &[Prompt]) -> Vec<&'static str> {
    prompts
        .iter()
        .map(|p| match p.body {
            Body::Zone { .. } => "zone",
            Body::Town { .. } => "town",
            Body::LevelUp { .. } => "level",
            Body::Trial { .. } => "trial",
            Body::Reward { .. } => "reward",
            Body::SkippedSide { .. } => "side",
            Body::Waypoint { .. } => "waypoint",
            Body::Passives { .. } => "passives",
            Body::Map { .. } => "map",
            Body::Content { .. } => "content",
        })
        .collect()
}

#[test]
fn entering_a_campaign_zone_shows_its_step() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].category, Category::Zone);
    assert!(p[0].guide);
    assert_eq!(
        p[0].body,
        Body::Zone {
            area: "Clearfell".into(),
            act: 1,
            task: Some(Task::Boss {
                name: "Beira of the Rotten Pack".into()
            }),
            waypoint: true,
            next: Some("The Grelwood".into()),
        }
    );
}

#[test]
fn the_scene_line_matches_too_and_case_and_spaces_do_not_matter() {
    let mut r = Run::new();
    let p = r.live(&["[SCENE] Set Source [  the   GRELWOOD ]"]);
    assert_eq!(kinds(&p), ["zone"]);
}

#[test]
fn unknown_areas_and_hideouts_show_nothing() {
    let mut r = Run::new();
    assert!(
        r.live(&[": You have entered Some Made Up Place."])
            .is_empty()
    );
    assert!(r.live(&[": You have entered Felled Hideout."]).is_empty());
    assert!(r.live(&["[SCENE] Set Source [(null)]"]).is_empty());
}

/// PoE 2 1.0 (change `poe2-1-0-compat`): Acts 5 and 6 replace the interludes. A zone the
/// data does not have yet, and a zone of the old interludes, show nothing: no prompt, no
/// place card, and the step of the zone left behind is no longer relevant (no stale pill).
#[test]
fn an_act_5_or_6_zone_not_in_the_data_shows_nothing_and_ends_the_last_step() {
    let mut r = Run::new();
    let p = r.live(&[
        ": Test_Char (Duelist) is now level 50",
        ": You have entered Isle of Kin.",
    ]);
    let zone = p
        .iter()
        .find(|x| kinds(std::slice::from_ref(x)) == ["zone"])
        .cloned();
    let zone = zone.expect("act 4 zone step");
    assert!(r.guide.relevant(&zone));
    for area in [
        "Some Act Five Zone",
        "The Khari Bazaar",
        "Scorched Farmlands",
    ] {
        let p = r.live(&[&format!(": You have entered {area}.")]);
        assert!(p.is_empty(), "{area}: {:?}", kinds(&p));
        assert!(!r.guide.relevant(&zone), "{area}: stale step");
        let v = r.guide.view();
        assert_eq!(v.area.as_deref(), Some(area));
        assert!(v.place.is_none(), "{area}");
        assert!(v.zones.iter().all(|z| !z.current), "{area}");
        assert!(v.act.is_none_or(|a| a <= 4), "{area}");
    }
}

#[test]
fn the_backfill_updates_the_state_but_never_prompts() {
    let mut r = Run::new();
    let p = r.backfill(&[
        ": Test_Char (Warrior) is now level 3",
        ": You have entered Clearfell.",
        ": Test_Char (Warrior) is now level 4",
        ": You have entered The Grelwood.",
    ]);
    assert!(p.is_empty());
    let v = r.guide.view();
    assert_eq!(v.act, Some(1));
    assert_eq!(v.level, Some(4));
    let clearfell = v.zones.iter().find(|z| z.area == "Clearfell").unwrap();
    // The route is behind Clearfell; its tasks are checked by the player only.
    assert!(clearfell.done && clearfell.tasks.iter().all(|t| !t.done));
    assert!(
        v.zones
            .iter()
            .find(|z| z.area == "The Grelwood")
            .unwrap()
            .current
    );
    // The backfill's level-ups are not points to spend.
    assert_eq!(v.passives_pending, 0);
}

#[test]
fn chat_lines_never_trigger_anything() {
    let mut r = Run::new();
    let p = r.live(&[
        "#Global: : You have entered Clearfell.",
        "@From Someone: You have entered The Grelwood.",
        "Someone: Fake (Monk) is now level 99",
    ]);
    assert!(p.is_empty());
    assert_eq!(r.guide.view().area, None);
}

#[test]
fn level_up_says_the_passive_point_and_the_build_gems_at_that_level() {
    let mut r = Run::new();
    r.build = vec![
        GuideStep {
            id: "g1".into(),
            level: Some(4),
            act: None,
            kind: GuideStepKind::Gem {
                name: "Test Bolt".into(),
                action: GemAction::Add,
            },
            text: String::new(),
            message: None,
        },
        GuideStep {
            id: "g2".into(),
            level: Some(5),
            act: None,
            kind: GuideStepKind::Gem {
                name: "Later Gem".into(),
                action: GemAction::Add,
            },
            text: String::new(),
            message: None,
        },
    ];
    r.backfill(&[": Test_Char (Warrior) is now level 3"]);
    let p = r.live(&[": Test_Char (Warrior) is now level 4"]);
    assert_eq!(
        p[0].body,
        Body::LevelUp {
            level: 4,
            points: 1,
            gems: vec!["Test Bolt".into()]
        }
    );
    assert_eq!(p[0].category, Category::Level);
    // Without a build: only the point.
    r.build.clear();
    let p = r.live(&[": Test_Char (Warrior) is now level 5"]);
    assert_eq!(
        p[0].body,
        Body::LevelUp {
            level: 5,
            points: 1,
            gems: vec![]
        }
    );
}

#[test]
fn the_first_level_line_after_a_login_is_not_a_level_up() {
    let mut r = Run::new();
    r.live(&[": Test_Char (Warrior) is now level 30"]);
    let p = r.live(&[
        "Async connecting to sao.login.pathofexile2.com:21271",
        ": Other_Char (Ranger) is now level 12",
    ]);
    assert!(p.is_empty(), "{p:?}");
}

#[test]
fn leaving_a_zone_without_its_optional_side_area_reminds_once() {
    let mut r = Run::new();
    r.live(&[": You have entered Clearfell."]);
    let p = r.live(&[": You have entered The Grelwood."]);
    assert!(kinds(&p).contains(&"side"), "{p:?}");
    let side = p
        .iter()
        .find(|p| matches!(p.body, Body::SkippedSide { .. }))
        .unwrap();
    assert_eq!(
        side.body,
        Body::SkippedSide {
            from: "Clearfell".into(),
            side: "Mud Burrow".into()
        }
    );
    // Back and forth later: not again.
    r.now += 10_000;
    r.live(&[": You have entered Clearfell."]);
    let p = r.live(&[": You have entered The Grelwood."]);
    assert!(!kinds(&p).contains(&"side"));
}

#[test]
fn no_side_reminder_when_the_side_area_was_done() {
    let mut r = Run::new();
    r.live(&[
        ": You have entered Clearfell.",
        ": You have entered Mud Burrow.",
        ": You have entered Clearfell.",
    ]);
    let p = r.live(&[": You have entered The Grelwood."]);
    assert!(!kinds(&p).contains(&"side"), "{p:?}");
}

#[test]
fn leaving_a_hub_asks_about_its_waypoint_once() {
    let mut r = Run::new();
    r.live(&[": You have entered Cemetery of the Eternals."]);
    let p = r.live(&[": You have entered Tomb of the Consort."]);
    assert!(
        p.iter().any(|p| p.body
            == Body::Waypoint {
                area: "Cemetery of the Eternals".into()
            }),
        "{p:?}"
    );
    r.live(&[": You have entered Cemetery of the Eternals."]);
    let p = r.live(&[": You have entered Mausoleum of the Praetor."]);
    assert!(!kinds(&p).contains(&"waypoint"));
}

#[test]
fn a_reward_waits_until_the_town() {
    let mut r = Run::new();
    r.live(&[
        ": You have entered Hunting Grounds.",
        ": You have entered Freythorn.",
        ": You have entered Hunting Grounds.",
    ]);
    let p = r.live(&[": You have entered Clearfell Encampment."]);
    assert!(
        p.iter().any(|p| p.body
            == Body::Reward {
                npc: "Finn".into(),
                gift: Some(Gift::SupportGem)
            }),
        "{p:?}"
    );
    // Taken (the player left the town): no more.
    r.now += 10_000;
    r.live(&[": You have entered Hunting Grounds."]);
    let p = r.live(&[": You have entered Clearfell Encampment."]);
    assert!(!kinds(&p).contains(&"reward"), "{p:?}");
}

#[test]
fn the_town_says_where_to_go_next() {
    let mut r = Run::new();
    r.live(&[": You have entered The Grim Tangle."]);
    let p = r.live(&[": You have entered Clearfell Encampment."]);
    let town = p
        .iter()
        .find(|p| matches!(p.body, Body::Town { .. }))
        .unwrap();
    assert_eq!(
        town.body,
        Body::Town {
            area: "Clearfell Encampment".into(),
            next: Some("The Grim Tangle".into())
        }
    );
}

#[test]
fn the_ascendancy_trial_opens_after_its_zone_until_the_class_ascends() {
    let mut r = Run::new();
    r.live(&[
        ": Test_Char (Warrior) is now level 22",
        ": You have entered Traitor's Passage.",
        ": You have entered The Halani Gates.",
    ]);
    let p = r.live(&[": You have entered The Ardura Caravan."]);
    assert!(
        p.iter().any(|p| p.body
            == Body::Trial {
                area: "Trial of the Sekhemas".into()
            }),
        "{p:?}"
    );
    assert_eq!(
        r.guide.view().trial.as_deref(),
        Some("Trial of the Sekhemas")
    );
    // Ascended: the log names the ascendancy now.
    r.live(&[": Test_Char (Titan) is now level 23"]);
    assert_eq!(r.guide.view().trial, None);
    r.now += 10_000;
    r.live(&[": You have entered Keth."]);
    let p = r.live(&[": You have entered The Ardura Caravan."]);
    assert!(!kinds(&p).contains(&"trial"));
}

#[test]
fn entering_the_trial_area_reminds_its_risk() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Trial of the Sekhemas."]);
    assert_eq!(
        p[0].body,
        Body::Content {
            area: "Trial of the Sekhemas".into(),
            mechanic: Mechanic::Sekhemas
        }
    );
}

#[test]
fn idle_in_town_nudges_only_with_something_pending_and_not_too_often() {
    let mut r = Run::new();
    r.backfill(&[": Test_Char (Warrior) is now level 7"]);
    r.live(&[": You have entered Clearfell Encampment."]);
    // Nothing pending: quiet.
    assert!(r.guide.tick(r.now + 500, &r.cfg).is_none());
    r.live(&[
        ": Test_Char (Warrior) is now level 8",
        ": Test_Char (Warrior) is now level 9",
        "Successfully allocated passive skill id: test_node1, name: Test Node",
    ]);
    let entered = r.now;
    // Too early.
    assert!(r.guide.tick(entered + 10, &r.cfg).is_none());
    let p = r.guide.tick(entered + IDLE_SECS + 1, &r.cfg).unwrap();
    assert_eq!(p.body, Body::Passives { points: 1 });
    // Not shown yet (the HUD was busy): the next tick offers it again.
    assert!(r.guide.tick(entered + IDLE_SECS + 11, &r.cfg).is_some());
    r.guide.shown(&p, entered + IDLE_SECS + 11);
    // Not again right away.
    assert!(r.guide.tick(entered + IDLE_SECS + 20, &r.cfg).is_none());
    // Out of town: never.
    r.live(&[": You have entered Clearfell."]);
    assert!(r.guide.tick(r.now + 10_000, &r.cfg).is_none());
}

#[test]
fn the_same_prompt_waits_for_the_cooldown() {
    let mut r = Run::new();
    assert_eq!(kinds(&r.live(&[": You have entered Clearfell."])), ["zone"]);
    r.live(&[": You have entered Clearfell Encampment."]);
    // Back within the cooldown: nothing.
    assert!(r.live(&[": You have entered Clearfell."]).is_empty());
    r.now += DEFAULT_COOLDOWN_SECS;
    r.live(&[": You have entered Clearfell Encampment."]);
    r.now += DEFAULT_COOLDOWN_SECS;
    assert_eq!(kinds(&r.live(&[": You have entered Clearfell."])), ["zone"]);
}

#[test]
fn the_cooldown_starts_only_when_a_prompt_is_shown() {
    let mut r = Run::new();
    r.show = false;
    assert_eq!(kinds(&r.live(&[": You have entered Clearfell."])), ["zone"]);
    r.live(&[": You have entered Clearfell Encampment."]);
    // Never shown (the HUD was busy and it went stale): it comes back.
    assert_eq!(kinds(&r.live(&[": You have entered Clearfell."])), ["zone"]);
    r.show = true;
    r.live(&[": You have entered Clearfell Encampment."]);
    assert_eq!(kinds(&r.live(&[": You have entered Clearfell."])), ["zone"]);
    r.live(&[": You have entered Clearfell Encampment."]);
    // Shown now: cooling down.
    assert!(r.live(&[": You have entered Clearfell."]).is_empty());
}

#[test]
fn categories_turned_off_stay_quiet() {
    let mut r = Run::new();
    r.cfg = Config {
        zone: false,
        level: false,
        reminders: false,
        maps: false,
        ..Config::default()
    };
    r.backfill(&[": Test_Char (Warrior) is now level 3"]);
    let p = r.live(&[
        ": You have entered Clearfell.",
        ": You have entered The Grelwood.",
        ": Test_Char (Warrior) is now level 4",
        ": You have entered Rustbowl.",
        ": You have entered Twisted Domain.",
        ": You have entered Clearfell Encampment.",
    ]);
    assert!(p.is_empty(), "{p:?}");
}

#[test]
fn a_map_shows_its_notes_and_content_areas_their_reminder() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Rustbowl."]);
    assert_eq!(p[0].category, Category::Map);
    let Body::Map {
        layout, boss, like, ..
    } = &p[0].body
    else {
        panic!("{p:?}");
    };
    assert_eq!(*layout, Some(Layout::Linear));
    assert_eq!(boss.as_deref(), Some("Gozen, Rebellious Rustlord"));
    assert_eq!(like.as_deref(), Some("The Rust King"));
    let p = r.live(&["[SCENE] Set Source [twisted domain]"]);
    assert_eq!(
        p[0].body,
        Body::Content {
            area: "Twisted Domain".into(),
            mechanic: Mechanic::Breach
        }
    );
}

#[test]
fn a_map_tip_comes_in_every_language() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Crypt."]);
    let Body::Map { tip, .. } = &p[0].body else {
        panic!()
    };
    assert_eq!(tip.len(), 7);
}

#[test]
fn a_login_forgets_the_character_but_not_the_cooldowns() {
    let mut r = Run::new();
    r.live(&[
        ": Test_Char (Warrior) is now level 10",
        ": You have entered Clearfell.",
    ]);
    let p = r.live(&[
        "Async connecting to sao.login.pathofexile2.com:21271",
        ": You have entered Clearfell.",
    ]);
    assert!(p.is_empty(), "the zone prompt is still cooling down: {p:?}");
    assert_eq!(r.guide.view().level, None);
}

#[test]
fn free_order_acts_check_off_a_zone_only_once_left_forward() {
    let mut r = Run::new();
    r.live(&[
        ": You have entered Kingsmarch.",
        ": You have entered Whakapanu Island.",
    ]);
    let v = r.guide.view();
    assert_eq!(v.act, Some(4));
    // Isle of Kin comes first in the data but was not done.
    assert!(
        !v.zones
            .iter()
            .find(|z| z.area == "Isle of Kin")
            .unwrap()
            .done
    );
    r.live(&[": You have entered Singing Caverns."]);
    assert!(
        r.guide
            .view()
            .zones
            .iter()
            .find(|z| z.area == "Whakapanu Island")
            .unwrap()
            .done
    );
}

#[test]
fn the_queue_keeps_one_place_and_a_few_reminders() {
    let mk = |key: &str, body: Body, category| Prompt::new(key.into(), category, false, body);
    let zone = |a: &str| {
        mk(
            a,
            Body::Town {
                area: a.into(),
                next: None,
            },
            Category::Zone,
        )
    };
    let mut q = Queue::default();
    q.push(0, zone("a"));
    q.push(
        1,
        mk("r1", Body::Passives { points: 1 }, Category::Reminder),
    );
    q.push(2, zone("b"));
    assert_eq!(q.len(), 2, "the older place went");
    q.push(
        3,
        mk("r2", Body::Passives { points: 1 }, Category::Reminder),
    );
    q.push(
        4,
        mk("r3", Body::Passives { points: 1 }, Category::Reminder),
    );
    assert_eq!(q.len(), queue::MAX_WAITING);
    assert_eq!(
        q.pop(5).unwrap().key,
        "b",
        "the oldest reminder was dropped first"
    );
    // Reminders wait as long as they are relevant: not stale.
    assert_eq!(q.pop(5 + queue::STALE_SECS + 10).unwrap().key, "r2");
    // The shell drops the ones the log resolved.
    q.retain(|p| p.key != "r3");
    assert!(q.is_empty());
    // A place prompt goes stale.
    q.push(100, zone("c"));
    assert!(q.head_is_a_place());
    assert!(q.pop(100 + queue::STALE_SECS + 1).is_none());
}

#[test]
fn a_prompt_the_hud_refused_stays_at_the_head_until_stale() {
    let mut q = Queue::default();
    let p = |k: &str| Prompt {
        key: k.into(),
        category: Category::Map,
        guide: false,
        highlights: Vec::new(),
        body: Body::Content {
            area: k.into(),
            mechanic: Mechanic::Breach,
        },
    };
    q.push(0, p("a"));
    q.push(
        1,
        Prompt {
            key: "b".into(),
            category: Category::Reminder,
            guide: true,
            highlights: Vec::new(),
            body: Body::Passives { points: 1 },
        },
    );
    // Peeked (the HUD refused it): still first, nothing lost.
    assert_eq!(q.peek(2).unwrap().key, "a");
    assert_eq!(q.peek(3).unwrap().key, "a");
    assert_eq!(q.len(), 2);
    // Shown: taken.
    assert_eq!(q.pop(4).unwrap().key, "a");
    // A reminder is never stale; a place prompt is (see the test above).
    assert_eq!(q.peek(1 + queue::STALE_SECS + 1).unwrap().key, "b");
}

#[test]
fn a_zone_prompt_closes_itself_when_the_log_shows_the_zone_left_forward() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    let zone = p[0].clone();
    assert!(r.guide.relevant(&zone));
    assert_eq!(r.guide.open_prompts().len(), 1);
    r.live(&[": You have entered The Grelwood."]);
    assert!(!r.guide.relevant(&zone), "left forward: done");
    assert!(r.guide.open_prompts().iter().all(|o| o.key != zone.key));
}

#[test]
fn done_marks_the_zone_in_the_guide_and_survives_a_restart() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Mud Burrow."]);
    assert!(r.guide.mark_done(&p[0].key));
    assert!(r.guide.open_prompts().is_empty());
    let view = r.guide.view();
    assert!(
        view.zones
            .iter()
            .find(|z| z.area == "Mud Burrow")
            .unwrap()
            .done
    );
    assert_eq!(r.guide.marked(), ["Mud Burrow"]);
    // A new session restores the marks: no zone prompt for a zone marked done.
    let mut again = Run::new();
    again.guide.set_marked(&r.guide.marked());
    assert!(again.live(&[": You have entered Mud Burrow."]).is_empty());
    assert!(!again.guide.mark_done("nothing:open"));
}

#[test]
fn dismiss_hides_a_prompt_until_the_next_zone_or_level() {
    let mut r = Run::new();
    r.cfg.cooldown_secs = MIN_COOLDOWN_SECS;
    r.backfill(&[": Test_Char (Warrior) is now level 7"]);
    r.live(&[": You have entered Clearfell Encampment."]);
    r.live(&[": Test_Char (Warrior) is now level 8"]);
    let entered = r.now;
    let idle = r.guide.tick(entered + IDLE_SECS + 1, &r.cfg).unwrap();
    r.guide.shown(&idle, entered + IDLE_SECS + 1);
    r.guide.dismiss(&idle.key);
    assert!(!r.guide.relevant(&idle));
    // Long after any cooldown, still in the same zone: not back.
    assert!(r.guide.tick(entered + 10_000, &r.cfg).is_none());
    // A level-up starts over: the reminder may come back.
    r.live(&[": Test_Char (Warrior) is now level 9"]);
    let later = r.now;
    assert!(r.guide.tick(later + 10_000, &r.cfg).is_some());
}

#[test]
fn a_level_prompt_closes_once_the_point_is_spent() {
    let mut r = Run::new();
    r.backfill(&[": Test_Char (Warrior) is now level 3"]);
    let p = r.live(&[": Test_Char (Warrior) is now level 4"]);
    assert!(r.guide.relevant(&p[0]));
    r.live(&["Successfully allocated passive skill id: test_node1, name: Test Node"]);
    assert!(!r.guide.relevant(&p[0]));
}

#[test]
fn done_on_the_trial_stops_its_reminder() {
    let mut r = Run::new();
    r.live(&[
        ": Test_Char (Warrior) is now level 22",
        ": You have entered Traitor's Passage.",
        ": You have entered The Halani Gates.",
    ]);
    let p = r.live(&[": You have entered The Ardura Caravan."]);
    let trial = p
        .iter()
        .find(|p| matches!(p.body, Body::Trial { .. }))
        .unwrap();
    assert!(r.guide.mark_done(&trial.key));
    assert_eq!(r.guide.view().trial, None);
}

#[test]
fn reminders_about_leaving_a_zone_last_until_the_next_entry() {
    let mut r = Run::new();
    r.live(&[": You have entered Clearfell."]);
    let p = r.live(&[": You have entered The Grelwood."]);
    let side = p
        .iter()
        .find(|p| matches!(p.body, Body::SkippedSide { .. }))
        .unwrap()
        .clone();
    assert!(r.guide.relevant(&side));
    r.live(&[": You have entered The Red Vale."]);
    assert!(!r.guide.relevant(&side));
}

/// The mini HUD as the shell drives it (`active_guide.rs::pump`): the pill on screen, a
/// busy flag (the F2 badge or the overlay) and the pill ids.
struct FakeHud {
    on_screen: Option<(u64, Prompt)>,
    busy: bool,
    next_id: u64,
}

struct Shell {
    run: Run,
    pump: Pump,
    hud: FakeHud,
}

impl Shell {
    fn new() -> Self {
        let mut run = Run::new();
        run.show = false;
        Self {
            run,
            pump: Pump::default(),
            hud: FakeHud {
                on_screen: None,
                busy: false,
                next_id: 1,
            },
        }
    }

    /// One log line, then the pump runs until it settles (as `on_events` does).
    fn enter(&mut self, area: &str) {
        self.observe(area);
        self.settle();
    }

    fn observe(&mut self, area: &str) {
        let made = self
            .run
            .feed(&[&format!(": You have entered {area}.")], true);
        for p in made {
            self.pump.queue.push(self.run.now, p);
        }
    }

    fn decide(&mut self) -> Step {
        let on_screen = self.hud.on_screen.as_ref().map(|(id, _)| *id);
        let free = !self.hud.busy && on_screen.is_none();
        self.pump
            .next(&self.run.guide, on_screen, free, self.run.now)
    }

    /// The HUD draws `prompt` (outside the shell's lock), then the shell confirms it.
    fn show(&mut self, prompt: Prompt) {
        let id = self.hud.next_id;
        self.hud.next_id += 1;
        self.hud.on_screen = Some((id, prompt.clone()));
        if !self
            .pump
            .shown(&mut self.run.guide, id, prompt, self.run.now)
        {
            self.hud.on_screen = None;
        }
    }

    fn settle(&mut self) {
        for _ in 0..8 {
            match self.decide() {
                Step::Idle | Step::Wait => return,
                Step::Close(id) => {
                    if self.hud.on_screen.as_ref().is_some_and(|(i, _)| *i == id) {
                        self.hud.on_screen = None;
                    }
                }
                Step::Show(p) => self.show(p),
            }
        }
        panic!("the pump never settled");
    }

    /// The pill on screen, if any, is about the area the player is in.
    fn assert_matches_zone(&self) {
        let Some((_, p)) = &self.hud.on_screen else {
            return;
        };
        if let Some(place) = p.place() {
            let here = self.run.guide.area().map(normalize);
            assert_eq!(
                Some(normalize(place)),
                here,
                "the pill shows {place} but the player is in {here:?}"
            );
            let expected = self.run.guide.highlights_of(place);
            assert_eq!(
                p.highlights, expected,
                "the pill's highlights are {place}'s"
            );
        }
    }

    fn on_screen_place(&self) -> Option<String> {
        self.hud
            .on_screen
            .as_ref()
            .and_then(|(_, p)| p.place().map(str::to_string))
    }
}

/// The test20 bug: the pill said "Hunting Grounds" while the player stood in Cemetery of
/// the Eternals. A zone the route counts as gone past (a hub the player comes back to) must
/// still get its own pill, and the old zone's pill must never stay.
#[test]
fn the_pill_follows_the_zone_back_to_a_hub() {
    let mut sh = Shell::new();
    for z in [
        "Clearfell",
        "The Grelwood",
        "The Red Vale",
        "The Grim Tangle",
        "Cemetery of the Eternals",
        "Tomb of the Consort",
        "Mausoleum of the Praetor",
        "Hunting Grounds",
    ] {
        sh.enter(z);
        sh.assert_matches_zone();
        assert_eq!(sh.on_screen_place().as_deref(), Some(z));
    }
    // Back to the Cemetery by waypoint (more than the cooldown later).
    sh.run.now += 200;
    sh.enter("Cemetery of the Eternals");
    sh.assert_matches_zone();
    assert_eq!(
        sh.on_screen_place().as_deref(),
        Some("Cemetery of the Eternals")
    );
    // Gone past by the route: its highlights still show, and none is struck for it (only
    // a click or a live log line marks a to-do; change `guide-window`).
    let (_, p) = sh.hud.on_screen.as_ref().unwrap();
    assert!(!p.highlights.is_empty() && p.highlights.iter().all(|h| !h.done));
}

/// The race behind the stale pill: the pump picked a zone's prompt, the log moved to
/// another zone while the HUD drew it, and the old pill must not stay on screen.
#[test]
fn a_zone_change_while_the_hud_draws_never_leaves_the_old_pill() {
    let mut sh = Shell::new();
    sh.enter("Clearfell");
    sh.run.now += 200;
    // The pill is held back (the game off screen, the character question).
    sh.hud.on_screen = None;
    sh.hud.busy = true;
    sh.observe("The Grelwood");
    sh.settle();
    assert_eq!(sh.on_screen_place(), None);
    // The badge goes; the pump picks The Grelwood's prompt...
    sh.hud.busy = false;
    let Step::Show(picked) = sh.decide() else {
        panic!("a prompt to show")
    };
    assert_eq!(picked.place(), Some("The Grelwood"));
    // ...and while it draws, the log says the player went on to The Red Vale.
    sh.observe("The Red Vale");
    sh.show(picked);
    assert_eq!(sh.on_screen_place(), None, "the outdated pill is refused");
    sh.settle();
    sh.assert_matches_zone();
    assert_eq!(sh.on_screen_place().as_deref(), Some("The Red Vale"));
}

/// A long walk through acts, maps, towns and back, with the HUD sometimes busy: after every
/// step the pill on screen is about the area the player is in, with that area's highlights.
#[test]
fn the_pill_always_matches_the_current_zone() {
    let route = [
        "Clearfell Encampment",
        "Clearfell",
        "Mud Burrow",
        "Clearfell",
        "The Grelwood",
        "Clearfell Encampment",
        "The Grelwood",
        "The Red Vale",
        "The Grelwood",
        "The Grim Tangle",
        "Cemetery of the Eternals",
        "Mausoleum of the Praetor",
        "Cemetery of the Eternals",
        "Tomb of the Consort",
        "Cemetery of the Eternals",
        "Hunting Grounds",
        "Freythorn",
        "Hunting Grounds",
        "Cemetery of the Eternals",
        "Ogham Farmlands",
        "My Hideout",
        "Crypt",
        "Twisted Domain",
        "Rustbowl",
        "Nowhere Special",
        "Willow",
    ];
    for busy_every in [0usize, 2, 3] {
        let mut sh = Shell::new();
        for (i, z) in route.iter().enumerate() {
            sh.run.now += 7;
            sh.hud.busy = busy_every > 0 && i % busy_every == 0;
            sh.enter(z);
            sh.assert_matches_zone();
            // The badge goes away: whatever comes back still matches.
            sh.hud.busy = false;
            sh.settle();
            sh.assert_matches_zone();
            // A tick of the done marks (a highlight ticked in the Guide tab) keeps it right.
            if let Some(h) = sh.run.guide.highlights_of(z).into_iter().find(|h| !h.done) {
                sh.run.guide.tick_highlight(&h.id, true);
                assert!(
                    sh.run
                        .guide
                        .highlights_of(z)
                        .iter()
                        .any(|x| x.id == h.id && x.done)
                );
            }
        }
    }
}

#[test]
fn highlights_done_from_the_log_and_ticks() {
    let mut run = Run::new();
    run.live(&[": You have entered Clearfell."]);
    let hl = run.guide.highlights_of("Clearfell");
    assert!(hl.iter().all(|h| !h.done));
    // Highest priority first: Beira's permanent reward.
    assert_eq!(hl[0].kind, HighlightKind::Reward);
    run.live(&[": You have entered Mud Burrow."]);
    let side = run
        .guide
        .highlights_of("Clearfell")
        .into_iter()
        .find(|h| h.kind == HighlightKind::Side)
        .unwrap();
    // Entering the side zone strikes nothing (change `guide-window`): only a click or a
    // live log line does.
    assert!(!side.done, "nothing is inferred from the zones visited");
    // A tick from the Guide tab, and its undo.
    run.guide.tick_highlight("clearfell:reward", true);
    assert!(
        run.guide
            .highlights_of("Clearfell")
            .iter()
            .any(|h| h.id == "clearfell:reward" && h.done)
    );
    run.guide.tick_highlight("clearfell:reward", false);
    assert!(
        run.guide
            .highlights_of("Clearfell")
            .iter()
            .any(|h| h.id == "clearfell:reward" && !h.done)
    );
    // Ticks survive a relog.
    run.guide.tick_highlight("clearfell:reward", true);
    run.live(&["[INFO Client 77] Connecting to instance server at 1.2.3.4:6112"]);
    run.guide
        .observe(&Signal::Login, run.now, true, &Config::default(), &[]);
    assert!(
        run.guide
            .ticked()
            .contains(&("clearfell:reward".to_string(), true))
    );
    // The Guide tab's card for the place the player is in.
    run.live(&[": You have entered Crypt."]);
    let place = run.guide.view().place.unwrap();
    assert_eq!((place.area.as_str(), place.kind), ("Crypt", "map"));
    assert!(place.highlights.len() >= 3);
}

/// Two pumps interleave: A picks The Grelwood, B picks and fully shows The Red Vale, then
/// A's draw lands (outdated). B's prompt must stay current and come back on screen.
#[test]
fn an_outdated_draw_never_drops_a_newer_prompt() {
    let mut sh = Shell::new();
    sh.enter("Clearfell");
    sh.run.now += 200;
    sh.hud.on_screen = None;
    sh.hud.busy = true;
    sh.observe("The Grelwood");
    sh.settle();
    sh.hud.busy = false;
    let Step::Show(a) = sh.decide() else {
        panic!("A picks a prompt")
    };
    assert_eq!(a.place(), Some("The Grelwood"));
    sh.observe("The Red Vale");
    let Step::Show(b) = sh.decide() else {
        panic!("B picks a prompt")
    };
    assert_eq!(b.place(), Some("The Red Vale"));
    sh.show(b);
    assert_eq!(sh.on_screen_place().as_deref(), Some("The Red Vale"));
    // A's draw lands over B's and is refused (its pill hidden).
    sh.show(a);
    assert_eq!(sh.on_screen_place(), None);
    assert_eq!(
        sh.pump.current().and_then(|(_, p)| p.place()),
        Some("The Red Vale")
    );
    sh.settle();
    sh.assert_matches_zone();
    assert_eq!(sh.on_screen_place().as_deref(), Some("The Red Vale"));
}

/// The route passing a zone strikes none of its to-dos (change `guide-window`); a tick and
/// an untick are the player's, and a tick refreshes the pill on screen in place.
#[test]
fn unticks_override_the_log_and_ticks_refresh_the_pill() {
    let mut sh = Shell::new();
    sh.enter("Clearfell");
    sh.enter("The Grelwood");
    assert!(
        sh.run
            .guide
            .highlights_of("Clearfell")
            .iter()
            .all(|h| !h.done)
    );
    sh.run.guide.tick_highlight("clearfell:reward", true);
    assert!(
        sh.run
            .guide
            .highlights_of("Clearfell")
            .iter()
            .any(|h| h.id == "clearfell:reward" && h.done)
    );
    sh.run.guide.tick_highlight("clearfell:reward", false);
    assert!(
        sh.run
            .guide
            .highlights_of("Clearfell")
            .iter()
            .any(|h| h.id == "clearfell:reward" && !h.done)
    );
    let id = sh.run.guide.highlights_of("The Grelwood")[0].id.clone();
    sh.run.guide.tick_highlight(&id, true);
    let (pill, p) = sh.pump.refresh_current(&sh.run.guide).expect("changed");
    assert_eq!(Some(pill), sh.hud.on_screen.as_ref().map(|(i, _)| *i));
    assert!(p.highlights.iter().any(|h| h.id == id && h.done));
    assert!(
        sh.pump.refresh_current(&sh.run.guide).is_none(),
        "no change, no update"
    );
}

/// PoE 2 1.0: Acts 5 and 6 are in the data, so their zones show their step.
#[test]
fn an_act_5_or_6_zone_shows_its_step() {
    let mut r = Run::new();
    r.live(&[": Test_Char (Duelist) is now level 54"]);
    for (area, act) in [("Oriath Harbour", 5), ("Corrupted Expanse", 6)] {
        let p = r.live(&[&format!(": You have entered {area}.")]);
        assert_eq!(kinds(&p), ["zone"], "{area}");
        let v = r.guide.view();
        assert_eq!(v.act, Some(act), "{area}");
        assert!(v.place.is_some(), "{area}");
    }
}

// Change `guide-window`: the player brings back the guide of the place they are in.

#[test]
fn a_closed_zone_guide_comes_back_for_the_zone_the_player_is_in() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    let key = p[0].key.clone();
    // ✕: closed, and nothing brings it back while the player stays.
    r.guide.dismiss(&key);
    assert!(!r.guide.relevant(&p[0]));
    // The zone guide hotkey: the same prompt, relevant again, with its highlights.
    let again = r.guide.reopen().expect("the zone's guide");
    assert_eq!(again.key, key);
    assert_eq!(again.place(), Some("Clearfell"));
    assert!(!again.highlights.is_empty());
    assert!(r.guide.relevant(&again));
    // Closed again and brought back again: the state was only hidden.
    r.guide.dismiss(&key);
    assert!(!r.guide.relevant(&again));
    assert_eq!(r.guide.reopen().map(|p| p.key), Some(key.clone()));
    // A new zone still shows its own prompt on its own, and the old one is gone.
    let next = r.live(&[": You have entered Mud Burrow."]);
    assert!(kinds(&next).contains(&"zone"), "{next:?}");
    assert!(!r.guide.relevant(&again));
}

#[test]
fn a_zone_marked_done_can_still_be_brought_back_while_there() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    r.guide.shown(&p[0], r.now);
    assert!(r.guide.mark_done(&p[0].key));
    assert!(!r.guide.relevant(&p[0]));
    let again = r.guide.reopen().unwrap();
    assert!(r.guide.relevant(&again));
    // ✓ on the zone closes it; its to-dos stay as they were (only a click on a row or a
    // live log line marks one).
    assert!(again.highlights.iter().all(|h| !h.done));
    // Coming back later to the zone marked done prompts nothing on its own, as before.
    r.live(&[": You have entered Clearfell Encampment."]);
    assert!(r.live(&[": You have entered Clearfell."]).is_empty());
}

#[test]
fn reopening_ignores_the_cooldown_and_the_category_switches() {
    let mut r = Run::new();
    r.cfg.zone = false;
    r.cfg.maps = false;
    assert!(r.live(&[": You have entered Clearfell."]).is_empty());
    // The player asked: shown anyway.
    assert_eq!(r.guide.reopen().map(|p| p.category), Some(Category::Zone));
    // A town: the town's prompt with its next zone.
    r.live(&[": You have entered Clearfell Encampment."]);
    let town = r.guide.reopen().unwrap();
    assert!(matches!(town.body, Body::Town { .. }), "{town:?}");
    // A map.
    r.live(&[": You have entered Arid Plains."]);
    assert!(matches!(
        r.guide.reopen().map(|p| p.body),
        Some(Body::Map { .. })
    ));
}

#[test]
fn nothing_to_reopen_without_a_known_place() {
    let mut r = Run::new();
    assert_eq!(r.guide.reopen(), None, "no zone yet");
    r.live(&[": You have entered Felled Hideout."]);
    assert_eq!(r.guide.reopen(), None);
    r.live(&[": You have entered Some Made Up Place."]);
    assert_eq!(r.guide.reopen(), None);
}

#[test]
fn the_pump_shows_a_reopened_prompt_once_the_hud_is_free() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    let mut pump = Pump::default();
    pump.queue.push(r.now, p[0].clone());
    let Step::Show(first) = pump.next(&r.guide, None, true, r.now) else {
        panic!("shown")
    };
    assert!(pump.shown(&mut r.guide, 1, first.clone(), r.now));
    // ✕ closes it: the pill hides, nothing waits.
    r.guide.dismiss(&first.key);
    assert_eq!(pump.close(&first.key), Some(1));
    assert_eq!(pump.next(&r.guide, None, true, r.now), Step::Idle);
    // The hotkey: back, as soon as it may show (it waits only for the character question).
    let again = r.guide.reopen().unwrap();
    pump.reopen(r.now, again.clone());
    assert_eq!(pump.next(&r.guide, None, false, r.now), Step::Wait);
    assert_eq!(
        pump.next(&r.guide, None, true, r.now),
        Step::Show(again.clone())
    );
    assert!(pump.shown(&mut r.guide, 2, again, r.now));
    assert_eq!(pump.current().map(|(id, _)| *id), Some(2));
    assert_eq!(pump.next(&r.guide, Some(2), true, r.now), Step::Idle);
}

// Change `guide-window`: the to-dos follow the log while the player stays in the zone.

fn done(p: &Prompt, id: &str) -> bool {
    p.highlights.iter().any(|h| h.id == id && h.done)
}

/// The data with a death line for The Bloated Miller (`riverbank:boss`), as launch day
/// adds them: the shipped data has no boss pattern until the death lines are confirmed.
fn with_death_line(r: &mut Run) {
    let mut campaign = r.guide.campaign.clone();
    let z = campaign.find("The Riverbank").expect("The Riverbank");
    let boss = campaign.zones[z]
        .highlights
        .iter_mut()
        .find(|h| h.id == "riverbank:boss")
        .expect("riverbank:boss");
    boss.done_when = vec![super::data::DoneWhen {
        npc: Some("The Bloated Miller".into()),
        says: Some("at last".into()),
        ..Default::default()
    }];
    r.guide.campaign = Box::leak(Box::new(campaign));
}

#[test]
fn a_boss_death_line_checks_the_to_do_off_while_the_zone_stays_the_same() {
    let mut r = Run::new();
    with_death_line(&mut r);
    let p = r.live(&[": You have entered The Riverbank."]);
    let mut pump = Pump::default();
    pump.queue.push(r.now, p[0].clone());
    let Step::Show(first) = pump.next(&r.guide, None, true, r.now) else {
        panic!("shown")
    };
    assert!(!done(&first, "riverbank:boss"));
    assert!(pump.shown(&mut r.guide, 1, first, r.now));
    // Local chat of a player (one-word name) and another NPC: nothing.
    r.live(&[
        "Party_Pal: The Bloated Miller is easy",
        "Count Geonor: Not here.",
    ]);
    assert_eq!(pump.refresh_current(&r.guide), None);
    // The boss's opening line: not done yet (the fight has not even started).
    r.live(&["The Bloated Miller: More meat for the grinder!"]);
    assert_eq!(pump.refresh_current(&r.guide), None);
    assert!(r.guide.marks().logged.is_empty());
    // Its death line: done, and the pill on screen gets the new state (same pill id).
    assert!(r.live(&["The Bloated Miller: Rest... at last."]).is_empty());
    let (id, now) = pump.refresh_current(&r.guide).expect("updated in place");
    assert_eq!(id, 1);
    assert!(done(&now, "riverbank:boss"));
    assert_eq!(r.guide.area(), Some("The Riverbank"));
    // Nothing more to update afterwards.
    assert_eq!(pump.refresh_current(&r.guide), None);
}

#[test]
fn a_line_in_another_zone_completes_nothing_there() {
    let mut r = Run::new();
    with_death_line(&mut r);
    r.live(&[
        ": You have entered Clearfell.",
        "The Bloated Miller: At last.",
    ]);
    assert!(r.guide.marks().logged.is_empty());
    r.live(&[": You have entered The Riverbank."]);
    let marks = r.guide.marks();
    assert!(marks.logged.is_empty());
    r.live(&["The Bloated Miller: At last."]);
    assert_eq!(r.guide.marks().logged, vec!["riverbank:boss".to_string()]);
}

#[test]
fn a_click_ticks_or_unticks_any_to_do_and_wins_over_the_log() {
    let mut r = Run::new();
    with_death_line(&mut r);
    r.live(&[
        ": You have entered The Riverbank.",
        "The Bloated Miller: At last.",
    ]);
    let boss = |g: &ActiveGuide| {
        g.highlights_of("The Riverbank")
            .into_iter()
            .find(|h| h.id == "riverbank:boss")
            .unwrap()
            .done
    };
    assert!(boss(&r.guide));
    r.guide.tick_highlight("riverbank:boss", false);
    assert!(!boss(&r.guide));
    r.guide.tick_highlight("riverbank:mechanic", true);
    assert!(
        r.guide
            .highlights_of("The Riverbank")
            .iter()
            .any(|h| h.id == "riverbank:mechanic" && h.done)
    );
}

#[test]
fn marks_persist_per_character_through_the_store() {
    let mut store = MemoryMarks::default();
    let mut r = Run::new();
    with_death_line(&mut r);
    r.live(&[
        ": You have entered The Riverbank.",
        "The Bloated Miller: At last.",
    ]);
    r.guide.tick_highlight("riverbank:mechanic", true);
    store.save("char-a", &r.guide.marks());
    // Another character starts from their own (empty) marks.
    let mut b = Run::new();
    b.guide.set_marks(&store.load("char-b"));
    b.live(&[": You have entered The Riverbank."]);
    assert!(
        b.guide
            .highlights_of("The Riverbank")
            .iter()
            .all(|h| !h.done)
    );
    // The app starts again: character A's marks come back.
    let mut again = Run::new();
    again.guide.set_marks(&store.load("char-a"));
    again.live(&[": You have entered The Riverbank."]);
    let h = again.guide.highlights_of("The Riverbank");
    assert!(h.iter().any(|h| h.id == "riverbank:boss" && h.done));
    assert!(h.iter().any(|h| h.id == "riverbank:mechanic" && h.done));
    // The marks survive a login (the shell swaps them when the character changes).
    again.live(&["Async connecting to sjc01.login.pathofexile2.com:20481"]);
    assert_eq!(again.guide.marks(), store.load("char-a"));
    // The JSON kept on disk.
    let json = serde_json::to_value(store.load("char-a")).unwrap();
    assert_eq!(json["logged"][0], "riverbank:boss");
    assert_eq!(json["ticked"][0][0], "riverbank:mechanic");
}

// The test27 bug (change `guide-window`): entering a zone, even a new one, showed every
// to-do struck. Only a click or a live log line, after the zone was entered live, for a
// known character, marks a to-do.

#[test]
fn the_history_read_at_start_never_marks_a_to_do() {
    let mut r = Run::new();
    with_death_line(&mut r);
    // An old run in the history: the boss died, the route went far past The Riverbank.
    r.backfill(&[
        ": You have entered Clearfell.",
        ": You have entered The Riverbank.",
        "The Bloated Miller: Rest... at last.",
        ": You have entered Clearfell Encampment.",
        ": You have entered The Grelwood.",
        ": You have entered The Red Vale.",
    ]);
    assert!(r.guide.marks().logged.is_empty());
    // Entering a zone now (one the old run passed, and a new one): nothing struck.
    for zone in ["The Riverbank", "The Grim Tangle"] {
        r.live(&[&format!(": You have entered {zone}.")]);
        assert!(
            r.guide.highlights_of(zone).iter().all(|h| !h.done),
            "{zone}"
        );
    }
    assert_eq!(r.guide.marks(), HighlightMarks::default());
}

#[test]
fn a_live_line_counts_only_in_a_zone_entered_live() {
    let mut r = Run::new();
    with_death_line(&mut r);
    // The place comes from the history; the death line is live but the zone was not
    // entered this session: nothing.
    r.backfill(&[": You have entered The Riverbank."]);
    r.live(&["The Bloated Miller: At last."]);
    assert!(r.guide.marks().logged.is_empty());
    // Entered live (again, the same zone): now it counts.
    r.live(&[
        ": You have entered The Riverbank.",
        "The Bloated Miller: At last.",
    ]);
    assert_eq!(r.guide.marks().logged, vec!["riverbank:boss".to_string()]);
}

#[test]
fn without_a_known_character_nothing_is_marked() {
    let mut r = Run::new();
    with_death_line(&mut r);
    r.guide.set_owner_known(false);
    r.live(&[
        ": You have entered The Riverbank.",
        "The Bloated Miller: At last.",
    ]);
    r.guide.tick_highlight("riverbank:mechanic", true);
    assert_eq!(r.guide.marks(), HighlightMarks::default());
    assert!(
        r.guide
            .highlights_of("The Riverbank")
            .iter()
            .all(|h| !h.done)
    );
    // The character is confirmed: the next live line counts.
    r.guide.set_owner_known(true);
    r.live(&["The Bloated Miller: At last."]);
    assert_eq!(r.guide.marks().logged, vec!["riverbank:boss".to_string()]);
}

#[test]
fn a_zone_never_completed_shows_every_to_do_unmarked() {
    let mut r = Run::new();
    // The route goes past zones the player never cleared (or the data's order differs
    // from the game's); a zone marked ✓ by the player too.
    let p = r.live(&[": You have entered Clearfell."]);
    assert!(r.guide.mark_done(&p[0].key));
    r.live(&[
        ": You have entered The Grelwood.",
        ": You have entered The Red Vale.",
        ": You have entered Mud Burrow.",
    ]);
    for zone in ["Clearfell", "The Grelwood", "The Riverbank", "Mud Burrow"] {
        assert!(
            r.guide.highlights_of(zone).iter().all(|h| !h.done),
            "{zone}"
        );
    }
}

#[test]
fn a_zone_marked_by_one_character_is_not_marked_for_another() {
    let mut store = MemoryMarks::default();
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    assert!(r.guide.mark_done(&p[0].key));
    assert_eq!(r.guide.marks().zones, vec!["Clearfell".to_string()]);
    store.save("char-a", &r.guide.marks());
    // Character B logs in (the shell loads B's marks) and enters Clearfell: a pill, and
    // nothing checked in the zone list or the highlights.
    r.live(&["Async connecting to sjc01.login.pathofexile2.com:20481"]);
    r.guide.set_marks(&store.load("char-b"));
    r.now += 3_600;
    let p = r.live(&[": You have entered Clearfell."]);
    assert!(kinds(&p).contains(&"zone"), "{p:?}");
    let view = r.guide.view();
    let clearfell = view.zones.iter().find(|z| z.area == "Clearfell").unwrap();
    assert!(clearfell.tasks.iter().all(|t| !t.done));
    assert!(r.guide.highlights_of("Clearfell").iter().all(|h| !h.done));
    // Character A again: the ✓ comes back.
    r.guide.set_marks(&store.load("char-a"));
    assert_eq!(r.guide.marks().zones, vec!["Clearfell".to_string()]);
}

#[test]
fn the_zone_check_without_a_known_character_marks_nothing() {
    let mut r = Run::new();
    r.guide.set_owner_known(false);
    let p = r.live(&[": You have entered Clearfell."]);
    assert!(r.guide.mark_done(&p[0].key));
    assert_eq!(r.guide.marks(), HighlightMarks::default());
}

// Feedback on test28 (change `guide-window`): the Guide tab and the in-game window share
// the same marks through `click`, in both directions, for any zone.

#[test]
fn a_tick_in_the_guide_tab_redraws_the_in_game_window_and_is_kept() {
    let mut store = MemoryMarks::default();
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    let mut pump = Pump::default();
    pump.queue.push(r.now, p[0].clone());
    let Step::Show(first) = pump.next(&r.guide, None, true, r.now) else {
        panic!("shown")
    };
    assert!(pump.shown(&mut r.guide, 7, first, r.now));
    // The tab ticks a to-do of the zone on screen: the pill gets it in place.
    let tab = Click::Highlight {
        id: "clearfell:reward".into(),
        done: true,
    };
    let (pill, now) = click(&mut r.guide, &mut pump, &tab).expect("redrawn");
    assert_eq!(pill, 7);
    assert!(done(&now, "clearfell:reward"));
    store.save("char-a", &r.guide.marks());
    assert_eq!(
        store.load("char-a").ticked,
        vec![("clearfell:reward".to_string(), true)]
    );
    // A to-do of another zone (not the one on screen): kept, the pill unchanged.
    let other = Click::Highlight {
        id: "riverbank:boss".into(),
        done: true,
    };
    assert_eq!(click(&mut r.guide, &mut pump, &other), None);
    let view = r.guide.view();
    let riverbank = view
        .zones
        .iter()
        .find(|z| z.area == "The Riverbank")
        .unwrap();
    assert!(
        riverbank
            .highlights
            .iter()
            .any(|h| h.id == "riverbank:boss" && h.done)
    );
}

#[test]
fn a_tick_in_the_in_game_window_shows_in_the_guide_tab() {
    let mut r = Run::new();
    r.live(&[": You have entered Clearfell."]);
    let mut pump = Pump::default();
    // The pill's row (same path as the tab): the tab's card and zone list show it.
    click(
        &mut r.guide,
        &mut pump,
        &Click::Highlight {
            id: "clearfell:reward".into(),
            done: true,
        },
    );
    let view = r.guide.view();
    assert!(
        view.place
            .unwrap()
            .highlights
            .iter()
            .any(|h| h.id == "clearfell:reward" && h.done)
    );
    let clearfell = view.zones.iter().find(|z| z.area == "Clearfell").unwrap();
    assert!(
        clearfell
            .highlights
            .iter()
            .any(|h| h.id == "clearfell:reward" && h.done)
    );
    assert!(view.character_known);
}

#[test]
fn the_guide_tab_checks_and_unchecks_any_zone() {
    let mut r = Run::new();
    r.live(&[": You have entered Clearfell."]);
    let mut pump = Pump::default();
    let mark = |done| Click::Zone {
        area: "The Grelwood".into(),
        done,
    };
    click(&mut r.guide, &mut pump, &mark(true));
    let grelwood = |g: &ActiveGuide| {
        g.view()
            .zones
            .into_iter()
            .find(|z| z.area == "The Grelwood")
            .unwrap()
    };
    let z = grelwood(&r.guide);
    assert!(z.checked && z.tasks.iter().all(|t| t.done));
    assert_eq!(r.guide.marks().zones, vec!["The Grelwood".to_string()]);
    click(&mut r.guide, &mut pump, &mark(false));
    let z = grelwood(&r.guide);
    assert!(!z.checked && z.tasks.iter().all(|t| !t.done));
    assert!(r.guide.marks().zones.is_empty());
}

#[test]
fn without_a_confirmed_character_the_guide_tab_writes_nothing() {
    let mut r = Run::new();
    r.guide.set_owner_known(false);
    r.live(&[": You have entered Clearfell."]);
    let mut pump = Pump::default();
    for c in [
        Click::Highlight {
            id: "clearfell:reward".into(),
            done: true,
        },
        Click::Zone {
            area: "Clearfell".into(),
            done: true,
        },
    ] {
        click(&mut r.guide, &mut pump, &c);
    }
    assert_eq!(r.guide.marks(), HighlightMarks::default());
    assert!(!r.guide.view().character_known);
}

#[test]
fn a_zone_check_in_the_guide_tab_closes_its_pill_even_one_brought_back() {
    let mut r = Run::new();
    let p = r.live(&[": You have entered Clearfell."]);
    let mut pump = Pump::default();
    // Closed with ✕, then brought back with "Show in game".
    r.guide.dismiss(&p[0].key);
    let again = r.guide.reopen().unwrap();
    pump.reopen(r.now, again.clone());
    let Step::Show(shown) = pump.next(&r.guide, None, true, r.now) else {
        panic!("shown")
    };
    assert!(pump.shown(&mut r.guide, 3, shown, r.now));
    assert!(r.guide.view().open.iter().any(|o| o.key == again.key));
    // The tab checks Clearfell: the pill closes and the open list drops it.
    click(
        &mut r.guide,
        &mut pump,
        &Click::Zone {
            area: "Clearfell".into(),
            done: true,
        },
    );
    assert!(!r.guide.relevant(&again));
    assert_eq!(pump.next(&r.guide, Some(3), true, r.now), Step::Close(3));
    assert!(r.guide.view().open.iter().all(|o| o.key != again.key));
}

// test29 (change `guide-window`): the shapes of real 1.0 `Client.txt` lines (the zone as
// `[SCENE] Set Source [..]`, a boss's lines as `<Boss>: <text>`), anonymised.

#[test]
fn a_real_death_line_checks_the_boss_off_and_its_battle_cries_do_not() {
    let mut r = Run::new();
    r.live(&["[SCENE] Set Source [Cemetery of the Eternals]"]);
    let boss = |g: &ActiveGuide| {
        g.highlights_of("Cemetery of the Eternals")
            .iter()
            .any(|h| h.id == "cemetery-of-the-eternals:boss" && h.done)
    };
    r.live(&["Lachlann of Endless Lament: Feel the chill of the grave!"]);
    assert!(!boss(&r.guide));
    // Another character of the story with a similar name and words: nothing.
    r.live(&["Lachlann the Lost: At last! It's open! Praise the First Ones!"]);
    assert!(!boss(&r.guide));
    r.live(&["Lachlann of Endless Lament: Together... at last..."]);
    assert!(boss(&r.guide));
}

#[test]
fn yamas_yield_line_checks_her_off() {
    let mut r = Run::new();
    r.live(&[
        "[SCENE] Set Source [Halls of the Dead]",
        "Yama The White: Ahhh! Okay, okay. Yama sees you. You are worthy.",
    ]);
    assert_eq!(
        r.guide.marks().logged,
        vec!["halls-of-the-dead:boss".to_string()]
    );
}

#[test]
fn an_acts_last_boss_is_checked_off_when_the_next_act_is_entered_live() {
    let id = "ogham-manor:boss".to_string();
    // From the history: nothing.
    let mut r = Run::new();
    r.backfill(&["[SCENE] Set Source [Vastiri Outskirts]"]);
    assert!(r.guide.marks().logged.is_empty());
    // Without a confirmed character: nothing.
    let mut r = Run::new();
    r.guide.set_owner_known(false);
    r.live(&["[SCENE] Set Source [Vastiri Outskirts]"]);
    assert!(r.guide.marks().logged.is_empty());
    // Live, by whatever way (the town first): Count Geonor was killed.
    let mut r = Run::new();
    r.live(&[
        "[SCENE] Set Source [Ogham Manor]",
        "[SCENE] Set Source [Clearfell Encampment]",
    ]);
    assert!(r.guide.marks().logged.is_empty());
    r.live(&["[SCENE] Set Source [Vastiri Outskirts]"]);
    assert_eq!(r.guide.marks().logged, vec![id]);
}

#[test]
fn a_silent_boss_that_does_not_bar_the_way_stays_for_the_player_to_tick() {
    // The Rotten Druid writes nothing to the 1.0 log, and the guide does not know its
    // kill to bar the way on: going on marks nothing (the player's click does).
    let mut r = Run::new();
    r.live(&[
        "[SCENE] Set Source [The Grim Tangle]",
        "[SCENE] Set Source [Cemetery of the Eternals]",
    ]);
    assert!(
        r.guide
            .highlights_of("The Grim Tangle")
            .iter()
            .all(|h| !h.done)
    );
}

#[test]
fn the_act_entry_rule_keeps_the_other_rules() {
    let id = "ogham-manor:boss".to_string();
    // (a) The history ends in Vastiri Outskirts; the same zone again live: nothing.
    let mut r = Run::new();
    r.backfill(&["[SCENE] Set Source [Vastiri Outskirts]"]);
    r.live(&["[SCENE] Set Source [Vastiri Outskirts]"]);
    assert!(r.guide.marks().logged.is_empty());
    // (b) After a login, the first live zone of the next act counts.
    r.live(&[
        "Async connecting to sjc01.login.pathofexile2.com:20481",
        "[SCENE] Set Source [Vastiri Outskirts]",
    ]);
    assert_eq!(r.guide.marks().logged, vec![id.clone()]);
    // (c) The player's untick wins over a later entry.
    r.guide.tick_highlight(&id, false);
    r.live(&[
        "[SCENE] Set Source [The Ardura Caravan]",
        "[SCENE] Set Source [Vastiri Outskirts]",
    ]);
    assert!(
        r.guide
            .highlights_of("Ogham Manor")
            .iter()
            .any(|h| h.id == id && !h.done)
    );
}

/// The session of a player in Act 1 (the history a restart reads back): a login, then the
/// zones up to The Grelwood.
const ACT_1_SESSION: [&str; 5] = [
    "Async connecting to sao.login.pathofexile2.com:21271",
    ": You have entered Clearfell Encampment.",
    ": You have entered Clearfell.",
    ": You have entered Mud Burrow.",
    ": You have entered The Grelwood.",
];

#[test]
fn a_restart_keeps_the_marks_and_the_place_and_brings_the_window_back() {
    // Before the update: the player ticks to-dos and marks zones done ✓ in Act 1.
    let mut store = MemoryMarks::default();
    let mut before = Run::new();
    before.live(&ACT_1_SESSION);
    before.guide.tick_highlight("grelwood:quest", true);
    before.guide.tick_highlight("clearfell:reward", true);
    assert!(before.guide.set_zone_mark("Clearfell", true));
    assert!(before.guide.set_zone_mark("Mud Burrow", true));
    store.save("char-a", &before.guide.marks());
    let was = before.guide.view();

    // The update restarts the app while the player stays in The Grelwood: the shell loads
    // the character's marks and reads the same lines back as history.
    let mut after = Run::new();
    after.guide.set_marks(&store.load("char-a"));
    assert!(after.backfill(&ACT_1_SESSION).is_empty());
    let now = after.guide.view();
    assert_eq!(now.act, Some(1));
    assert_eq!(now.act, was.act);
    assert_eq!(now.area, was.area);
    assert_eq!(
        now.zones, was.zones,
        "same zones, same ✓, same to-dos ticked"
    );
    assert_eq!(now.place, was.place);
    assert_eq!(after.guide.marks(), store.load("char-a"));

    // The window comes back once, where the player is, with the ticks.
    let back = after.guide.resume(&after.cfg).expect("the place's window");
    assert!(matches!(&back.body, Body::Zone { area, .. } if area == "The Grelwood"));
    assert!(
        back.highlights
            .iter()
            .any(|h| h.id == "grelwood:quest" && h.done)
    );
    assert!(after.guide.relevant(&back));
    assert!(after.guide.resume(&after.cfg).is_none(), "only once");
}

#[test]
fn the_window_comes_back_after_a_restart_only_as_entering_would_show_it() {
    let restarted = |zone_done: bool, cfg: Config, owner: bool| {
        let mut r = Run::new();
        r.cfg = cfg;
        r.guide.set_owner_known(owner);
        if zone_done {
            r.guide.set_marked(&["The Grelwood".to_string()]);
        }
        r.backfill(&ACT_1_SESSION);
        r
    };
    // A zone marked done ✓ does not show on entry: nor after a restart.
    let mut r = restarted(true, Config::default(), true);
    assert!(r.guide.resume(&r.cfg).is_none());
    // Zone prompts turned off.
    let off = Config {
        zone: false,
        ..Config::default()
    };
    let mut r = restarted(false, off, true);
    assert!(r.guide.resume(&r.cfg).is_none());
    // No confirmed character: it waits for one (the window would show nobody's marks).
    let mut r = restarted(false, Config::default(), false);
    assert!(r.guide.resume(&r.cfg).is_none());
    r.guide.set_owner_known(true);
    assert!(r.guide.resume(&r.cfg).is_some());
    // A town comes back too.
    let mut r = Run::new();
    r.backfill(&ACT_1_SESSION[..2]);
    let back = r.guide.resume(&r.cfg).expect("the town's window");
    assert!(matches!(back.body, Body::Town { .. }));
    // A hideout has no window.
    let mut r = Run::new();
    r.backfill(&[": You have entered Felled Hideout."]);
    assert!(r.guide.resume(&r.cfg).is_none());
}

#[test]
fn a_live_zone_or_login_ends_the_wait_for_the_window() {
    // The player moved on before the window could show: the new zone shows its own.
    let mut r = Run::new();
    r.backfill(&ACT_1_SESSION);
    assert!(kinds(&r.live(&[": You have entered The Red Vale."])).contains(&"zone"));
    assert!(r.guide.resume(&r.cfg).is_none());
    // A login: the place of the history is gone.
    let mut r = Run::new();
    r.backfill(&ACT_1_SESSION);
    r.live(&["Async connecting to sjc01.login.pathofexile2.com:20481"]);
    assert!(r.guide.resume(&r.cfg).is_none());
    // History read with the game closed (the shell cancels): nothing comes back.
    let mut r = Run::new();
    r.backfill(&ACT_1_SESSION);
    r.guide.cancel_resume();
    assert!(r.guide.resume(&r.cfg).is_none());
    // A live session never waits: its prompts show on entry.
    let mut r = Run::new();
    r.live(&ACT_1_SESSION);
    assert!(r.guide.resume(&r.cfg).is_none());
}

// ── Marks made under a zone re-confirmation follow the right character
//    (change `auto-reconfirm-character`) ──

#[test]
fn marks_made_since_a_baseline_move_to_another_character() {
    let marks = |ticked: &[(&str, bool)], logged: &[&str], zones: &[&str]| HighlightMarks {
        ticked: ticked.iter().map(|(i, d)| ((*i).to_string(), *d)).collect(),
        logged: logged.iter().map(|s| (*s).to_string()).collect(),
        zones: zones.iter().map(|s| (*s).to_string()).collect(),
    };
    // Fenrir's marks when the zone recognized him, then what the player did meanwhile.
    let baseline = marks(&[("a", true), ("b", true)], &["boss"], &["Clearfell"]);
    let now = marks(
        &[("a", true), ("b", false), ("c", true)],
        &["boss", "reward"],
        &["Clearfell", "The Grelwood"],
    );
    let delta = now.since(&baseline);
    assert!(!delta.is_empty());
    assert!(baseline.since(&baseline).is_empty());
    // Lyra (the right character) gets exactly those changes, on top of her own marks.
    let mut lyra = marks(&[("z", true)], &[], &["The Riverbank"]);
    delta.apply(&mut lyra);
    assert_eq!(
        lyra,
        marks(
            &[("b", false), ("c", true), ("z", true)],
            &["reward"],
            &["The Grelwood", "The Riverbank"],
        )
    );
    // Applied to the baseline, it gives the marks back: nothing lost on the way.
    let mut again = baseline.clone();
    delta.apply(&mut again);
    assert_eq!(again, now);
    // A removal moves too.
    let undone = marks(&[("a", true)], &[], &[]);
    let delta = undone.since(&baseline);
    let mut other = marks(&[("b", true)], &["boss"], &["Clearfell"]);
    delta.apply(&mut other);
    assert_eq!(other, marks(&[], &[], &[]));
}
