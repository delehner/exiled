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
        E::CharacterSelect => Some(Signal::Login),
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
        Self {
            guide: ActiveGuide::new(),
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
    assert!(clearfell.done && clearfell.tasks.iter().all(|t| t.done));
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
    let mk = |key: &str, body: Body, category| Prompt {
        key: key.into(),
        category,
        guide: false,
        body,
    };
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
