//! End-to-end: a synthetic `Client.txt` written, appended, truncated and replaced on disk.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use log_watcher::{Event, LogWatcher, Progress, TailOptions, WatchStatus};

const FIXTURE: &str = include_str!("fixtures/synthetic_client.txt");
const H: &str = "2026/11/29 18:30:00 100500000 cff94598 [INFO Client 4242]";

fn temp_file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("log_watcher");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}-{}.txt", std::process::id()));
    let _ = fs::remove_file(&file);
    file
}

fn append(path: &PathBuf, text: &str) {
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

fn no_backfill() -> TailOptions {
    TailOptions {
        backfill_bytes: 0,
        ..TailOptions::default()
    }
}

#[test]
fn backfill_recovers_state_and_ignores_chat() {
    let path = temp_file("backfill");
    fs::write(&path, FIXTURE).unwrap();
    let mut w = LogWatcher::new(&path, TailOptions::default());
    let events = w.poll().unwrap().unwrap();
    assert_eq!(events.len(), 6, "{events:?}");
    assert_eq!(
        w.progress(),
        &Progress {
            character: Some("Test_Char".into()),
            class: Some("Monk".into()),
            level: Some(3),
            area: Some("The Grelwood".into()),
            area_level: Some(2),
            ..Progress::default()
        }
    );
    assert_eq!(w.poll().unwrap().unwrap(), vec![]);
}

#[test]
fn starts_at_the_end_without_replaying_history() {
    let path = temp_file("from-end");
    fs::write(&path, FIXTURE).unwrap();
    let mut w = LogWatcher::new(&path, no_backfill());
    assert_eq!(w.poll().unwrap().unwrap(), vec![]);
    assert_eq!(w.progress(), &Progress::default());

    // Half a line, then the rest: one event, once.
    append(&path, &format!("{H} : Test_Char (Monk) is no"));
    assert_eq!(w.poll().unwrap().unwrap(), vec![]);
    append(&path, "w level 4\r\n");
    assert_eq!(
        w.poll().unwrap().unwrap(),
        vec![Event::LevelUp {
            character: "Test_Char".into(),
            class: "Monk".into(),
            level: 4
        }]
    );
    assert_eq!(w.progress().level, Some(4));
}

#[test]
fn small_backfill_skips_the_cut_line() {
    let path = temp_file("cut");
    fs::write(&path, FIXTURE).unwrap();
    let last = FIXTURE.trim_end().lines().last().unwrap();
    // Starts in the middle of the last line: nothing complete to read.
    let mut w = LogWatcher::new(
        &path,
        TailOptions {
            backfill_bytes: (last.len() / 2) as u64,
            ..TailOptions::default()
        },
    );
    assert_eq!(w.poll().unwrap().unwrap(), vec![]);
}

#[test]
fn truncation_and_missing_file() {
    let path = temp_file("truncate");
    fs::write(&path, FIXTURE).unwrap();
    let mut w = LogWatcher::new(&path, no_backfill());
    w.poll().unwrap();

    // Shrunk: read again from the start.
    fs::write(&path, format!("{H} : You have entered Clearfell.\r\n")).unwrap();
    assert_eq!(
        w.poll().unwrap().unwrap(),
        vec![Event::ZoneEntered {
            area: "Clearfell".into()
        }]
    );

    // Gone, then back: the new file is read from its start.
    fs::remove_file(&path).unwrap();
    assert_eq!(w.poll().unwrap(), None);
    append(&path, &format!("{H} : Test_Char (Monk) is now level 5\r\n"));
    assert_eq!(w.poll().unwrap().unwrap().len(), 1);
    assert_eq!(w.progress().level, Some(5));
}

#[test]
fn missing_file_until_it_appears() {
    let path = temp_file("late");
    let mut w = LogWatcher::new(&path, TailOptions::default());
    assert_eq!(w.poll().unwrap(), None);
    fs::write(&path, FIXTURE).unwrap();
    // First sight of the file: backfill applies.
    assert_eq!(w.poll().unwrap().unwrap().len(), 6);
}

#[test]
fn large_growth_is_capped() {
    let path = temp_file("cap");
    fs::write(&path, "").unwrap();
    let mut w = LogWatcher::new(
        &path,
        TailOptions {
            backfill_bytes: 0,
            max_read_bytes: 300,
        },
    );
    w.poll().unwrap();
    // Not a system line (no ": "): carries no event.
    let filler = format!("{H} filler line that carries no event\r\n").repeat(50);
    append(&path, &filler);
    append(&path, &format!("{H} : Test_Char (Monk) is now level 7\r\n"));
    assert_eq!(w.poll().unwrap().unwrap().len(), 1);
    assert_eq!(w.progress().level, Some(7));
}

#[test]
fn never_writes_the_file() {
    let path = temp_file("readonly");
    fs::write(&path, FIXTURE).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&path, perms.clone()).unwrap();
    let mut w = LogWatcher::new(&path, TailOptions::default());
    assert!(w.poll().unwrap().is_some());
    assert_eq!(fs::read_to_string(&path).unwrap(), FIXTURE);
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    fs::set_permissions(&path, perms).unwrap();
}

