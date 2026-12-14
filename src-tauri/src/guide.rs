//! The build guide view: steps from the imported build (`guide` crate) and the player's
//! position in them.
//!
//! Position (`docs/architecture.md` 3.3): the level the player typed in the guide, else the
//! game log's level (only while **Read game log** is on; local, never sent anywhere by this
//! module), else the build's level. A change of the log's level or zone sends
//! `guide-position`; nothing here reads the clipboard, sends input to the game or searches
//! trade.
//!
//! Passive tree data: GGG's official export, reduced by `gen-passive-tree` and published by
//! the release workflow under `updates/data/passive-tree/` on the site's CDN. The file is
//! downloaded the first time the guide is opened (one GET to our own CDN, no game server),
//! checked against the SHA-256 in `data/passive-tree/manifest.json` (compiled in) and kept in
//! the app cache dir. Without it (offline, not published yet, wrong hash) the guide still
//! works, with unordered passives (`guide::NO_TREE_LABEL`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use domain::tools::{SharedProgress, ToolOutput};
use domain::{CharacterProgress, GearProgression, GuidePosition, GuideStep};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::fs_save::{self, SaveFile};
use crate::{State, game_log};

/// Event with a [`GuidePosition`] when the level or zone changed or the player set a level.
pub const POSITION_EVENT: &str = "guide-position";

const MANIFEST: &str = include_str!("../../data/passive-tree/manifest.json");
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// After a failed download, the next `get_guide` waits this long before trying again.
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

/// Where the level of the position came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelSource {
    Typed,
    Log,
    Build,
    None,
}

/// The passive tree data, as the guide view reports it.
#[derive(Debug, Clone, Serialize)]
pub struct TreeStatus {
    pub loaded: bool,
    /// Game version of the data, when loaded.
    pub game_version: Option<String>,
    /// Why it is not loaded, short and without URLs.
    pub note: Option<String>,
}

/// What `get_guide` returns.
#[derive(Debug, Clone, Serialize)]
pub struct GuideView {
    pub steps: Arc<Vec<GuideStep>>,
    pub position: GuidePosition,
    pub level_source: LevelSource,
    pub typed_level: Option<u32>,
    pub tree: TreeStatus,
    /// What to wear in each slot at the position's level on the way to the build's
    /// items (`upgrades::progression`); prices only on the "Price it" click
    /// (`price_guide_gear`).
    pub gear: Vec<GearProgression>,
}

/// The level the gear progression is for: the position's, else the build's, else 1.
fn gear_level(position: &GuidePosition, build: &build::Build) -> u32 {
    position.level.or(build.level).unwrap_or(1).clamp(1, 100)
}

/// The gear progression of the build at `level`.
fn gear(state: &State, build: &build::Build, level: u32) -> Vec<GearProgression> {
    let goal_levels: Vec<(String, Option<u32>)> = build
        .equipped_items()
        .into_iter()
        .filter_map(|e| {
            let slot = e.slots.first()?.clone();
            Some((slot, e.item.and_then(|i| i.requirements.level)))
        })
        .collect();
    let fraction = pricing::progression_fraction(level, build.level.unwrap_or(level));
    upgrades::progression::plan(
        &build.profile(),
        &goal_levels,
        level,
        fraction,
        state.builds.cost_summary().as_ref(),
    )
}

/// What "Price it" searches for a slot: the build's item, the fraction and the "Now"
/// target's stats exactly as the guide shows them (`upgrades::progression`).
pub(crate) struct ProgressionSearch {
    pub item: item_parser::Item,
    pub fraction: f64,
    pub wanted: Vec<pricing::ProgressionStat>,
}

/// The item of the build's slot for the gear progression's price, with the fraction and
/// the stats of the "Now" text.
pub(crate) async fn progression_item(
    state: &State,
    slot: &str,
    level: u32,
) -> Result<ProgressionSearch, String> {
    let build = state
        .builds
        .active()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    let item = build
        .equipped_items()
        .into_iter()
        .find(|e| e.slots.first().map(String::as_str) == Some(slot))
        .and_then(|e| e.item)
        .ok_or_else(|| format!("The build has no readable item in {slot}"))?;
    let fraction = pricing::progression_fraction(level, build.level.unwrap_or(level));
    let wanted = gear(state, &build, level)
        .into_iter()
        .find(|g| g.slots.first().map(String::as_str) == Some(slot))
        .map(|g| g.now_stats.into_iter().map(|s| (s.stat, s.min)).collect())
        .unwrap_or_default();
    Ok(ProgressionSearch {
        item,
        fraction,
        wanted,
    })
}

