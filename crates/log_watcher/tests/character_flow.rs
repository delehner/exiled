//! The whole character flow (change `character-from-log`), the way the app runs it
//! (`src-tauri/src/game_log.rs` + `gear.rs::follow_log`): log line on disk → events →
//! detected character → record saved in the gear store → the progress the overlay's status
//! line renders. The status payload is compared with `src/lib/fixtures/log-progress-detected.json`,
//! which the front-end test (`src/lib/logCharacter.test.mjs`) renders: if either side changes
//! shape, one of the two tests fails.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use domain::capture::{CharacterId, ProfileStore};
use log_watcher::{Event, Identity, KnownCharacter, LogWatcher, Progress, Source, TailOptions};

const STATUS_FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../src/lib/fixtures/log-progress-detected.json"
));

fn temp_file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("log_watcher");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}-{}.txt", std::process::id()));
    let _ = fs::remove_file(&file);
    file
}

/// The app's side: the detection, the raw progress and the saved records.
#[derive(Default)]
struct App {
    identity: Identity,
    raw: Progress,
    store: ProfileStore,
}

impl App {
    fn roster(&self) -> Vec<KnownCharacter> {
        self.store
            .characters
            .iter()
            .map(|c| KnownCharacter {
                name: c.name.clone(),
                class: c.class.clone(),
                level: c.level,
                last_area: c.last_area.clone(),
                last_area_level: c.last_area_level,
            })
            .collect()
    }

    /// What `game_log.rs` does with each poll's events and `gear.rs::follow_log` with the
    /// report (here one event at a time, as live polls see them).
    fn take(&mut self, events: &[Event]) {
        for event in events {
            let roster = self.roster();
            self.identity.observe(event, &roster);
            self.raw.apply(event);
            self.sync();
        }
    }

    /// The player's answer to "Is X you?" (`answer_log_character`).
    fn answer(&mut self, yes: bool) {
        self.identity.answer(yes);
        self.sync();
    }

    /// `gear.rs::follow_log`: the shown character's record saved and made active.
    fn sync(&mut self) {
        {
            let shown = self.shown();
            if let (Some(name), Some(class)) = (&shown.character, &shown.class) {
                let id = CharacterId::new(name, class).expect("a valid id");
                self.store.remember(
                    &id,
                    shown.level,
                    shown.area.as_deref(),
                    shown.area_level,
                    1_700_000_000,
                );
                assert!(self.store.activate(Some(name)));
            }
        }
    }

    /// The `log-status` progress the status line renders.
    fn shown(&self) -> Progress {
        let mut p = self.raw.clone();
        self.identity.apply_to(&mut p);
        p
    }
}

#[test]
fn log_line_to_saved_record_to_status_line() {
    let path = temp_file("character-flow");
    fs::write(&path, include_str!("fixtures/identity_login.txt")).unwrap();
    let mut watcher = LogWatcher::new(&path, TailOptions::default());
    let mut app = App::default();

    // 1. A login and a level-up of a name the app does not know: asked, nothing saved yet.
    app.take(&watcher.poll().unwrap().unwrap());
    assert!(app.store.characters.is_empty());
    let ask = app.shown().confirm.expect("asks");
    assert_eq!((ask.name.as_str(), ask.level), ("Solo_Monk", 16));
    // The player says "yes, it's me".
    app.answer(true);
    let shown = app.shown();
    assert_eq!(shown.character.as_deref(), Some("Solo_Monk"));
    assert_eq!(shown.level, Some(16));
    assert_eq!(shown.source, Some(Source::Confirmed));
    // The record is saved, active, with its last zone.
    let record = app.store.character("Solo_Monk").expect("record saved");
    assert_eq!((record.class.as_str(), record.level), ("Monk", Some(16)));
    assert_eq!(record.last_area.as_deref(), Some("The Grelwood"));
    assert_eq!(app.store.active.as_deref(), Some("Solo_Monk"));
    // The status line's payload, as the front-end test renders it.
    let payload = serde_json::to_value(&shown).unwrap();
    let expected: serde_json::Value = serde_json::from_str(STATUS_FIXTURE).unwrap();
    assert_eq!(
        payload,
        expected,
        "{}",
        serde_json::to_string_pretty(&payload).unwrap()
    );

    // 2. Back to the character select and in again: no level-up yet. The login's first zone
    // is the last zone of the character played before, and of no other: it is re-confirmed
    // (change `auto-reconfirm-character`), provisionally.
    let mut f = OpenOptions::new().append(true).open(&path).unwrap();
    let h = "2026/12/01 21:00:00 130000000 cff94598 [INFO Client 4242]";
    let d = "2026/12/01 21:00:05 130000500 1186a0e0 [DEBUG Client 4242]";
    write!(
        f,
        "{h} Async connecting to sao.login.pathofexile2.com:21271\r\n\
         {h} [SCENE] Set Source [(null)]\r\n\
         {d} Generating level 16 area \"G1_5\" with seed 1\r\n\
         {h} [SCENE] Set Source [The Grelwood]\r\n"
    )
    .unwrap();
    drop(f);
    let events = watcher.poll().unwrap().unwrap();
    assert!(events.contains(&Event::CharacterSelect));
    app.take(&events);
    let shown = app.shown();
    assert_eq!(shown.character.as_deref(), Some("Solo_Monk"));
    assert_eq!(shown.source, Some(Source::Zone));
    assert!(!shown.unsure);
    assert!(!shown.ask);
    assert_eq!(shown.switches, 2);
    assert_eq!(app.store.characters.len(), 1);

    // 3. In again, into a zone it was not last seen in: nobody is shown as playing (never the
    // previous character's data on a guess), and the app asks in game.
    let mut f = OpenOptions::new().append(true).open(&path).unwrap();
    let h = "2026/12/01 21:10:00 131000000 cff94598 [INFO Client 4242]";
    let d = "2026/12/01 21:10:05 131000500 1186a0e0 [DEBUG Client 4242]";
    write!(
        f,
        "{h} Async connecting to sao.login.pathofexile2.com:21271\r\n\
         {h} [SCENE] Set Source [(null)]\r\n\
         {d} Generating level 15 area \"G1_town\" with seed 1\r\n\
         {h} [SCENE] Set Source [Clearfell Encampment]\r\n"
    )
    .unwrap();
    drop(f);
    app.take(&watcher.poll().unwrap().unwrap());
    let shown = app.shown();
    assert_eq!(shown.character, None);
    assert!(shown.unsure);
    assert!(shown.ask);
    assert_eq!(shown.switches, 3);
    let _ = fs::remove_file(&path);
}