#[test]
fn spawned_watcher_reports_changes_and_stops() {
    let path = temp_file("spawn");
    let (tx, rx) = mpsc::channel();
    let handle = log_watcher::spawn(
        path.clone(),
        TailOptions::default(),
        Duration::from_millis(20),
        move |s| {
            let _ = tx.send(s);
        },
    )
    .unwrap();
    let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(first.status, WatchStatus::FileMissing);

    fs::write(&path, FIXTURE).unwrap();
    let mut snapshot = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    while snapshot.progress.level != Some(3) {
        snapshot = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    assert_eq!(snapshot.status, WatchStatus::Reading);
    assert_eq!(snapshot.progress.area.as_deref(), Some("The Grelwood"));

    drop(handle);
    // The thread ends and drops its sender.
    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(_) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(e) => panic!("watcher did not stop: {e}"),
        }
    }
}

#[test]
fn snapshot_json_shape() {
    let status = serde_json::to_value(WatchStatus::Error("denied".into())).unwrap();
    assert_eq!(
        status,
        serde_json::json!({"state": "error", "message": "denied"})
    );
    let status = serde_json::to_value(WatchStatus::Reading).unwrap();
    assert_eq!(status, serde_json::json!({"state": "reading"}));
}

const SWITCH: &str = include_str!("fixtures/character_switch.txt");

#[test]
fn backfill_after_a_character_switch_does_not_keep_the_old_character() {
    let path = temp_file("switch-backfill");
    fs::write(&path, SWITCH).unwrap();
    let mut w = LogWatcher::new(&path, TailOptions::default());
    w.poll().unwrap().unwrap();
    // Nothing in the log names the new character: unknown, with the new zone.
    assert_eq!(
        w.progress(),
        &Progress {
            area: Some("Test Hideout".into()),
            area_level: Some(65),
            switches: 1,
            login_at: Some("2026/11/30 21:19:07".into()),
            ..Progress::default()
        }
    );
}

#[test]
fn live_switch_forgets_the_old_character_until_the_next_level_up() {
    let path = temp_file("switch-live");
    fs::write(&path, "").unwrap();
    let mut w = LogWatcher::new(&path, no_backfill());
    w.poll().unwrap().unwrap();

    append(
        &path,
        &format!("{H} : Old_Char (Mercenary) is now level 11\r\n"),
    );
    append(&path, &format!("{H} [SCENE] Set Source [Clearfell]\r\n"));
    w.poll().unwrap().unwrap();
    assert_eq!(w.progress().class.as_deref(), Some("Mercenary"));
    assert_eq!(w.progress().switches, 0);

    append(
        &path,
        &format!("{H} Async connecting to sao.login.pathofexile2.com:21271\r\n"),
    );
    let events = w.poll().unwrap().unwrap();
    assert_eq!(events, vec![Event::CharacterSelect]);
    assert_eq!(
        w.progress(),
        &Progress {
            switches: 1,
            login_at: Some("2026/11/29 18:30:00".into()),
            ..Progress::default()
        }
    );

    append(&path, &format!("{H} [SCENE] Set Source [Test Hideout]\r\n"));
    w.poll().unwrap().unwrap();
    assert_eq!(w.progress().character, None);
    assert_eq!(w.progress().level, None);
    assert_eq!(w.progress().area.as_deref(), Some("Test Hideout"));

    append(
        &path,
        &format!("{H} : New_Char (Witch Hunter) is now level 97\r\n"),
    );
    w.poll().unwrap().unwrap();
    assert_eq!(w.progress().character.as_deref(), Some("New_Char"));
    assert_eq!(w.progress().class.as_deref(), Some("Witch Hunter"));
    assert_eq!(w.progress().level, Some(97));
    assert_eq!(w.progress().switches, 1);
}