enum TreeState {
    NotTried,
    Loaded(Arc<guide::TreeData>),
    Failed { at: Instant, note: String },
}

struct Cached {
    build: Arc<build::Build>,
    with_tree: bool,
    steps: Arc<Vec<GuideStep>>,
}

/// Guide state kept by the app.
pub struct Guide {
    cache_dir: PathBuf,
    tree: tauri::async_runtime::Mutex<TreeState>,
    cached: Mutex<Option<Cached>>,
    typed_level: Mutex<Option<u32>>,
    /// Last level and area sent with `guide-position`.
    last_sent: Mutex<Option<(Option<u32>, Option<String>)>>,
}

impl Guide {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir: cache_dir.join("data").join("passive-tree"),
            tree: tauri::async_runtime::Mutex::new(TreeState::NotTried),
            cached: Mutex::new(None),
            typed_level: Mutex::new(None),
            last_sent: Mutex::new(None),
        }
    }

    /// The steps for `build`, recomputed only when the build or the tree data changed.
    fn steps(
        &self,
        build: &Arc<build::Build>,
        tree: Option<&guide::TreeData>,
    ) -> Arc<Vec<GuideStep>> {
        let mut cached = lock(&self.cached);
        if let Some(c) = cached.as_ref()
            && Arc::ptr_eq(&c.build, build)
            && c.with_tree == tree.is_some()
        {
            return c.steps.clone();
        }
        let steps = Arc::new(guide::steps(build, tree));
        *cached = Some(Cached {
            build: build.clone(),
            with_tree: tree.is_some(),
            steps: steps.clone(),
        });
        steps
    }

    pub(crate) fn cached_steps(&self) -> Option<(Arc<build::Build>, Arc<Vec<GuideStep>>)> {
        lock(&self.cached)
            .as_ref()
            .map(|c| (c.build.clone(), c.steps.clone()))
    }

    /// The tree data when it is in memory or in the cache dir; never downloads (the live
    /// passive tree reads it for lines of the game log).
    pub(crate) async fn tree_offline(&self) -> Option<Arc<guide::TreeData>> {
        let mut state = self.tree.lock().await;
        if let TreeState::Loaded(tree) = &*state {
            return Some(tree.clone());
        }
        let manifest = manifest().ok()?;
        let file = self.cache_dir.join(&manifest.file);
        let tree = tauri::async_runtime::spawn_blocking(move || {
            let bytes = std::fs::read(&file).ok()?;
            guide::TreeData::from_verified_bytes(&bytes, &manifest).ok()
        })
        .await
        .ok()??;
        let tree = Arc::new(tree);
        *state = TreeState::Loaded(tree.clone());
        Some(tree)
    }

    /// The tree data: from memory, else from the cache dir, else downloaded once (then
    /// not again for [`RETRY_AFTER`] after a failure).
    async fn tree(&self) -> (Option<Arc<guide::TreeData>>, TreeStatus) {
        let mut state = self.tree.lock().await;
        if let TreeState::Failed { at, .. } = &*state
            && at.elapsed() >= RETRY_AFTER
        {
            *state = TreeState::NotTried;
        }
        if let TreeState::NotTried = &*state {
            *state = match load_tree(&self.cache_dir).await {
                Ok(tree) => TreeState::Loaded(Arc::new(tree)),
                Err(note) => {
                    log::warn!("passive tree data not available: {note}");
                    TreeState::Failed {
                        at: Instant::now(),
                        note,
                    }
                }
            };
        }
        match &*state {
            TreeState::Loaded(tree) => (
                Some(tree.clone()),
                TreeStatus {
                    loaded: true,
                    game_version: Some(tree.game_version.clone()),
                    note: None,
                },
            ),
            TreeState::Failed { note, .. } => (
                None,
                TreeStatus {
                    loaded: false,
                    game_version: None,
                    note: Some(note.clone()),
                },
            ),
            TreeState::NotTried => (
                None,
                TreeStatus {
                    loaded: false,
                    game_version: None,
                    note: None,
                },
            ),
        }
    }

    /// The local position: typed level, else the log's (only while the log is on), else
    /// the build's.
    fn position(
        &self,
        steps: &[GuideStep],
        build_level: Option<u32>,
        log: Option<&CharacterProgress>,
    ) -> (GuidePosition, LevelSource) {
        let typed = *lock(&self.typed_level);
        let log_level = log.and_then(|p| p.level);
        let (level, source) = match (typed, log_level, build_level) {
            (Some(l), _, _) => (Some(l), LevelSource::Typed),
            (None, Some(l), _) => (Some(l), LevelSource::Log),
            (None, None, Some(l)) => (Some(l), LevelSource::Build),
            (None, None, None) => (None, LevelSource::None),
        };
        let area = log.and_then(|p| p.area.as_deref());
        (guide::position(steps, level, area), source)
    }
}

