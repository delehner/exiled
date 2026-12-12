//! The test27 bug (change `guide-window`): a `Client.txt` full of an old run's boss death
//! lines, read at start through the real watcher, must mark nothing; entering a zone then
//! shows every to-do unmarked. Synthetic lines only (no real names or chat).

use std::fs;
use std::path::PathBuf;

use guide::active::data::{self, DoneWhen};
use guide::active::{ActiveGuide, Config, HighlightKind, Signal, Task};
use log_watcher::{Event, LogWatcher, TailOptions};

const H: &str = "2026/12/01 20:00:00 1000 abcd1234 [INFO Client 77]";

fn temp_file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("guide");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}-{}.txt", std::process::id()));
    let _ = fs::remove_file(&file);
    file
}

/// The shell's conversion (`src-tauri/src/active_guide.rs`, `signal`).
fn signal(event: Event) -> Option<Signal> {
    match event {
        Event::ZoneEntered { area } => Some(Signal::Zone(area)),
        Event::LevelUp { level, class, .. } => Some(Signal::Level { level, class }),
        Event::CharacterSelect | Event::ClientOpened => Some(Signal::Login),
        Event::NpcLine { speaker, text } => Some(Signal::Npc { speaker, text }),
        Event::SystemLine { text } => Some(Signal::System(text)),
        _ => None,
    }
}

/// The shipped campaign with a death-line pattern on every boss whose name the log can
/// carry (as launch day adds them), and the bosses' names by zone.
fn campaign_with_death_lines() -> (&'static data::Campaign, Vec<(String, String)>) {
    let mut c = data::campaign().clone();
    let mut bosses = Vec::new();
    for z in &mut c.zones {
        let Some(name) = z.tasks.iter().find_map(|t| match t {
            Task::Boss { name } if name.contains([' ', ',']) => Some(name.clone()),
            _ => None,
        }) else {
            continue;
        };
        for h in z
            .highlights
            .iter_mut()
            .filter(|h| h.kind == HighlightKind::Boss)
        {
            h.done_when = vec![DoneWhen {
                npc: Some(name.clone()),
                says: Some("at last".into()),
                ..DoneWhen::default()
            }];
        }
        bosses.push((z.area.clone(), name));
    }
    (Box::leak(Box::new(c)), bosses)
}

fn feed(guide: &mut ActiveGuide, events: Vec<Event>, live: bool, now: &mut u64) {
    for e in events {
        *now += 5;
        if let Some(s) = signal(e) {
            guide.observe(&s, *now, live, &Config::default(), &[]);
        }
    }
}

#[test]
fn an_old_log_full_of_boss_deaths_marks_nothing_and_a_new_zone_shows_unmarked() {
    let (campaign, bosses) = campaign_with_death_lines();
    assert!(bosses.len() > 20, "{}", bosses.len());
    // Two old runs: every campaign zone entered, every boss's death line, levels.
    let mut old = String::from("2026/11/30 18:00:00 ***** LOG FILE OPENING *****\n");
    for run in 0..2 {
        for (i, (area, boss)) in bosses.iter().enumerate() {
            old += &format!("{H} : You have entered {area}.\n");
            old += &format!("{H} {boss}: Rest... at last.\n");
            old += &format!("{H} : Old_Char{run} (Monk) is now level {}\n", i + 2);
        }
        old += "2026/11/30 19:00:00 ***** LOG FILE OPENING *****\n";
    }
    let path = temp_file("replay");
    fs::write(&path, &old).unwrap();
    let mut watcher = LogWatcher::new(
        &path,
        TailOptions {
            backfill_bytes: 4 * 1024 * 1024,
            ..TailOptions::default()
        },
    );
    let mut guide = ActiveGuide::with_campaign(campaign);
    guide.set_owner_known(true);
    let mut now = 1_000;
    let history = watcher.poll().unwrap().expect("the history");
    assert!(history.len() > bosses.len());
    feed(&mut guide, history, false, &mut now);
    assert!(guide.marks().logged.is_empty() && guide.marks().ticked.is_empty());

    // This session: a zone of the old runs and a new one, entered live.
    let mut live = String::new();
    for (area, _) in bosses.iter().take(3) {
        live += &format!("{H} : You have entered {area}.\n");
    }
    fs::write(&path, old.clone() + &live).unwrap();
    let events = watcher.poll().unwrap().expect("the live lines");
    feed(&mut guide, events, true, &mut now);
    for (area, _) in bosses.iter().take(3) {
        let h = guide.highlights_of(area);
        assert!(!h.is_empty() && h.iter().all(|h| !h.done), "{area}: {h:?}");
    }
    assert!(guide.marks().logged.is_empty());

    // Control: the boss of the zone the player is in dies now: that one is marked.
    let (area, boss) = &bosses[2];
    fs::write(
        &path,
        old + &live + &format!("{H} {boss}: Rest... at last.\n"),
    )
    .unwrap();
    let events = watcher.poll().unwrap().expect("the death line");
    feed(&mut guide, events, true, &mut now);
    assert!(
        guide
            .highlights_of(area)
            .iter()
            .any(|h| h.kind == HighlightKind::Boss && h.done)
    );
    assert_eq!(guide.marks().logged.len(), 1);
    let _ = fs::remove_file(&path);
}
