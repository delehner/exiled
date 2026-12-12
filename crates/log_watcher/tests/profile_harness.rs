//! Regression harness for character switching (change `character-profiles`): scripted
//! `Client.txt` sequences are written to a file, read back through the real tailer and
//! parser ([`LogWatcher`]), fed to the detection ([`Identity`]) and to the one decider of the
//! active profile ([`ProfileStore::follow_log`], what `src-tauri/src/gear.rs::follow_log`
//! runs), and the active profile, its build and what the status line gets are asserted
//! after every step. The lines are synthetic (made-up names), in the formats the game
//! writes; no real `Client.txt` is ever read or copied.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use domain::build_link::BuildLibrary;
use domain::capture::{CharacterId, LogSeen, ProfileBuild, ProfileStore};
use log_watcher::{Hint, Identity, KnownCharacter, LogWatcher, Progress, Source, TailOptions};

const H: &str = "2026/12/12 20:00:00 1300000000 cff94598 [INFO Client 4242]";
const D: &str = "2026/12/12 20:00:00 1300000000 1186a0e0 [DEBUG Client 4242]";
const NOW: u64 = 1_765_000_000;

/// A login, each one a minute after the previous one (the log's time stamps grow).
fn login() -> String {
    static MINUTE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let m = MINUTE.fetch_add(1, std::sync::atomic::Ordering::SeqCst) % 60;
    login_raw().replace("2026/12/12 20:00:00", &format!("2026/12/12 20:{m:02}:00"))
}

fn login_raw() -> String {
    format!(
        "{H} Async connecting to sao.login.pathofexile2.com:21271\r\n\
         {H} Connected to sao.login.pathofexile2.com in 47ms.\r\n\
         {H} [SCENE] Set Source [(null)]\r\n\
         {D} Got Instance Details from login server\r\n\
         {H} Connecting to instance server at 192.0.2.10:21360 \r\n"
    )
}

/// A login at another time stamp (a later session).
fn login_at(stamp: &str) -> String {
    login_raw().replace("2026/12/12 20:00:00", stamp)
}

fn enter(area_level: u32, id: &str, name: &str) -> String {
    format!(
        "{D} Generating level {area_level} area \"{id}\" with seed 1\r\n\
         {H} [SCENE] Set Source [{name}]\r\n\
         {H} : You have entered {name}.\r\n"
    )
}

fn level_up(name: &str, class: &str, level: u32) -> String {
    format!("{H} : {name} ({class}) is now level {level}\r\n")
}

/// The app's side of the pipeline, as `game_log.rs` + `gear.rs` run it.
struct App {
    path: PathBuf,
    watcher: LogWatcher,
    identity: Identity,
    raw: Progress,
    store: ProfileStore,
}

