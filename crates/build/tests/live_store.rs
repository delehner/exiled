//! The live tree's file: atomic, serialized saves with temp names of their own.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

use build::{Change, Kind, LiveStore, Signal};

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("live-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn change(id: &str, at: &str) -> Signal {
    Signal::Passive(Change {
        allocate: true,
        id: id.into(),
        name: "Synthetic".into(),
        at: at.into(),
    })
}

fn node(c: &Change) -> Kind {
    Kind::Node(c.id.trim_start_matches('n').parse().unwrap_or(0))
}

#[test]
fn the_changes_survive_a_restart() {
    let dir = dir("round-trip");
    let file = dir.join("passives.json");
    let (store, note) = LiveStore::load(&file);
    assert!(note.is_none());
    store.lock().ingest(
        &[
            Signal::Character("Hero".into()),
            change("n5", "2026/01/01 10:00:00"),
        ],
        false,
        &node,
    );
    store.save().unwrap();
    let (again, note) = LiveStore::load(&file);
    assert!(note.is_none());
    assert_eq!(again.lock().changes_of("Hero").len(), 1);
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("2026/01/01 10:00:00"),
        "saved with its time stamp"
    );
    let leftovers: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(leftovers.len(), 1, "no temp file left: {leftovers:?}");
}

#[test]
fn a_broken_file_is_an_empty_state_with_a_note_that_has_no_content() {
    let dir = dir("broken");
    let file = dir.join("passives.json");
    fs::write(&file, "{\"secret\": nope").unwrap();
    let (store, note) = LiveStore::load(&file);
    let note = note.unwrap();
    assert!(!note.contains("secret"), "{note}");
    assert!(store.lock().changes_of("Hero").is_empty());
}

#[test]
fn saves_from_many_threads_end_with_the_newest_state() {
    let dir = dir("concurrent");
    let file = dir.join("passives.json");
    let (store, _) = LiveStore::load(&file);
    let store = Arc::new(store);
    store
        .lock()
        .ingest(&[Signal::Character("Hero".into())], false, &node);
    let clock = Arc::new(AtomicU32::new(0));
    let workers: Vec<_> = (0..8)
        .map(|i| {
            let (store, clock) = (store.clone(), clock.clone());
            thread::spawn(move || {
                for j in 0..10 {
                    {
                        // The log's time only grows: take it under the state's lock.
                        let mut state = store.lock();
                        let t = clock.fetch_add(1, Ordering::SeqCst);
                        let at = format!("2026/01/01 10:{:02}:{:02}", t / 60, t % 60);
                        state.ingest(&[change(&format!("n{i}{j}"), &at)], false, &node);
                    }
                    store.save().unwrap();
                }
            })
        })
        .collect();
    for w in workers {
        w.join().unwrap();
    }
    store.save().unwrap();
    let (again, _) = LiveStore::load(&file);
    assert_eq!(again.lock().changes_of("Hero").len(), 80);
    let files = fs::read_dir(&dir).unwrap().count();
    assert_eq!(files, 1, "temp files left behind");
}
