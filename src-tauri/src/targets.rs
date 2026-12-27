//! What F2 does with a copied item beyond the price (`domain::kind`): classify it, offer
//! its own actions, and the two local edits it can make to the build.
//!
//! Policy: F2 is one Ctrl+C and a clipboard read (`price_check`); everything here works on
//! the item that press already parsed (`State::last_check`), reads nothing and sends nothing
//! to the game. The edits stay on this machine in `build-targets.json` in the app config
//! dir: the player's wanted item for a slot of the imported build (over the Path of Building
//! one, undone per slot) and gems added to the build by hand.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use domain::capture::BuildTargets;
use domain::kind::{HubAction, ItemKind, classify, is_uncut, use_slots};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::State;
use crate::builds::write_atomic;

const FILE: &str = "build-targets.json";
/// Event with the list of overridden slots when it changes.
const TARGETS_EVENT: &str = "build-targets-changed";

/// A gem the player added to the build by hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalGem {
    pub name: String,
    pub support: bool,
    pub level: Option<u32>,
    pub quality: Option<u32>,
}

/// The local edits of one build.
#[derive(Default, Serialize, Deserialize)]
struct Edits {
    #[serde(default)]
    targets: BuildTargets,
    #[serde(default)]
    gems: Vec<LocalGem>,
}

/// Every build's edits, by the hash of its code: an edit is active only for the build it
/// was made on.
#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    by_build: BTreeMap<String, Edits>,
}

/// Biggest `build-targets.json` read, builds kept, and gems kept per build.
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_BUILDS: usize = 50;
const MAX_GEMS: usize = 200;

/// Local edits of the build, kept by the app.
pub struct Targets {
    file: PathBuf,
    inner: Mutex<Stored>,
    save_lock: Mutex<()>,
}

/// What the Build view lists: the active build's edits, each undoable.
#[derive(Serialize, Clone)]
pub struct BuildEdits {
    targets: Vec<TargetEdit>,
    gems: Vec<LocalGem>,
}

#[derive(Serialize, Clone)]
struct TargetEdit {
    slot: String,
    name: String,
}

impl Targets {
    /// Reads `build-targets.json`; a missing, oversized or invalid file is no edits.
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let too_big = std::fs::metadata(&file).is_ok_and(|m| m.len() > MAX_FILE_BYTES);
        let stored = if too_big {
            log::warn!("build targets file is too big, ignoring it");
            Stored::default()
        } else {
            match std::fs::read_to_string(&file) {
                Ok(text) => serde_json::from_str::<Stored>(&text)
                    .map(|mut s| {
                        while s.by_build.len() > MAX_BUILDS {
                            s.by_build.pop_first();
                        }
                        for e in s.by_build.values_mut() {
                            e.targets = std::mem::take(&mut e.targets).sanitized();
                            e.gems.truncate(MAX_GEMS);
                        }
                        s
                    })
                    .unwrap_or_else(|e| {
                        log::warn!(
                            "build targets file is invalid (line {}, column {}), ignoring it",
                            e.line(),
                            e.column()
                        );
                        Stored::default()
                    }),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stored::default(),
                Err(e) => {
                    log::warn!("build targets file unreadable, ignoring it: {e}");
                    Stored::default()
                }
            }
        };
        Self {
            file,
            inner: Mutex::new(stored),
            save_lock: Mutex::new(()),
        }
    }

    /// Puts the active build's wanted items on it; call at start and after each change
    /// (also when the imported build changes: another build has other edits).
    pub fn push_to_builds(&self, state: &State) {
        let key = key_of(state);
        let items = lock(&self.inner)
            .by_build
            .get(&key)
            .map(|e| e.targets.as_items())
            .unwrap_or_default();
        state.builds.set_targets(items);
        state.crafting.on_build_changed();
        state.upgrades.forget_needs();
    }

    /// Writes the latest state (one write at a time, so an older one never wins).
    fn save(&self) {
        let _one = lock(&self.save_lock);
        let text = match serde_json::to_string(&*lock(&self.inner)) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("could not encode the build targets: {e}");
                return;
            }
        };
        if let Err(e) = write_atomic(&self.file, &text) {
            log::warn!("could not save the build targets: {e}");
        }
    }

    /// The local gems of `key`'s build, as a skill group for the build summary.
    pub fn gem_group(&self, key: &str) -> Option<build::SkillGroupSummary> {
        let inner = lock(&self.inner);
        let gems = &inner.by_build.get(key)?.gems;
        if gems.is_empty() {
            return None;
        }
        let names = |support: bool| -> Vec<String> {
            gems.iter()
                .filter(|g| g.support == support)
                .map(|g| g.name.clone())
                .collect()
        };
        Some(build::SkillGroupSummary {
            label: Some("+".into()),
            slot: None,
            enabled: true,
            main: false,
            skills: names(false),
            supports: names(true),
        })
    }

    fn edits(&self, key: &str) -> BuildEdits {
        let inner = lock(&self.inner);
        let Some(e) = inner.by_build.get(key) else {
            return BuildEdits {
                targets: Vec::new(),
                gems: Vec::new(),
            };
        };
        BuildEdits {
            targets: e
                .targets
                .as_items()
                .into_iter()
                .map(|(slot, i)| TargetEdit {
                    slot,
                    name: i.name.clone().unwrap_or(i.base_type),
                })
                .collect(),
            gems: e.gems.clone(),
        }
    }

    /// Runs `f` on the edits of `key`'s build, creating them.
    fn with<R>(&self, key: &str, f: impl FnOnce(&mut Edits) -> R) -> R {
        let mut inner = lock(&self.inner);
        let out = f(inner.by_build.entry(key.to_string()).or_default());
        if inner
            .by_build
            .get(key)
            .is_some_and(|e| e.gems.is_empty() && e.targets.items.is_empty())
        {
            inner.by_build.remove(key);
        }
        out
    }
}