impl App {
    fn new(name: &str, store: ProfileStore) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("profile_harness");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}-{}.txt", std::process::id()));
        fs::write(
            &path,
            "2026/12/12 19:59:00 ***** LOG FILE OPENING *****\r\n",
        )
        .unwrap();
        let mut watcher = LogWatcher::new(&path, TailOptions::default());
        let mut app = Self {
            path,
            watcher: LogWatcher::new("unused", TailOptions::default()),
            identity: Identity::default(),
            raw: Progress::default(),
            store,
        };
        let events = watcher.poll().unwrap().unwrap();
        app.watcher = watcher;
        app.feed(&events);
        app
    }

    fn roster(&self) -> Vec<KnownCharacter> {
        self.store
            .known()
            .map(|c| KnownCharacter {
                name: c.name.clone(),
                class: c.class.clone(),
                level: c.level,
                last_area: c.last_area.clone(),
                last_area_level: c.last_area_level,
            })
            .collect()
    }

    /// Appends `lines` to the log file and reads them back through the tailer.
    fn play(&mut self, lines: &str) {
        let mut f = OpenOptions::new().append(true).open(&self.path).unwrap();
        f.write_all(lines.as_bytes()).unwrap();
        drop(f);
        let events = self.watcher.poll().unwrap().unwrap();
        self.feed(&events);
    }

    fn feed(&mut self, events: &[log_watcher::Event]) {
        for e in events {
            let roster = self.roster();
            self.identity.observe(e, &roster);
            self.raw.apply(e);
            self.sync();
        }
    }

    /// `gear.rs::follow_log` on the status the app would emit.
    fn sync(&mut self) {
        let p = self.shown();
        let id = match (&p.character, &p.class, p.source) {
            (Some(n), Some(c), Some(_)) => CharacterId::new(n, c),
            _ => None,
        };
        let login_at = self.watcher.progress().login_at.clone();
        let seen = match &id {
            Some(id) => LogSeen::Proven {
                id,
                level: p.level,
                area: p.area.as_deref(),
                area_level: p.area_level,
                login_at: login_at.as_deref(),
            },
            None if p.unsure => LogSeen::Unsure {
                login_at: login_at.as_deref(),
            },
            None => LogSeen::Nothing,
        };
        self.store.follow_log(seen, NOW);
    }

    fn shown(&self) -> Progress {
        let mut p = self.raw.clone();
        self.identity.apply_to(&mut p);
        p
    }

    fn answer(&mut self, yes: bool) {
        self.identity.answer(yes);
        self.sync();
    }

    /// The picker (`pick_log_character`): the detection first, then the store.
    fn pick(&mut self, name: &str, class: &str) {
        self.store.adopt(name);
        self.identity.pick(name, class, None);
        let id = CharacterId::new(name, class).unwrap();
        self.store.remember(&id, None, None, None, NOW);
        assert!(self.store.activate(Some(name)));
        self.store.active_login = self.watcher.progress().login_at.clone();
        self.sync();
    }

    /// exiled restarts (or the log setting is turned on again): a new watcher reads the
    /// backfill of the same file and the detection starts over; the store is the one saved.
    fn restart(&mut self) {
        self.watcher = LogWatcher::new(&self.path, TailOptions::default());
        self.identity = Identity::default();
        self.raw = Progress::default();
        let events = self.watcher.poll().unwrap().unwrap();
        self.feed(&events);
    }

    fn active(&self) -> Option<&str> {
        self.store.active.as_deref()
    }

    /// What the Build view gets: the active profile's build code, never another's.
    fn build(&self) -> Option<&str> {
        self.store.active_build().map(|b| b.code.as_str())
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn build(code: &str) -> ProfileBuild {
    ProfileBuild {
        code: code.into(),
        label: None,
        saved_at: NOW,
    }
}

/// Two characters of league `league`, each with its own build; nobody active.
fn two_known(league: &str) -> ProfileStore {
    let mut store = ProfileStore::default();
    store.set_league(Some(league));
    for (name, class, level, code) in [
        ("Alpha_Witch", "Witch", 80, "CODE_ALPHA"),
        ("Beta_Monk", "Monk", 40, "CODE_BETA"),
    ] {
        let id = CharacterId::new(name, class).unwrap();
        store.remember(&id, Some(level), Some("Test Hideout"), Some(65), NOW);
        store.activate(Some(name));
        assert!(store.set_active_build(Some(build(code))));
    }
    store.activate(None);
    store
}

#[test]
fn switch_between_two_known_characters() {
    let mut app = App::new("switch-known", two_known("Dawn"));
    app.play(&login());
    app.play(&enter(65, "Test_Hideout", "Test Hideout"));
    app.play(&level_up("Alpha_Witch", "Infernalist", 81));
    assert_eq!(app.active(), Some("Alpha_Witch"));
    assert_eq!(app.build(), Some("CODE_ALPHA"));
    // Back to the character select: nobody until a proof, never Alpha's build.
    app.play(&login());
    assert_eq!(app.active(), None);
    assert_eq!(app.build(), None);
    assert!(app.shown().unsure);
    app.play(&enter(40, "G3_town", "Ziggurat Encampment"));
    app.play(&level_up("Beta_Monk", "Monk", 41));
    assert_eq!(app.active(), Some("Beta_Monk"));
    assert_eq!(app.build(), Some("CODE_BETA"));
    assert!(!app.shown().unsure);
}

#[test]
fn a_known_level_up_switches_even_without_a_login_line() {
    let mut app = App::new("switch-no-login", two_known("Dawn"));
    app.play(&level_up("Alpha_Witch", "Witch", 81));
    assert_eq!(app.active(), Some("Alpha_Witch"));
    // The login line was missed: the other known character's level-up still switches.
    app.play(&level_up("Beta_Monk", "Invoker", 41));
    assert_eq!(app.active(), Some("Beta_Monk"));
    assert_eq!(app.build(), Some("CODE_BETA"));
}

#[test]
fn switch_without_a_level_up_shows_nobody() {
    let mut app = App::new("switch-no-levelup", two_known("Dawn"));
    app.play(&level_up("Alpha_Witch", "Witch", 81));
    assert_eq!(app.build(), Some("CODE_ALPHA"));
    app.play(&login());
    app.play(&enter(40, "G3_town", "Ziggurat Encampment"));
    app.play(&format!("{H} : You have entered Ziggurat Encampment.\r\n"));
    // Hours of play without a level-up: still the neutral state, never Alpha's data.
    assert_eq!(app.active(), None);
    assert_eq!(app.build(), None);
    let shown = app.shown();
    assert!(shown.unsure);
    assert_eq!(shown.character, None);
    // The player picks Beta in one click.
    app.pick("Beta_Monk", "Monk");
    assert_eq!(app.active(), Some("Beta_Monk"));
    assert_eq!(app.build(), Some("CODE_BETA"));
    // Later reports keep the pick (no stale fallback, no undo).
    app.play(&enter(41, "G3_2", "Jungle Ruins"));
    assert_eq!(app.active(), Some("Beta_Monk"));
}

#[test]
fn relog_of_the_same_character_is_reconfirmed_by_its_zone() {
    let mut app = App::new("relog", two_known("Dawn"));
    app.play(&enter(68, "MapAlpha", "Alpha Map"));
    app.play(&level_up("Alpha_Witch", "Witch", 81));
    app.play(&enter(68, "Alpha_Hideout", "Alpha Hideout"));
    app.play(&login());
    app.play(&enter(68, "Alpha_Hideout", "Alpha Hideout"));
    // Its last zone and no one else's (change `auto-reconfirm-character`): active again with
    // its own build, provisionally.
    assert_eq!(app.active(), Some("Alpha_Witch"));
    assert_eq!(app.build(), Some("CODE_ALPHA"));
    assert_eq!(app.shown().source, Some(Source::Zone));
    assert!(!app.shown().ask);
    app.play(&level_up("Alpha_Witch", "Witch", 82));
    assert_eq!(app.active(), Some("Alpha_Witch"));
    assert_eq!(app.shown().source, Some(Source::LevelUp));
    assert_eq!(app.shown().suggestion, None);
}

#[test]
fn relog_into_another_zone_is_only_a_suggestion_and_asks() {
    let mut app = App::new("relog-elsewhere", two_known("Dawn"));
    app.play(&enter(68, "MapAlpha", "Alpha Map"));
    app.play(&level_up("Alpha_Witch", "Witch", 81));
    app.play(&enter(68, "Alpha_Hideout", "Alpha Hideout"));
    app.play(&login());
    app.play(&enter(68, "MapAlpha", "Alpha Map"));
    // Nothing is shown as certain; the app asks in game.
    assert_eq!(app.active(), None);
    assert!(app.shown().ask);
    app.play(&level_up("Alpha_Witch", "Witch", 82));
    assert_eq!(app.active(), Some("Alpha_Witch"));
    assert_eq!(app.build(), Some("CODE_ALPHA"));
    assert!(!app.shown().ask);
}

#[test]
fn a_new_character_starts_empty() {
    let mut app = App::new("new-character", two_known("Dawn"));
    app.play(&level_up("Alpha_Witch", "Witch", 81));
    assert_eq!(app.build(), Some("CODE_ALPHA"));
    app.play(&login());
    app.play(&enter(1, "G1_1", "The Riverbank"));
    assert_eq!(app.shown().hint, Some(Hint::FreshStart));
    assert_eq!(app.active(), None);
    app.play(&level_up("Fresh_Ranger", "Ranger", 2));
    // Asked, never saved before the answer; still nobody active.
    let ask = app.shown().confirm.expect("asks");
    assert_eq!(ask.name, "Fresh_Ranger");
    assert!(app.store.character("Fresh_Ranger").is_none());
    assert_eq!(app.active(), None);
    app.answer(true);
    assert_eq!(app.active(), Some("Fresh_Ranger"));
    // EMPTY: no build, no gear, never Alpha's.
    assert_eq!(app.build(), None);
    let fresh = app.store.active_gear().unwrap();
    assert!(fresh.slots.is_empty() && fresh.build.is_none());
    assert_eq!(fresh.league.as_deref(), Some("Dawn"));
    // Alpha keeps its own build.
    assert_eq!(
        app.store
            .character("Alpha_Witch")
            .unwrap()
            .build
            .as_ref()
            .unwrap()
            .code,
        "CODE_ALPHA"
    );
}

#[test]
fn the_client_starting_leaves_nobody_active() {
    let mut store = two_known("Dawn");
    store.activate(Some("Alpha_Witch"));
    // `App::new` starts the file with the client's own start marker.
    let app = App::new("client-start", store);
    assert_eq!(app.active(), None);
    assert!(app.shown().unsure);
}

#[test]
fn an_early_access_character_never_bleeds_into_the_new_league() {
    let mut store = ProfileStore::default();
    store.set_league(Some("Early Access League"));
    let ea = CharacterId::new("Ea_Char", "Witch").unwrap();
    store.remember(&ea, Some(90), None, None, NOW);
    store.activate(Some("Ea_Char"));
    store.set_active_build(Some(build("CODE_EA")));
    // 1.0 starts: the app's league changes.
    assert!(store.set_league(Some("Dawn")));
    assert_eq!(store.active, None);
    assert_eq!(store.roster().count(), 0);
    let mut app = App::new("ea-vs-1", store);
    app.play(&login());
    app.play(&enter(1, "G1_1", "The Riverbank"));
    app.play(&level_up("Dawn_Char", "Huntress", 2));
    app.answer(true);
    assert_eq!(app.active(), Some("Dawn_Char"));
    assert_eq!(app.build(), None);
    // The EA character keeps its league and build, and is not in the 1.0 roster.
    assert_eq!(app.roster().len(), 1);
    let kept = app
        .store
        .characters
        .iter()
        .find(|c| c.name == "Ea_Char")
        .unwrap();
    assert_eq!(kept.league.as_deref(), Some("Early Access League"));
    assert_eq!(kept.build.as_ref().unwrap().code, "CODE_EA");
    // Its build is only reachable through the explicit copy, labelled with owner and league.
    let sources = app.store.copy_sources();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].owner.as_deref(), Some("Ea_Char"));
    assert_eq!(sources[0].league.as_deref(), Some("Early Access League"));
    // A level-up of the EA name in 1.0 is not taken as the EA profile.
    app.play(&level_up("Ea_Char", "Witch", 91));
    assert_eq!(app.active(), Some("Dawn_Char"));
}

