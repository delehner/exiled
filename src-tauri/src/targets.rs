//! What F2 does with a copied item beyond the price (`domain::kind`): classify it, offer
//! its own actions, and the two local edits it can make to the build.
//!
//! Policy: F2 is one Ctrl+C and a clipboard read (`price_check`); everything here works on
//! the item that press already parsed (`State::last_check`), reads nothing and sends nothing
//! to the game. The edits stay on this machine in `build-targets.json` in the app config
//! dir: the player's wanted item for a slot of the imported build (over the Path of Building
//! one, undone per slot) and gems added to the build by hand.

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

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    targets: BuildTargets,
    #[serde(default)]
    gems: Vec<LocalGem>,
}

/// Local edits of the build, kept by the app.
pub struct Targets {
    file: PathBuf,
    inner: Mutex<Stored>,
    save_lock: Mutex<()>,
}

impl Targets {
    /// Reads `build-targets.json`; a missing or invalid file is no edits.
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join(FILE);
        let stored = match std::fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str::<Stored>(&text)
                .map(|mut s| {
                    s.targets = s.targets.sanitized();
                    s.gems.truncate(200);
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
        };
        Self {
            file,
            inner: Mutex::new(stored),
            save_lock: Mutex::new(()),
        }
    }

    /// Puts the wanted items on the build; call at start and after each change.
    pub fn push_to_builds(&self, state: &State) {
        let items = lock(&self.inner).targets.as_items();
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

    /// The local gems, as a skill group for the build summary.
    pub fn gem_group(&self) -> Option<build::SkillGroupSummary> {
        let inner = lock(&self.inner);
        if inner.gems.is_empty() {
            return None;
        }
        let names = |support: bool| -> Vec<String> {
            inner
                .gems
                .iter()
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
        domain::capture::UseError::NoCharacter => "no_character".into(),
        domain::capture::UseError::Misfit => "misfit".into(),
    }
}

/// "Use as my current item": the last checked item goes to `slot` of the active
/// character's gear, as a one-slot capture does. No Ctrl+C: the item is the one the last
/// press parsed.
#[tauri::command]
pub fn use_as_current(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    slot: String,
) -> Result<(), String> {
    let item = checked(&state)?;
    state
        .gear
        .use_item(&app, &state, &slot, item)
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
    lock(&state.targets.inner)
        .targets
        .set(&slot, item)
        .map_err(gear_error)?;
    changed(&app, &state);
    Ok(())
}

/// Back to the Path of Building item for `slot`.
#[tauri::command]
pub fn restore_build_target(app: AppHandle, state: tauri::State<'_, Arc<State>>, slot: String) {
    lock(&state.targets.inner).targets.restore(&slot);
    changed(&app, &state);
}

fn changed(app: &AppHandle, state: &Arc<State>) {
    state.targets.save();
    state.targets.push_to_builds(state);
    let _ = app.emit(TARGETS_EVENT, overridden(state));
}

fn overridden(state: &State) -> Vec<String> {
    lock(&state.targets.inner)
        .targets
        .items
        .keys()
        .cloned()
        .collect()
}

/// The slots whose wanted item the player replaced.
#[tauri::command]
pub fn get_build_targets(state: tauri::State<'_, Arc<State>>) -> Vec<String> {
    overridden(&state)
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
    let local = lock(&state.targets.inner)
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
    {
        let mut inner = lock(&state.targets.inner);
        if !inner
            .gems
            .iter()
            .any(|g| g.name.eq_ignore_ascii_case(&name))
        {
            inner.gems.push(LocalGem {
                name,
                support,
                level: item.gem_level,
                quality: item.quality,
            });
        }
    }
    state.targets.save();
    let _ = app.emit(TARGETS_EVENT, overridden(&state));
    Ok(())
}