/// The key the active build's edits are under (the hash of its code; empty without one).
fn key_of(state: &State) -> String {
    state.builds.build_key().unwrap_or_default()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the item view needs to route an item: its kind, the actions of the kind, the slots
/// it can be used in, and the effect lines of the text.
#[derive(Serialize)]
pub struct KindInfo {
    kind: ItemKind,
    actions: Vec<HubAction>,
    uncut: bool,
    slots: Vec<&'static str>,
    /// The effect text of the item (omens, runes, soul cores), from the copied text.
    effect: Vec<String>,
}

#[tauri::command]
pub fn classify_item(state: tauri::State<'_, Arc<State>>, item: item_parser::Item) -> KindInfo {
    let kind = classify(&item);
    let effect = if kind.actions().contains(&HubAction::WhatItDoes) {
        lock(&state.last_effect).clone()
    } else {
        Vec::new()
    };
    KindInfo {
        effect,
        kind,
        actions: kind.actions().to_vec(),
        uncut: is_uncut(&item),
        slots: use_slots(&item),
    }
}

fn checked(state: &State) -> Result<item_parser::Item, String> {
    state.last_check().ok_or_else(|| "no_item".to_string())
}

fn gear_error(e: domain::capture::UseError) -> String {
    match e {
        domain::capture::UseError::NoCharacter => "unknown_character".into(),
        domain::capture::UseError::Misfit => "misfit".into(),
    }
}

/// "Use as my current item": the last checked item goes to `slot` of the active
/// character's gear, as a one-slot capture does. No Ctrl+C: the item is the one the last
/// press parsed. Only an item pressed on that slot of the equipment (a calibrated inventory)
/// is taken: a bag item is never saved as gear (change `gear-equipped-only`).
#[tauri::command]
pub fn use_as_current(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    slot: String,
    name: Option<String>,
    class: Option<String>,
) -> Result<(), String> {
    let check = state.last_checked().ok_or_else(|| "no_item".to_string())?;
    domain::capture::equipped_in(check.place, &slot).map_err(|e| match e {
        // Unknown: the game was not in front at the press (change `f2-equipped-always-saves`).
        domain::capture::NotEquipped::Unknown => "not_game".to_string(),
        domain::capture::NotEquipped::Elsewhere => "not_equipped".to_string(),
    })?;
    // The check's own price (of the league in use; `last_checked` drops another league's)
    // goes with the item: Wealth's gear value is what the equipped items are worth.
    let price = check.price(None);
    let who = match (name.as_deref(), class.as_deref()) {
        (Some(n), Some(c)) => domain::capture::CharacterId::new(n, c),
        _ => None,
    };
    state
        .gear
        .use_item(&app, &state, &slot, check.item, price, who)
        .map_err(gear_error)
}

/// "Set as the build's target in this slot": the wanted item of the imported build.
#[tauri::command]
pub fn set_build_target(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    slot: String,
) -> Result<(), String> {
    let item = checked(&state)?;
    let key = key_of(&state);
    state
        .targets
        .with(&key, |e| e.targets.set(&slot, item))
        .map_err(gear_error)?;
    changed(&app, &state);
    Ok(())
}

/// Back to the Path of Building item for `slot`.
#[tauri::command]
pub fn restore_build_target(app: AppHandle, state: tauri::State<'_, Arc<State>>, slot: String) {
    let key = key_of(&state);
    state.targets.with(&key, |e| e.targets.restore(&slot));
    changed(&app, &state);
}

fn changed(app: &AppHandle, state: &Arc<State>) {
    state.targets.save();
    state.targets.push_to_builds(state);
    let _ = app.emit(TARGETS_EVENT, state.targets.edits(&key_of(state)));
}

/// The active build's local edits: wanted items over the PoB ones and gems added by hand.
#[tauri::command]
pub fn get_build_edits(state: tauri::State<'_, Arc<State>>) -> BuildEdits {
    state.targets.edits(&key_of(&state))
}

/// Takes a gem added by hand off the build.
#[tauri::command]
pub fn remove_local_gem(app: AppHandle, state: tauri::State<'_, Arc<State>>, name: String) {
    let key = key_of(&state);
    state.targets.with(&key, |e| {
        e.gems.retain(|g| !g.name.eq_ignore_ascii_case(&name));
    });
    state.targets.save();
    let _ = app.emit(TARGETS_EVENT, state.targets.edits(&key));
}

/// Where the build uses a gem.
#[derive(Serialize)]
pub struct GemCheck {
    name: String,
    uses: Vec<build::GemUse>,
    /// The player already added it to the build by hand.
    local: bool,
}

fn gem_name(item: &item_parser::Item) -> String {
    item.name.clone().unwrap_or_else(|| item.base_type.clone())
}

/// "Does the build use this gem?" against the imported build's skill groups (and the gems
/// added by hand). Memory only.
#[tauri::command]
pub async fn gem_in_build(
    state: tauri::State<'_, Arc<State>>,
    item: item_parser::Item,
) -> Result<GemCheck, String> {
    let name = gem_name(&item);
    let uses = match state.builds.active().await? {
        Some(b) => b.summary().gem_uses(&name),
        None => Vec::new(),
    };
    let key = key_of(&state);
    let local = state
        .targets
        .edits(&key)
        .gems
        .iter()
        .any(|g| g.name.eq_ignore_ascii_case(&name));
    Ok(GemCheck { name, uses, local })
}

/// "Add to the build": a local skill entry, when the gem is not there yet.
#[tauri::command]
pub fn add_gem_to_build(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    let item = checked(&state)?;
    let kind = classify(&item);
    if !matches!(kind, ItemKind::SkillGem | ItemKind::SupportGem) || is_uncut(&item) {
        return Err("not_a_gem".into());
    }
    let support = kind == ItemKind::SupportGem;
    let name = gem_name(&item);
    let key = key_of(&state);
    state.targets.with(&key, |e| {
        if e.gems.len() < MAX_GEMS && !e.gems.iter().any(|g| g.name.eq_ignore_ascii_case(&name)) {
            e.gems.push(LocalGem {
                name,
                support,
                level: item.gem_level,
                quality: item.quality,
            });
        }
    });
    state.targets.save();
    let _ = app.emit(TARGETS_EVENT, state.targets.edits(&key));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("exiled-targets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn gem(name: &str) -> LocalGem {
        LocalGem {
            name: name.into(),
            support: false,
            level: None,
            quality: None,
        }
    }

    #[test]
    fn edits_belong_to_one_build() {
        let d = dir("keyed");
        let t = Targets::load(&d);
        t.with("build-a", |e| e.gems.push(gem("Lightning Arrow")));
        assert_eq!(t.edits("build-a").gems.len(), 1);
        assert!(t.edits("build-b").gems.is_empty());
        assert!(t.gem_group("build-b").is_none());
        assert!(t.gem_group("build-a").is_some());
        t.with("build-a", |e| e.gems.clear());
        assert!(t.inner.lock().unwrap().by_build.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_oversized_or_broken_file_means_no_edits() {
        let d = dir("big");
        std::fs::write(d.join(FILE), vec![b' '; (MAX_FILE_BYTES + 1) as usize]).unwrap();
        assert!(Targets::load(&d).inner.lock().unwrap().by_build.is_empty());
        std::fs::write(d.join(FILE), "{ nope").unwrap();
        assert!(Targets::load(&d).inner.lock().unwrap().by_build.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