#[test]
fn migration_archives_unlinked_builds_and_shows_nothing_on_its_own() {
    // The files of before profiles: gear.json (two records, one active), builds.json (one
    // linked build, the unlinked one, one linked to a name with no record) and build.json.
    let gear: ProfileStore = serde_json::from_str(
        r#"{"active":"Old_Witch","characters":[
            {"name":"Old_Witch","class":"Witch","level":70,"slots":{},"updated_at":5},
            {"name":"Old_Monk","class":"Monk","level":20,"slots":{},"updated_at":4}]}"#,
    )
    .unwrap();
    let lib: BuildLibrary = serde_json::from_str(
        r#"{"builds":[{"id":0,"code":"CODE_WITCH","saved_at":1},
                      {"id":1,"code":"CODE_UNLINKED","saved_at":2},
                      {"id":2,"code":"CODE_GHOST","saved_at":3}],
            "links":{"Old_Witch":0,"Ghost":2},"unlinked":1,"next_id":3}"#,
    )
    .unwrap();
    let store = ProfileStore::migrate(Some(gear), Some(&lib), Some("CODE_GLOBAL".into()), NOW);
    // Nobody active: the player or the log says who plays.
    assert_eq!(store.active, None);
    let witch = store
        .characters
        .iter()
        .find(|c| c.name == "Old_Witch")
        .unwrap();
    assert_eq!(witch.build.as_ref().unwrap().code, "CODE_WITCH");
    assert_eq!(witch.league, None);
    assert!(
        store
            .characters
            .iter()
            .find(|c| c.name == "Old_Monk")
            .unwrap()
            .build
            .is_none()
    );
    let archived: Vec<&str> = store.archive.iter().map(|b| b.code.as_str()).collect();
    assert_eq!(archived, ["CODE_GHOST", "CODE_UNLINKED", "CODE_GLOBAL"]);
    assert_eq!(store.archive[0].owner.as_deref(), Some("Ghost"));
    // Round trip through profiles.json.
    let text = serde_json::to_string(&store).unwrap();
    let back: ProfileStore = serde_json::from_str::<ProfileStore>(&text)
        .unwrap()
        .sanitized();
    assert_eq!(back, store);

    // In the 1.0 league: the migrated profiles are unplaced, a new character starts empty.
    let mut store = back;
    store.set_league(Some("Dawn"));
    assert_eq!(store.unplaced().count(), 2);
    let mut app = App::new("migration", store);
    app.play(&login());
    app.play(&enter(1, "G1_1", "The Riverbank"));
    app.play(&level_up("Dawn_Char", "Huntress", 2));
    app.answer(true);
    assert_eq!(app.build(), None);
    // The copy action lists the archived builds after the profiles' ones; copying one is
    // the player's explicit choice and makes a copy of their own.
    let sources = app.store.copy_sources();
    assert!(sources.iter().any(|s| s.archived && s.owner.is_none()));
    let unlinked = sources
        .iter()
        .find(|s| {
            s.archived
                && s.owner.is_none()
                && app.store.source_build(&s.id).unwrap().code == "CODE_UNLINKED"
        })
        .unwrap()
        .id
        .clone();
    assert!(app.store.copy_build(&unlinked, NOW + 1));
    assert_eq!(app.build(), Some("CODE_UNLINKED"));
    // A migrated character the log names again is adopted into the league with its build.
    app.play(&login());
    app.play(&level_up("Old_Witch", "Witch", 71));
    assert_eq!(app.active(), Some("Old_Witch"));
    assert_eq!(app.build(), Some("CODE_WITCH"));
    assert_eq!(
        app.store.character("Old_Witch").unwrap().league.as_deref(),
        Some("Dawn")
    );
}