/// The steps for the agent's `guide_next_steps` (its `ToolBackend` in `agent.rs`).
/// The log's progress is used only when the caller holds a `ProgressPermit` and passes
/// the [`SharedProgress`] it made; otherwise the stated, typed or build level.
pub async fn agent_next_steps(
    state: &State,
    stated_level: Option<u32>,
    count: Option<u8>,
    shared: Option<SharedProgress>,
    live_tree: bool,
) -> Result<ToolOutput, domain::ToolError> {
    // The live passive tree (kept up to date from the game log) only with the log sharing
    // opt-in for passive changes: `live_tree` is only true through a `PassivePermit`.
    let build = state
        .builds
        .active_for_provider(live_tree)
        .await
        .map_err(|message| domain::ToolError::Failed { message })?
        .ok_or(domain::ToolError::NoBuild)?;
    let (tree, _) = state.guide.tree().await;
    let steps = state.guide.steps(&build, tree.as_deref());
    let levels = guide::agent::AgentLevels {
        stated: stated_level,
        typed: *lock(&state.guide.typed_level),
        build: guide::agent::build_level(
            build.level,
            state.builds.header_from_log(),
            shared.is_some(),
        ),
    };
    Ok(guide::agent::next_steps(&steps, &levels, count, shared))
}

/// The log's progress while the log is on (no character name: `CharacterProgress` has none).
fn log_progress(state: &State) -> Option<CharacterProgress> {
    match state.game_log.status() {
        game_log::LogStatus::Watching(snapshot) => {
            let p = snapshot.progress;
            Some(CharacterProgress {
                class: p.class,
                level: p.level,
                area: p.area,
                area_level: p.area_level,
                ..CharacterProgress::default()
            })
        }
        game_log::LogStatus::Off | game_log::LogStatus::NotFound => None,
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn manifest() -> Result<guide::Manifest, String> {
    guide::Manifest::from_json(MANIFEST).map_err(|e| format!("bad bundled manifest: {e}"))
}

/// Reads the verified file from the cache dir, else downloads, verifies and caches it.
async fn load_tree(dir: &Path) -> Result<guide::TreeData, String> {
    let manifest = manifest()?;
    let file = dir.join(&manifest.file);
    let cached = {
        let (file, manifest) = (file.clone(), manifest.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let bytes = std::fs::read(&file).ok()?;
            guide::TreeData::from_verified_bytes(&bytes, &manifest).ok()
        })
        .await
        .map_err(|e| format!("reading the cached tree data failed: {e}"))?
    };
    if let Some(tree) = cached {
        return Ok(tree);
    }

    let bytes = download(&manifest).await?;
    let tree = guide::TreeData::from_verified_bytes(&bytes, &manifest)
        .map_err(|e| format!("downloaded tree data rejected: {e}"))?;
    let dir = dir.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || -> std::io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &file)?;
        // Older versions of the data are not needed any more.
        for entry in std::fs::read_dir(&dir)?.flatten() {
            let path = entry.path();
            if path != file
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("passive-tree-"))
            {
                let _ = std::fs::remove_file(path);
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("caching the tree data failed: {e}"))?
    .map_err(|e| format!("caching the tree data failed: {e}"))?;
    Ok(tree)
}