fn events(fixture: &str) -> Vec<Event> {
    fixture
        .lines()
        .filter_map(log_watcher::parse_line)
        .collect()
}

fn names(store: &ProfileStore) -> Vec<&str> {
    store.characters.iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn party_members_are_never_saved() {
    let mut app = App::default();
    app.take(&events(include_str!("fixtures/identity_party.txt")));
    // Unknown names are only asked about: nothing written before the answer.
    assert!(app.store.characters.is_empty());
    assert_eq!(
        app.shown().confirm.map(|c| c.name),
        Some("Mine_Ranger".to_string())
    );
    app.answer(true);
    assert_eq!(names(&app.store), ["Mine_Ranger"]);
    let json = serde_json::to_string(&app.store).unwrap();
    assert!(!json.contains("Party_Pal"), "{json}");
}

#[test]
fn party_member_present_at_login_is_never_written() {
    let fixture = include_str!("fixtures/identity_party_present.txt");
    let first = fixture.find(": Mine_Known").unwrap();
    // Nothing known yet: the party member's level-up is asked about, the store stays empty.
    let mut app = App::default();
    app.take(&events(&fixture[..first]));
    assert!(app.store.characters.is_empty());
    assert_eq!(
        app.shown().confirm.map(|c| c.name),
        Some("Party_Pal".to_string())
    );
    assert_eq!(app.shown().character, None);
    // "No": it is not asked again, and still nothing is written.
    app.answer(false);
    app.take(&events(&fixture[first..]));
    assert!(
        !serde_json::to_string(&app.store)
            .unwrap()
            .contains("Party_Pal")
    );

    // With the player's record already saved: the player's level-ups update it.
    let mut app = App::default();
    let mine = CharacterId::new("Mine_Known", "Ranger").unwrap();
    app.store.remember(&mine, Some(31), None, None, 1);
    app.take(&events(fixture));
    assert_eq!(names(&app.store), ["Mine_Known"]);
    assert_eq!(app.store.character("Mine_Known").unwrap().level, Some(33));
    assert_eq!(app.shown().character.as_deref(), Some("Mine_Known"));
    assert_eq!(app.shown().confirm, None);
}

#[test]
fn records_with_gear_are_never_pushed_out() {
    let mut store = ProfileStore::default();
    for i in 0..domain::capture::MAX_CHARACTERS {
        let id = CharacterId::new(&format!("Char_{i}"), "Monk").unwrap();
        assert!(store.remember(&id, Some(1), None, None, i as u64));
    }
    // Full of records without gear: the oldest makes room.
    let new = CharacterId::new("Newest", "Witch").unwrap();
    assert!(store.remember(&new, None, Some("Zone"), Some(3), 1_000));
    assert!(store.character("Char_0").is_none());
    assert!(store.character("Newest").is_some());
    assert_eq!(store.characters.len(), domain::capture::MAX_CHARACTERS);
}