#[test]
fn passive_lines_are_events_and_chat_cannot_fake_them() {
    let path = temp_file("passives");
    fs::write(&path, include_str!("fixtures/passives.txt")).unwrap();
    let mut w = LogWatcher::new(&path, TailOptions::default());
    let events = w.poll().unwrap().unwrap();
    let at = |s: &str| format!("2026/11/29 18:30:{s}");
    // The points line is passed on as a system line (change `guide-window`).
    assert_eq!(
        events[1],
        Event::SystemLine {
            text: "You have received 2 Passive Skill Points.".into()
        }
    );
    assert_eq!(
        events[2..],
        [
            Event::PassiveAllocated {
                id: "ranged31".into(),
                name: "Careful Aim".into(),
                at: at("02")
            },
            Event::PassiveAllocated {
                id: "AtlasBiomeForestNotable4_".into(),
                name: "Forest Mastery".into(),
                at: at("02")
            },
            Event::PassiveUnallocated {
                id: "ranged31".into(),
                name: "Careful Aim".into(),
                at: at("04")
            },
        ]
    );
    assert_eq!(events.len(), 5, "{events:?}");
}

#[test]
fn spawned_watcher_hands_over_events_with_the_backfill_flag() {
    let path = temp_file("spawn-events");
    fs::write(&path, include_str!("fixtures/passives.txt")).unwrap();
    let (tx, rx) = mpsc::channel();
    let handle = log_watcher::spawn_with_events(
        path.clone(),
        TailOptions::default(),
        Duration::from_millis(20),
        |_| {},
        move |events, backfill| tx.send((events.len(), backfill)).unwrap(),
    )
    .unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), (5, true));
    append(
        &path,
        &format!("{H} Successfully allocated passive skill id: ranged3, name: Stun Buildup\n"),
    );
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), (1, false));
    drop(handle);
}

/// Speed (change `character-profiles`): with plain polling at `FALLBACK_POLL`, a line
/// appended to the log reaches the caller in well under a second.
#[test]
fn a_new_line_arrives_in_under_a_second_by_polling() {
    let path = temp_file("speed-poll");
    append(&path, &format!("{H} : You have entered Clearfell.\r\n"));
    let (tx, rx) = mpsc::channel::<std::time::Instant>();
    let _handle = log_watcher::spawn_with_events(
        path.clone(),
        no_backfill(),
        log_watcher::FALLBACK_POLL,
        |_| {},
        move |events, _| {
            if events
                .iter()
                .any(|e| matches!(e, Event::LevelUp { level: 7, .. }))
            {
                let _ = tx.send(std::time::Instant::now());
            }
        },
    )
    .unwrap();
    // Let the first poll take the file's end.
    std::thread::sleep(Duration::from_millis(400));
    let written = std::time::Instant::now();
    append(&path, &format!("{H} : Speedy (Monk) is now level 7\r\n"));
    let seen = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the line arrives");
    let took = seen.duration_since(written);
    assert!(took < Duration::from_millis(900), "took {took:?}");
    let _ = fs::remove_file(&path);
}

/// With a change notice (the app's folder notification on Windows), the watcher reads at
/// once instead of waiting for the poll: here the fallback is 10 s and the line still
/// arrives within a fraction of a second.
#[test]
fn a_change_notice_wakes_the_watcher_at_once() {
    struct Notice(mpsc::Receiver<()>);
    impl log_watcher::Waiter for Notice {
        fn wait(&mut self, max: Duration) {
            let _ = self.0.recv_timeout(max);
        }
    }
    let path = temp_file("speed-notice");
    append(&path, &format!("{H} : You have entered Clearfell.\r\n"));
    let (notify, notices) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel::<std::time::Instant>();
    let (ready_tx, ready) = mpsc::channel::<()>();
    let _handle = log_watcher::spawn_with_waiter(
        path.clone(),
        no_backfill(),
        Duration::from_secs(10),
        Box::new(Notice(notices)),
        move |_| {
            let _ = ready_tx.send(());
        },
        move |events, _| {
            if events
                .iter()
                .any(|e| matches!(e, Event::LevelUp { level: 8, .. }))
            {
                let _ = tx.send(std::time::Instant::now());
            }
        },
    )
    .unwrap();
    ready
        .recv_timeout(Duration::from_secs(5))
        .expect("first poll");
    let written = std::time::Instant::now();
    append(&path, &format!("{H} : Speedy (Monk) is now level 8\r\n"));
    notify.send(()).unwrap();
    let seen = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the line arrives");
    let took = seen.duration_since(written);
    assert!(took < Duration::from_millis(500), "took {took:?}");
    drop(notify);
    let _ = fs::remove_file(&path);
}