async fn download(manifest: &guide::Manifest) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent(concat!(
            "exiled/",
            env!("CARGO_PKG_VERSION"),
            " (+https://exiledoverlay.com)"
        ))
        .build()
        .map_err(|e| format!("HTTP client: {e}"))?;
    let mut response = client
        .get(manifest.url())
        .send()
        .await
        .map_err(|e| format!("download failed ({})", short(&e)))?;
    if !response.status().is_success() {
        return Err(format!(
            "download failed (HTTP {})",
            response.status().as_u16()
        ));
    }
    // The manifest says the size; refuse anything larger.
    let limit = usize::try_from(manifest.size).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(limit.min(1 << 20));
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("download failed ({})", short(&e)))?
    {
        if bytes.len() + chunk.len() > limit {
            return Err("download is larger than the manifest says".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// A reqwest error without its URL.
fn short(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timed out"
    } else if e.is_connect() {
        "no connection"
    } else {
        "network error"
    }
}

/// Recomputes the position when the game log reports and sends `guide-position` when the
/// level or zone changed. Registered once in `setup`.
pub fn follow_log(app: &AppHandle) {
    let handle = app.clone();
    app.listen(game_log::EVENT, move |_| {
        // `game_log` sends the event while it holds its own lock, and Rust listeners may
        // run inside that call: read its status from a task, after the lock is released.
        let handle = handle.clone();
        tauri::async_runtime::spawn(async move { on_log_status(&handle) });
    });
}

fn on_log_status(app: &AppHandle) {
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let state = state.inner().clone();
    let Some(progress) = log_progress(&state) else {
        return;
    };
    let key = (progress.level, progress.area.clone());
    {
        let mut last = lock(&state.guide.last_sent);
        if last.as_ref() == Some(&key) {
            return;
        }
        *last = Some(key);
    }
    // Only a guide already computed (the view was opened) is positioned; nothing is
    // downloaded or decoded from a log line.
    let Some((build, steps)) = state.guide.cached_steps() else {
        return;
    };
    let (position, _) = state.guide.position(&steps, build.level, Some(&progress));
    let _ = app.emit(POSITION_EVENT, position);
}

/// The guide for the imported build, with the current position. `None` without a build.
#[tauri::command]
pub async fn get_guide(state: tauri::State<'_, Arc<State>>) -> Result<Option<GuideView>, String> {
    let state = state.inner().clone();
    let Some(build) = state.builds.active().await? else {
        return Ok(None);
    };
    let (tree, tree_status) = state.guide.tree().await;
    let steps = state.guide.steps(&build, tree.as_deref());
    let progress = log_progress(&state);
    let (position, level_source) = state.guide.position(&steps, build.level, progress.as_ref());
    let gear = gear(&state, &build, gear_level(&position, &build));
    Ok(Some(GuideView {
        steps,
        position,
        level_source,
        typed_level: *lock(&state.guide.typed_level),
        tree: tree_status,
        gear,
    }))
}

/// Sets (or, with `null`, clears) the level typed by the player and sends the new position.
#[tauri::command]
pub async fn set_guide_level(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    level: Option<u32>,
) -> Result<(), String> {
    if let Some(l) = level
        && !(1..=100).contains(&l)
    {
        return Err("The level must be between 1 and 100".into());
    }
    let state = state.inner().clone();
    *lock(&state.guide.typed_level) = level;
    if let Some((build, steps)) = state.guide.cached_steps() {
        let progress = log_progress(&state);
        let (position, _) = state.guide.position(&steps, build.level, progress.as_ref());
        let _ = app.emit(POSITION_EVENT, position);
    }
    Ok(())
}

/// The Guide tab's "build levels" marks (R-GUI-003): per character and per build, in
/// `build-guide-marks.json` in the app config folder (`guide::build_marks`), so they survive
/// a restart and a reinstall. Step ids only, local only, never sent anywhere.
static BUILD_MARKS: std::sync::OnceLock<Mutex<(Option<PathBuf>, guide::build_marks::BuildMarks)>> =
    std::sync::OnceLock::new();

fn build_marks(
    app: &AppHandle,
) -> &'static Mutex<(Option<PathBuf>, guide::build_marks::BuildMarks)> {
    BUILD_MARKS.get_or_init(|| {
        let file = app
            .path()
            .app_config_dir()
            .ok()
            .map(|d| d.join("build-guide-marks.json"));
        let marks = file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Mutex::new((file, marks))
    })
}

/// The active character as the marks key: its league and name (a same-name character of
/// another league is another one), the same key as the overlay's `characterKey`.
fn marks_character(state: &State) -> Option<String> {
    let key = state.gear.active_key()?;
    Some(format!(
        "{}\u{0}{}",
        key.league.unwrap_or_default(),
        key.name
    ))
}

/// One character's marks on one build.
#[derive(Debug, Serialize)]
pub struct BuildGuideMarks {
    /// The character they belong to (opaque; given back to `set_build_guide_marks`).
    pub character: String,
    pub marks: Vec<String>,
}

/// The marks of `character` (default: the active one) on `build` (the overlay's hash of the
/// build's step ids). `None` without an active character.
#[tauri::command]
pub fn get_build_guide_marks(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    build: String,
    character: Option<String>,
) -> Option<BuildGuideMarks> {
    let character = character.or_else(|| marks_character(&state))?;
    let marks = lock(build_marks(&app)).1.get(&character, &build);
    Some(BuildGuideMarks {
        character,
        marks: marks.into_iter().collect(),
    })
}

/// Saves the marks of `character` on `build`. With `adopt`, the marks the WebView kept
/// before 1.0.2 (by build only) are added to that character's, never removing one. Returns
/// the marks now.
#[tauri::command]
pub fn set_build_guide_marks(
    app: AppHandle,
    character: String,
    build: String,
    marks: Vec<String>,
    adopt: Option<bool>,
) -> Result<Vec<String>, String> {
    let marks: std::collections::BTreeSet<String> = marks.into_iter().collect();
    let mut guard = lock(build_marks(&app));
    let (file, all) = &mut *guard;
    let now = if adopt.unwrap_or(false) {
        all.adopt(&character, &build, marks)
    } else {
        all.set(&character, &build, marks.clone()).then_some(marks)
    }
    .ok_or("invalid guide marks")?;
    if let Some(file) = file {
        let written = serde_json::to_vec(&*all)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let tmp = file.with_extension("json.tmp");
                std::fs::write(&tmp, bytes)
                    .and_then(|()| std::fs::rename(&tmp, file))
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = written {
            log::warn!("guide: could not save the build guide marks: {e}");
            return Err("could not save the guide marks".into());
        }
    }
    Ok(now.into_iter().collect())
}

/// Saves the build's passive tree as a `.build` file for the in-game Build Planner
/// (`guide::build_file`), only on the guide's "Save .build" click and only where the
/// player confirms a native Save dialog. The dialog starts in
/// `Documents\My Games\Path of Exile 2\BuildPlanner` when that folder exists (else in
/// Documents; no folder is created), with the build's name; Windows' Save dialog asks
/// before replacing a file. Nothing is written when the player cancels. This is the only
/// write to a game folder besides the loot filter's (CLAUDE.md); the writer is shared
/// (`fs_save.rs`). Returns the saved file's name, `None` when cancelled.
#[tauri::command]
pub async fn save_build_file(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<Option<String>, String> {
    let state = state.inner().clone();
    let build = state
        .builds
        .active()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    let (tree, status) = state.guide.tree().await;
    let tree = tree.ok_or_else(|| {
        format!(
            "Saving a .build needs the passive tree data{}",
            status.note.map(|n| format!(" ({n})")).unwrap_or_default()
        )
    })?;
    let file =
        guide::build_file::BuildFile::from_build(&build, &tree).map_err(|e| e.to_string())?;
    let documents = app
        .path()
        .document_dir()
        .map_err(|_| "Your Documents folder was not found".to_string())?;
    let planner = documents
        .join("My Games")
        .join("Path of Exile 2")
        .join("BuildPlanner");
    let start = if planner.is_dir() { planner } else { documents };
    fs_save::save_new_file(
        &app,
        SaveFile {
            title: "Save for the in-game Build Planner",
            type_name: "Path of Exile 2 build",
            extension: guide::build_file::EXTENSION,
            start,
            file_name: file.file_name(),
            contents: file.to_json(),
            replace: true,
            name_prefix: None,
        },
    )
    .await
}
