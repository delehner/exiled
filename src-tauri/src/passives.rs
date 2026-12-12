//! The passive tree kept up to date from the game log (OpenSpec change
//! `passive-tree-from-log`).
//!
//! Policy (CLAUDE.md, game log): only while the player has the log setting on, read-only,
//! and only what the log already shows the player. The tree starts as the Path of Building
//! import; the log's `Successfully (un)allocated passive skill` lines are applied on top,
//! per character, and saved in `passives.json` in the app config dir (ids, names and the
//! log's time stamps; local only). A new import clears them. Nothing leaves the machine
//! except the names of the last changes, through a `ProgressPermit` (the log sharing
//! opt-in); without it the tools see the imported tree only (`Builds::active_for_provider`).
//! The logic is in `build::live_tree` and `guide::live`; this file wires it to the app.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use build::{LiveStore, LiveView, Recent, Signal};
use domain::PassiveChange;
use guide::live::Classifier;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::State;

const FILE: &str = "passives.json";
/// Event with a [`LiveTreeInfo`] whenever the live tree changed.
const EVENT: &str = "live-tree";

/// Live passive tree state kept by the app.
pub struct Passives {
    store: LiveStore,
    /// The tree data the classifier was made from, and the classifier.
    classifier: Mutex<Option<(Arc<guide::TreeData>, Arc<Classifier>)>>,
    /// One refresh at a time, so an older view never overwrites a newer one.
    refreshing: tauri::async_runtime::Mutex<()>,
    /// The last view computed, for the tools (names of the last changes only).
    last: Mutex<LiveView>,
}

/// What the Build view shows about the tree.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LiveTreeInfo {
    /// A Path of Building tree is imported (the live tree needs a base).
    pub has_tree: bool,
    /// Changes the log made to this character's tree.
    pub changes: usize,
    /// The last changes, newest first.
    pub recent: Vec<Recent>,
    /// A change did not fit the allocation: the tree may be out of date.
    pub diverged: bool,
    /// Changes read before the character was known (waiting for its name).
    pub pending: usize,
    /// Changes dropped because the session ended before the character was known.
    pub dropped: u32,
}

impl Passives {
    /// Reads `passives.json`; a missing or unusable file is an empty state.
    pub fn load(config_dir: &Path) -> Self {
        let (store, note) = LiveStore::load(&config_dir.join(FILE));
        if let Some(note) = note {
            log::warn!("{note}");
        }
        Self {
            store,
            classifier: Mutex::new(None),
            refreshing: tauri::async_runtime::Mutex::new(()),
            last: Mutex::new(LiveView::default()),
        }
    }

    /// The names of the last passives allocated or refunded, newest first. Only ever sent
    /// to the provider through a `ProgressPermit` (`CharacterProgress::passive_changes`).
    pub fn recent_changes(&self) -> Vec<PassiveChange> {
        lock(&self.last)
            .recent
            .iter()
            .map(|r| PassiveChange {
                allocated: r.allocate,
                name: r.name.clone(),
            })
            .collect()
    }

    fn classifier(&self) -> Arc<Classifier> {
        lock(&self.classifier).as_ref().map_or_else(
            || Arc::new(Classifier::new(None)),
            |(_, classifier)| classifier.clone(),
        )
    }