#[test]
fn picking_works_with_nobody_known_and_the_next_login_clears_it() {
    let mut app = App::new("pick", two_known("Dawn"));
    app.pick("Alpha_Witch", "Witch");
    assert_eq!(app.build(), Some("CODE_ALPHA"));
    app.play(&login());
    assert_eq!(app.active(), None);
    // "Novo personagem" from the picker: a new empty profile.
    app.pick("Typed_New", "Druid");
    assert_eq!(app.active(), Some("Typed_New"));
    assert_eq!(app.build(), None);
}

/// A future account API (`domain::capture::CharacterSource`), faked: its list creates or
/// updates profiles in each character's league and never touches a build.
#[test]
fn a_character_source_updates_profiles_without_touching_builds() {
    use domain::capture::{CharacterSource, SourceCharacter};
    struct Fake;
    impl CharacterSource for Fake {
        type Error = ();
        fn characters(&self) -> Result<Vec<SourceCharacter>, ()> {
            Ok(vec![
                SourceCharacter {
                    name: "Alpha_Witch".into(),
                    class: "Infernalist".into(),
                    level: Some(85),
                    league: Some("Dawn".into()),
                },
                SourceCharacter {
                    name: "Api_New".into(),
                    class: "Sorceress".into(),
                    level: Some(12),
                    league: Some("Dawn".into()),
                },
            ])
        }
        fn equipment(&self, _: &str) -> Result<Vec<(String, item_parser::Item)>, ()> {
            Ok(Vec::new())
        }
    }
    let mut store = two_known("Dawn");
    assert_eq!(store.sync_from_source(&Fake.characters().unwrap(), NOW), 2);
    let alpha = store.character("Alpha_Witch").unwrap();
    assert_eq!(
        (alpha.class.as_str(), alpha.level),
        ("Infernalist", Some(85))
    );
    assert_eq!(alpha.build.as_ref().unwrap().code, "CODE_ALPHA");
    let new = store.character("Api_New").unwrap();
    assert!(new.build.is_none() && new.slots.is_empty());
    assert_eq!(store.active, None);
}

#[test]
fn a_restart_keeps_the_pick_until_a_newer_login() {
    let mut app = App::new("restart", two_known("Dawn"));
    app.play(&login());
    app.play(&enter(40, "G3_town", "Ziggurat Encampment"));
    app.pick("Beta_Monk", "Monk");
    // exiled restarts: the backfill shows the same login again; the pick stays.
    app.restart();
    assert_eq!(app.active(), Some("Beta_Monk"));
    assert_eq!(app.build(), Some("CODE_BETA"));
    // A newer login (the player went back to the character select): neutral again.
    app.play(&login_at("2026/12/12 21:30:00"));
    assert_eq!(app.active(), None);
    assert_eq!(app.build(), None);
}