    fn save(&self) {
        if let Err(e) = self.store.save() {
            log::warn!("could not save the live passive tree: {e}");
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game log reader (re)started or stopped: nobody is known any more and what waited for
/// a character is dropped.
pub fn on_log_restart(app: &AppHandle) {
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let state = state.inner().clone();
    let changed = state.passives.store.lock().start_session();
    if changed {
        state.passives.save();
        spawn_refresh(app, &state);
    }
}

/// Events of one poll of the game log (`backfill`: the first one, history).
pub fn on_events(app: &AppHandle, events: &[log_watcher::Event], backfill: bool) {
    let signals: Vec<Signal> = events.iter().filter_map(signal).collect();
    if signals.is_empty() {
        return;
    }
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let state = state.inner().clone();
    let classifier = state.passives.classifier();
    let changed = state
        .passives
        .store
        .lock()
        .ingest(&signals, backfill, &|c| classifier.kind(c));
    if changed {
        state.passives.save();
        spawn_refresh(app, &state);
    }
}

fn signal(event: &log_watcher::Event) -> Option<Signal> {
    use log_watcher::Event;
    Some(match event {
        Event::LevelUp { character, .. } => Signal::Character(character.clone()),
        Event::CharacterSelect | Event::ClientOpened => Signal::CharacterSelect,
        Event::PassiveAllocated { id, name, at } => Signal::Passive(build::Change {
            allocate: true,
            id: id.clone(),
            name: name.clone(),
            at: at.clone(),
        }),
        Event::PassiveUnallocated { id, name, at } => Signal::Passive(build::Change {
            allocate: false,
            id: id.clone(),
            name: name.clone(),
            at: at.clone(),
        }),
        Event::ZoneEntered { .. }
        | Event::AreaGenerated { .. }
        | Event::Death { .. }
        | Event::OtherPlayer { .. }
        | Event::NpcLine { .. }
        | Event::SystemLine { .. } => {
            return None;
        }
    })
}

/// The Path of Building node number of a passive the log reported, when it is a node of the
/// character tree. For gameplay telemetry (change `usage-telemetry`): a number, never the id
/// string or the name.
pub fn node_number(state: &State, id: &str, name: &str) -> Option<u32> {
    let change = build::Change {
        allocate: true,
        id: id.to_owned(),
        name: name.to_owned(),
        at: String::new(),
    };
    match state.passives.classifier().kind(&change) {
        build::Kind::Node(n) => Some(n),
        build::Kind::Atlas | build::Kind::Unknown => None,
    }
}

/// A new import (or its removal): the tree is the import again.
/// A new import (or removal) of `character`'s build: its live tree starts over from the
/// import; other characters keep theirs (each has its own build, change
/// `build-per-character`). With no character known, every change goes.
pub fn on_import(state: &State, character: Option<&str>) {
    match character {
        Some(name) => state.passives.store.lock().forget(name),
        None => state.passives.store.lock().reset_after_import(),
    }
    state.passives.save();
    state.builds.set_live_nodes(None);
    *lock(&state.passives.last) = LiveView::default();
}

fn spawn_refresh(app: &AppHandle, state: &Arc<State>) {
    let (app, state) = (app.clone(), state.clone());
    tauri::async_runtime::spawn(async move {
        let info = refresh(&state).await;
        let _ = app.emit(EVENT, info);
    });
}

/// Recomputes the live tree for the character in use, puts it on the build and returns what
/// the view shows.
async fn refresh(state: &Arc<State>) -> LiveTreeInfo {
    let _turn = state.passives.refreshing.lock().await;
    // Tree data is only read from memory or the cache dir, never downloaded for a log line;
    // the classifier follows the data when it loads or changes.
    if let Some(tree) = state.guide.tree_offline().await {
        let stale = lock(&state.passives.classifier)
            .as_ref()
            .is_none_or(|(from, _)| !Arc::ptr_eq(from, &tree));
        if stale {
            let classifier = Arc::new(Classifier::new(Some(&tree)));
            *lock(&state.passives.classifier) = Some((tree, classifier));
        }
    }
    let classifier = state.passives.classifier();
    let base = state.builds.gear_active().await.ok().flatten();
    let has_tree = base
        .as_ref()
        .is_some_and(|b| b.tree.active_spec().is_some());
    let nodes = base.as_ref().map(|b| b.tree_nodes()).unwrap_or_default();
    let view = {
        let trees = state.passives.store.lock();
        // The active profile's tree only (change `character-profiles`): never the last name
        // the log saw when the player picked someone else, and nobody's in the neutral state.
        let character = state.gear.active_name();
        trees.view(character.as_deref(), nodes, &|c| classifier.kind(c))
    };
    let live = (has_tree && view.changes > 0).then(|| view.nodes.clone());
    if state.builds.set_live_nodes(live) {
        state.crafting.on_build_changed();
    }
    let info = LiveTreeInfo {
        has_tree,
        changes: view.changes,
        recent: view.recent.clone(),
        diverged: view.diverged,
        pending: view.pending,
        dropped: view.dropped,
    };
    *lock(&state.passives.last) = view;
    info
}

/// The live tree for the Build view.
#[tauri::command]
pub async fn get_live_tree(state: tauri::State<'_, Arc<State>>) -> Result<LiveTreeInfo, String> {
    let state = state.inner().clone();
    Ok(refresh(&state).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_events_the_live_tree_needs_become_signals() {
        use log_watcher::Event;
        assert_eq!(
            signal(&Event::LevelUp {
                character: "Test_Char".into(),
                class: "Monk".into(),
                level: 3
            }),
            Some(Signal::Character("Test_Char".into()))
        );
        assert_eq!(
            signal(&Event::CharacterSelect),
            Some(Signal::CharacterSelect)
        );
        assert!(
            signal(&Event::ZoneEntered {
                area: "Clearfell".into()
            })
            .is_none()
        );
        let Some(Signal::Passive(change)) = signal(&Event::PassiveUnallocated {
            id: "ranged31".into(),
            name: "Careful Aim".into(),
            at: "2026/11/29 18:30:04".into(),
        }) else {
            panic!("not a passive signal");
        };
        assert!(!change.allocate);
        assert_eq!(change.id, "ranged31");
    }
}
