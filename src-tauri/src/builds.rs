//! The imported Path of Building (PoE 2) build and its price.
//!
//! The player pastes a PoB export code in the Build view; it is decoded with the `build`
//! crate and only the code is saved, on the ACTIVE character profile in `profiles.json`
//! (change `character-profiles`, `gear.rs`). Build site URLs are never fetched. The code is
//! never logged.
//!
//! There is no global build: the build in memory is always the active profile's own
//! (`set_profile`, pushed by `Gear::push_to_builds`), and with no active profile there is
//! none. A new profile starts without one; another profile's build (or an archived one from
//! before profiles) is only copied on the player's explicit "Copy a build from another
//! character" (`list_builds`, `choose_build`).
//!
//! Policy (ADR 0006): `price_build` runs only on the player's click on "Price this build".
//! Its trade searches go one at a time through the pricer's rate limiter, with progress
//! (`build-price` events), waits and a cancel button; with trade pricing off in the
//! settings only uniques are priced (poe2scout). One run at a time. The run's state lives
//! here, not in the webview, so progress and Cancel survive switching views
//! (`get_build_price_state`, and `build-price-done` with the result when it ends).
//!
//! The last result of each build and league is saved in `build-price.json` (keyed by a
//! hash of the code, never the code itself; `pricing::SavedBuildPrices`), restored at
//! start and on a new import of the same build, so reopening the overlay shows it with
//! its age instead of asking to price again. "Price missing only" (`PriceMode::Missing`)
//! resumes a run stopped by the rate limit or Cancel from that result.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, WebviewWindow};

use crate::{BusyGuard, State};

const PRICE_FILE: &str = "build-price.json";
/// Event with a `ProgressOut` payload (a `pricing::BuildProgress` and its set) while a build is priced.
const PROGRESS_EVENT: &str = "build-price";
/// Event when a run ends: a `PriceDone` (the set and its `pricing::BuildCost`, `null` when it ended without one).
const DONE_EVENT: &str = "build-price-done";

/// Which set of items a price run or a price read is about: the build's (the imported
/// Path of Building build) or the gear the character wears (captured, `gear.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceSet {
    #[default]
    Build,
    Gear,
}

/// Build state kept by the app.
pub struct Builds {
    /// The active profile's name (`gear.rs`); `None`: no profile, no build. Locked before
    /// `stored_code` when both are.
    character: Mutex<Option<String>>,
    /// The active profile's code, decoded on first use.
    stored_code: Mutex<Option<String>>,
    /// The decoded imported build (Path of Building), without the captured gear.
    current: Mutex<Option<Arc<build::Build>>>,
    /// The captured gear of the active character (`gear.rs`), put on the build.
    overlay: Mutex<Option<Overlay>>,
    /// The player's own wanted items for slots of the imported build (`targets.rs`), with a
    /// fingerprint for the price key.
    targets: Mutex<(GearItems, String)>,
    /// The build with the overlay on it, until either changes.
    composed: Mutex<Option<Arc<build::Build>>>,
    /// The allocated tree nodes from the import plus the game log's changes, when there are
    /// any (`passives.rs`), and the build that has them, until either changes.
    live: Mutex<Option<Vec<u32>>>,
    live_built: Mutex<Option<(Arc<build::Build>, Arc<build::Build>)>>,
    /// Bumped by every change of the imported build or the overlay: a build composed
    /// from older inputs is never stored.
    generation: AtomicU64,
    /// Last build price result (also partial ones), until the build changes.
    cost: Mutex<Option<pricing::BuildCost>>,
    /// Last price result of the captured gear (the "current" items), until the gear changes.
    gear_cost: Mutex<Option<pricing::BuildCost>>,
    /// `build-price.json`: the last result per build and league.
    price_file: PathBuf,
    saved: Mutex<pricing::SavedBuildPrices>,
    /// Import, removal or a price run in progress: they exclude each other.
    busy: AtomicBool,
    /// A price run in progress (subset of `busy`), and its last progress event.
    running: AtomicBool,
    progress: Mutex<Option<pricing::BuildProgress>>,
    /// The set the running (or last) price run is for.
    running_set: Mutex<PriceSet>,
    cancel: AtomicBool,
}

/// Payload of the `build-price` event: the progress and the set it is for.
#[derive(Serialize, Clone)]
struct ProgressOut {
    set: PriceSet,
    #[serde(flatten)]
    progress: pricing::BuildProgress,
}

/// Payload of the `build-price-done` event.
#[derive(Serialize, Clone)]
struct PriceDone {
    set: PriceSet,
    cost: Option<pricing::BuildCost>,
}

/// Captured items by slot name.
pub(crate) type GearItems = Vec<(String, item_parser::Item)>;

/// The captured gear of the active character, as the build sees it. Its fingerprint is part
/// of the key the build's price is saved under, so a price is never shown for other gear.
#[derive(Clone)]
pub(crate) struct Overlay {
    pub class: String,
    pub level: Option<u32>,
    pub items: Vec<(String, item_parser::Item)>,
    pub empty: Vec<String>,
    pub fingerprint: String,
}

/// Whether a build price runs, for a view that opens in the middle of it.
#[derive(Serialize)]
pub struct PriceState {
    running: bool,
    /// The set the run prices.
    set: PriceSet,
    cancelling: bool,
    progress: Option<pricing::BuildProgress>,
}

impl Builds {
    /// Reads the saved code (not decoded yet) and the saved prices; with the league set
    /// (`league`), the build's last price in it is shown again. With the league on auto it
    /// is restored once poe2scout names the current league (`current_cost`), never a
    /// result of another league. A missing or invalid file means no build, or no saved
    /// price.
    pub fn load(config_dir: &Path) -> Self {
        // No build before the active profile is pushed (`Gear::push_to_builds`), which
        // restores its saved price.
        let price_file = config_dir.join(PRICE_FILE);
        let saved = load_prices(&price_file);
        Self {
            character: Mutex::new(None),
            stored_code: Mutex::new(None),
            current: Mutex::new(None),
            overlay: Mutex::new(None),
            targets: Mutex::new((Vec::new(), String::new())),
            composed: Mutex::new(None),
            live: Mutex::new(None),
            live_built: Mutex::new(None),
            generation: AtomicU64::new(0),
            cost: Mutex::new(None),
            gear_cost: Mutex::new(None),
            price_file,
            saved: Mutex::new(saved),
            busy: AtomicBool::new(false),
            running: AtomicBool::new(false),
            progress: Mutex::new(None),
            running_set: Mutex::new(PriceSet::Build),
            cancel: AtomicBool::new(false),
        }
    }

    /// The last build price of the active build, as other features read it (the agent's
    /// `build_cost` tool, crafting's buy prices, the upgrades). Never starts a run
    /// (ADR 0006).
    pub(crate) fn cost_summary(&self) -> Option<domain::BuildCostSummary> {
        lock(&self.cost).as_ref().map(pricing::BuildCost::summary)
    }

    /// The build price of the current league (also partial): this session's result when it
    /// is of that league, else the saved one (`SavedBuildPrices::current`); kept in memory
    /// so every reader (upgrades, agent, wealth) sees the same one. `league` = `None` (not
    /// known yet) never restores a saved result.
    pub(crate) fn current_cost(&self, league: Option<&str>) -> Option<pricing::BuildCost> {
        let hash = self.price_key();
        let mut cost = lock(&self.cost);
        let current = lock(&self.saved).current(cost.as_ref(), hash.as_deref(), league);
        cost.clone_from(&current);
        current
    }

    /// The key the build's price is saved under: a hash of the imported code, or, with no
    /// code, of the captured gear that is then the build (never the code itself).
    fn price_key(&self) -> Option<String> {
        match (lock(&self.stored_code).clone(), self.gear_key()) {
            (Some(code), _) => {
                let fingerprint = lock(&self.targets).1.clone();
                Some(pricing::code_hash(&if fingerprint.is_empty() {
                    code
                } else {
                    format!("{code}\n#targets {fingerprint}")
                }))
            }
            (None, gear) => gear,
        }
    }

    /// The key the captured gear's price is saved under.
    fn gear_key(&self) -> Option<String> {
        lock(&self.overlay)
            .as_ref()
            .map(|o| pricing::code_hash(&format!("#gear {}", o.fingerprint)))
    }

    /// The key a set's price is saved under.
    fn key_of(&self, set: PriceSet) -> Option<String> {
        match set {
            PriceSet::Build => self.price_key(),
            PriceSet::Gear => self.gear_key(),
        }
    }

    /// The last price of the captured gear in the current league (also partial), like
    /// [`Self::current_cost`] for the build.
    pub(crate) fn current_gear_cost(&self, league: Option<&str>) -> Option<pricing::BuildCost> {
        let hash = self.gear_key();
        let mut cost = lock(&self.gear_cost);
        let current = lock(&self.saved).current(cost.as_ref(), hash.as_deref(), league);
        cost.clone_from(&current);
        current
    }

    /// Runs `f` on the captured gear's last price in `league`, without copying it when this
    /// session already holds it (the inventory icons read it on every show).
    pub(crate) fn with_gear_cost<R>(
        &self,
        league: Option<&str>,
        f: impl FnOnce(&pricing::BuildCost) -> R,
    ) -> Option<R> {
        {
            let cost = lock(&self.gear_cost);
            if let (Some(c), Some(league)) = (cost.as_ref(), league)
                && c.league
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case(league))
            {
                return Some(f(c));
            }
        }
        self.current_gear_cost(league).as_ref().map(f)
    }

    /// The captured items (and the slots marked empty) of the active character.
    pub(crate) fn gear_items(&self) -> Option<(GearItems, Vec<String>)> {
        lock(&self.overlay)
            .as_ref()
            .map(|o| (o.items.clone(), o.empty.clone()))
    }

    /// The captured gear as equipped items (one per item), for the Build view's "current"
    /// side; empty without captured gear.
    pub(crate) fn gear_equipment(&self) -> Vec<build::EquippedItem> {
        let Some(o) = lock(&self.overlay).clone() else {
            return Vec::new();
        };
        build::Build::from_character(&o.class, o.level)
            .with_equipment(&o.items, &[])
            .equipped_items()
    }

    /// Puts the captured gear of the active character on the build (or takes it off), and
    /// forgets what was computed for the old one.
    pub(crate) fn set_overlay(&self, overlay: Option<Overlay>) {
        *lock(&self.overlay) = overlay;
        self.generation.fetch_add(1, Ordering::SeqCst);
        *lock(&self.composed) = None;
        // The imported build's own price does not depend on the captured gear.
        if !self.has_code() {
            *lock(&self.cost) = None;
        }
        *lock(&self.gear_cost) = None;
    }

    /// A hash of the imported code (the key the player's local edits of the build are kept
    /// under); `None` without an imported build.
    pub(crate) fn build_key(&self) -> Option<String> {
        lock(&self.stored_code).as_deref().map(pricing::code_hash)
    }

    /// The build's class and level come from the game log or the player's pick, not from
    /// an export: captured gear alone. Such a header is level and class progress data.
    pub(crate) fn header_from_log(&self) -> bool {
        lock(&self.overlay).is_some() && !self.has_code()
    }

    /// Puts the player's wanted items on the imported build's slots (empty: none).
    pub(crate) fn set_targets(&self, items: GearItems) {
        let fingerprint = if items.is_empty() {
            String::new()
        } else {
            pricing::code_hash(&serde_json::to_string(&items).unwrap_or_default())
        };
        *lock(&self.targets) = (items, fingerprint);
        self.generation.fetch_add(1, Ordering::SeqCst);
        *lock(&self.composed) = None;
        *lock(&self.cost) = None;
    }

    /// Whether the imported build has a code (so "Remove" and "Change" mean something).
    pub(crate) fn has_code(&self) -> bool {
        lock(&self.stored_code).is_some()
    }

    /// The active profile or its build changed (`Gear::push_to_builds`): its own code
    /// becomes the build, or none. Returns whether the build changed; the caller then runs
    /// [`after_switch`].
    pub(crate) fn set_profile(&self, character: Option<String>, code: Option<String>) -> bool {
        let mut active = lock(&self.character);
        let moved = *active != character;
        *active = character;
        // A profile change always starts over (its own price, edits and live tree), even
        // when two profiles hold the same code.
        if moved {
            *lock(&self.stored_code) = None;
            *lock(&self.current) = None;
        }
        self.put_code(code) || moved
    }

    /// The active profile's name, when there is one.
    pub(crate) fn character(&self) -> Option<String> {
        lock(&self.character).clone()
    }

    /// Makes `code` the build in memory. Returns whether it changed.
    fn put_code(&self, code: Option<String>) -> bool {
        let mut stored = lock(&self.stored_code);
        if *stored == code {
            return false;
        }
        *stored = code;
        *lock(&self.current) = None;
        self.generation.fetch_add(1, Ordering::SeqCst);
        *lock(&self.composed) = None;
        *lock(&self.cost) = None;
        true
    }

    /// The active profile's PoB code as it was imported (the Build view's "Copy PoB code"
    /// and "Export .build", `build_export.rs`).
    pub(crate) fn active_code(&self) -> Option<String> {
        lock(&self.stored_code).clone()
    }

    /// The imported build, decoding the saved code the first time.
    async fn imported(&self) -> Result<Option<Arc<build::Build>>, String> {
        let current = lock(&self.current).clone();
        if current.is_some() {
            return Ok(current);
        }
        let Some(code) = lock(&self.stored_code).clone() else {
            return Ok(None);
        };
        let result = decode(code.clone()).await;
        // Another character (or an import) may have replaced the code meanwhile: the
        // result is kept only for the code still in use, never put on another character.
        let mut stored = lock(&self.stored_code);
        if stored.as_deref() != Some(code.as_str()) {
            return Ok(None);
        }
        match result {
            Ok(build) => {
                *lock(&self.current) = Some(build.clone());
                Ok(Some(build))
            }
            Err(e) => {
                // A saved code that no longer decodes (e.g. a format change) is dropped
                // from memory; the player imports again.
                *stored = None;
                Err(e)
            }
        }
    }

    /// Puts the live tree on the build (`None`: the imported tree). Returns whether it
    /// changed anything.
    pub(crate) fn set_live_nodes(&self, nodes: Option<Vec<u32>>) -> bool {
        let mut live = lock(&self.live);
        if *live == nodes {
            return false;
        }
        *live = nodes;
        *lock(&self.live_built) = None;
        true
    }

    /// The active build as every feature reads it: the imported one with the captured gear
    /// and the passive tree the game log kept up to date on it.
    pub(crate) async fn active(&self) -> Result<Option<Arc<build::Build>>, String> {
        let Some(base) = self.gear_active().await? else {
            return Ok(None);
        };
        let Some(nodes) = lock(&self.live).clone() else {
            return Ok(Some(base));
        };
        if let Some((from, built)) = lock(&self.live_built).clone()
            && Arc::ptr_eq(&from, &base)
        {
            return Ok(Some(built));
        }
        let built = Arc::new(base.with_tree_nodes(&nodes));
        *lock(&self.live_built) = Some((base, built.clone()));
        Ok(Some(built))
    }

    /// What the AI provider's tools see: the live tree only when the player shared the log
    /// with the provider (`ProgressPermit`), the imported tree otherwise.
    pub(crate) async fn active_for_provider(
        &self,
        shared: bool,
    ) -> Result<Option<Arc<build::Build>>, String> {
        if shared {
            self.active().await
        } else {
            self.gear_active().await
        }
    }

    /// The imported build with the captured gear on it, or the gear alone, with the
    /// imported passive tree.
    pub(crate) async fn gear_active(&self) -> Result<Option<Arc<build::Build>>, String> {
        loop {
            let generation = self.generation.load(Ordering::SeqCst);
            let imported = self.imported().await?;
            // An imported build is the build; the captured gear sits next to it (the
            // "current" side). Without one, the captured gear alone is the build.
            let overlay = if imported.is_some() {
                None
            } else {
                lock(&self.overlay).clone()
            };
            let Some(overlay) = overlay else {
                // An imported build, with the player's wanted items on their slots.
                let targets = lock(&self.targets).0.clone();
                let Some(base) = imported.filter(|_| !targets.is_empty()) else {
                    if self.generation.load(Ordering::SeqCst) == generation {
                        return Ok(lock(&self.current).clone());
                    }
                    continue;
                };
                if let Some(composed) = lock(&self.composed).clone() {
                    return Ok(Some(composed));
                }
                let composed = Arc::new((*base).clone().with_equipment(&targets, &[]));
                let mut slot = lock(&self.composed);
                if self.generation.load(Ordering::SeqCst) == generation {
                    *slot = Some(composed.clone());
                    return Ok(Some(composed));
                }
                continue;
            };
            if let Some(composed) = lock(&self.composed).clone() {
                return Ok(Some(composed));
            }
            let base = match imported {
                Some(b) => (*b).clone(),
                None => build::Build::from_character(&overlay.class, overlay.level),
            };
            let composed = Arc::new(base.with_equipment(&overlay.items, &overlay.empty));
            // Under the lock: stored only if nothing changed since the inputs were read.
            let mut slot = lock(&self.composed);
            if self.generation.load(Ordering::SeqCst) == generation {
                *slot = Some(composed.clone());
                return Ok(Some(composed));
            }
        }
    }

    /// Whether `build` is still the active one (an overlay or an import did not replace
    /// it meanwhile).
    fn is_active(&self, build: &Arc<build::Build>) -> bool {
        let gear_only = lock(&self.current).is_none() && lock(&self.overlay).is_some();
        let targeted = lock(&self.current).is_some() && !lock(&self.targets).0.is_empty();
        let held = if gear_only || targeted {
            lock(&self.composed).clone()
        } else {
            lock(&self.current).clone()
        };
        held.is_some_and(|b| Arc::ptr_eq(&b, build))
    }
}

impl Builds {
    /// The active build's profile and the summary of its last price, for the upgrades
    /// (`upgrades.rs`): data in memory only, never a request. `None` without a build.
    pub(crate) async fn profile_and_cost(
        &self,
    ) -> Result<Option<(domain::BuildProfile, Option<domain::BuildCostSummary>)>, String> {
        let Some(build) = self.active().await? else {
            return Ok(None);
        };
        Ok(Some((build.profile(), self.cost_summary())))
    }
}

/// Reads `build-price.json`; empty when missing or unusable (logged without its content).
fn load_prices(file: &Path) -> pricing::SavedBuildPrices {
    match std::fs::read_to_string(file) {
        Ok(text) => {
            let (saved, note) = pricing::SavedBuildPrices::from_json(&text);
            if let Some(note) = note {
                log::warn!("build price file: {note:?}");
            }
            saved
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => pricing::SavedBuildPrices::default(),
        Err(e) => {
            log::warn!("build price file unreadable, ignoring it: {e}");
            pricing::SavedBuildPrices::default()
        }
    }
}

/// Removes temp files of writes a crash left behind (`<name>.json.<pid>.<n>.tmp`).
pub(crate) fn clean_stale_tmp(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.contains(".json.") && name.ends_with(".tmp") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Writes a file atomically (temp file + rename).
pub(crate) fn write_atomic(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // A name of its own per write, so two writes of the same file never share a temp file.
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let tmp = file.with_extension(format!(
        "json.{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        // On disk before the rename makes it the file: a crash leaves the old or the new one.
        f.sync_all()?;
        std::fs::rename(&tmp, file)
    };
    let result = write();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn decode(code: String) -> Result<Arc<build::Build>, String> {
    tauri::async_runtime::spawn_blocking(move || build::decode(&code))
        .await
        .map_err(|e| format!("could not decode the build: {e}"))?
        .map(Arc::new)
        .map_err(|e| format!("could not read the build code: {e}"))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What follows a change of the build in memory (an import, a pick, a removal or another
/// character): the price of the new build in the current league comes back, its local
/// edits are put on it, and the features that read the build forget the old one. An
/// import or a removal (`fresh`, with the character it was for, read when the build was
/// linked) also starts the live passive tree over for that character.
pub(crate) fn after_switch(state: &State, fresh: Option<Option<&str>>) {
    let builds = &state.builds;
    if let Some(character) = fresh {
        crate::passives::on_import(state, character);
    } else {
        // The live tree is recomputed for the character in use on the next read.
        builds.set_live_nodes(None);
    }
    let league = state.pricer.current_league();
    let restored =
        lock(&builds.saved).current(None, builds.price_key().as_deref(), league.as_deref());
    *lock(&builds.cost) = restored;
    state.crafting.on_build_changed();
    state.targets.push_to_builds(state);
}

/// The active build, or `None` when none was imported.
#[tauri::command]
pub async fn get_build(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Option<OwnedSummary>, String> {
    let state = state.inner().clone();
    state.gear.resync(&state);
    let owner = state.builds.character();
    let league = owner_league(&state, owner.as_deref());
    let Some(b) = state.builds.active().await? else {
        return Ok(None);
    };
    // The profile changed while the build was decoded: not this one's.
    if state.builds.character() != owner || state.gear.active_key().and_then(|k| k.league) != league
    {
        return Ok(None);
    }
    let mut summary = b.summary();
    // Gems the player added by hand show as one more skill group.
    summary.skill_groups.extend(
        state
            .targets
            .gem_group(&state.builds.build_key().unwrap_or_default()),
    );
    Ok(Some(OwnedSummary {
        owner,
        league,
        summary,
    }))
}

/// The league of the active profile `owner` (`None` when another profile is active now):
/// a same-name character of another league is another character (R-LOG-006).
fn owner_league(state: &State, owner: Option<&str>) -> Option<String> {
    state
        .gear
        .active_key()
        .filter(|k| Some(k.name.as_str()) == owner)
        .and_then(|k| k.league)
}

/// A build summary with the profile it belongs to (`owner`, `league`), so the overlay shows
/// it only for that profile (change `character-profiles`, R-LOG-006).
#[derive(Debug, Serialize)]
pub struct OwnedSummary {
    pub owner: Option<String>,
    pub league: Option<String>,
    #[serde(flatten)]
    pub summary: build::BuildSummary,
}

/// Why an import failed: the English message, and the same as a code for the overlay's
/// language (`rust.<code>`), when there is one.
#[derive(Debug, Serialize)]
pub struct ImportError {
    pub message: String,
    pub text: Option<domain::Text>,
}

impl From<String> for ImportError {
    fn from(message: String) -> Self {
        Self {
            message,
            text: None,
        }
    }
}

/// Decodes a pasted PoB export code, makes it the active build and saves the code.
#[tauri::command]
pub async fn import_build(
    state: tauri::State<'_, Arc<State>>,
    code: String,
) -> Result<OwnedSummary, ImportError> {
    let state = state.inner().clone();
    let builds = &state.builds;
    if builds.busy.swap(true, Ordering::SeqCst) {
        return Err(busy_error(builds));
    }
    let _busy = BusyGuard(&builds.busy);
    // The profile the player imports for, read before the decode: a switch meanwhile never
    // puts this code on another character.
    let character = builds.character();
    let code = code.trim().to_string();
    let to_decode = code.clone();
    let decoded = tauri::async_runtime::spawn_blocking(move || build::decode(&to_decode))
        .await
        .map_err(|e| format!("could not decode the build: {e}"))?
        .map(Arc::new)
        .map_err(|e| ImportError {
            message: format!("could not read the build code: {e}"),
            text: Some(e.text()),
        })?;
    let summary = decoded.summary();
    // Saved on that profile only, while it is still the active one.
    let Some(name) = character.clone() else {
        return Err("pick your character first".to_string().into());
    };
    let saved = state.gear.set_build(
        &state,
        &name,
        Some(domain::capture::ProfileBuild {
            code: code.clone(),
            label: Some(summary.label()),
            saved_at: now(),
        }),
    );
    if !saved {
        return Err(
            "could not save the build: the character changed or the code is too big"
                .to_string()
                .into(),
        );
    }
    {
        let stored = lock(&builds.stored_code);
        if stored.as_deref() == Some(code.as_str()) {
            *lock(&builds.current) = Some(decoded);
            builds.generation.fetch_add(1, Ordering::SeqCst);
        }
    }
    // The same build imported again gets its saved price of the current league back.
    after_switch(&state, Some(character.as_deref()));
    Ok(OwnedSummary {
        league: owner_league(&state, character.as_deref()),
        owner: character,
        summary,
    })
}

/// "Copy a build from another character" (change `character-profiles`): every other
/// profile's build (owner, league, date) and the archived ones from before profiles. Only on
/// the player's click; a build saved without a label is decoded once to make it.
#[tauri::command]
pub async fn list_builds(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<domain::capture::BuildSource>, String> {
    let state = state.inner().clone();
    let unlabelled = state.gear.unlabelled();
    if !unlabelled.is_empty() {
        let labels = tauri::async_runtime::spawn_blocking(move || {
            unlabelled
                .into_iter()
                .map(|(id, code)| {
                    // A code that no longer decodes still gets a label, so it is tried once.
                    let label = build::decode(&code)
                        .map_or_else(|_| "?".to_string(), |b| b.summary().label());
                    (id, label)
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| format!("could not read the saved builds: {e}"))?;
        state.gear.set_labels(labels);
    }
    Ok(state.gear.copy_sources())
}

/// The player copies build `id` (from [`list_builds`]) to the ACTIVE profile: it becomes
/// that profile's own copy. Refused with no active profile.
#[tauri::command]
pub async fn choose_build(
    state: tauri::State<'_, Arc<State>>,
    id: String,
) -> Result<Option<OwnedSummary>, String> {
    let state = state.inner().clone();
    let builds = &state.builds;
    if builds.busy.swap(true, Ordering::SeqCst) {
        return Err(busy_message(builds));
    }
    let _busy = BusyGuard(&builds.busy);
    let Some(name) = builds.character() else {
        return Err("pick your character first".into());
    };
    if !state.gear.copy_build(&state, &name, &id) {
        return Err("that build is no longer saved".into());
    }
    // A new build for this character: its live tree starts over, as on an import.
    after_switch(&state, Some(Some(name.as_str())));
    let owner = builds.character();
    let league = owner_league(&state, owner.as_deref());
    Ok(builds.active().await?.map(|b| OwnedSummary {
        owner,
        league,
        summary: b.summary(),
    }))
}

/// The active profile no longer has a build.
#[tauri::command]
pub async fn clear_build(state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    let state = state.inner().clone();
    let builds = &state.builds;
    if builds.busy.swap(true, Ordering::SeqCst) {
        return Err(busy_message(builds));
    }
    let _busy = BusyGuard(&builds.busy);
    let character = builds.character();
    if let Some(name) = &character {
        state.gear.set_build(&state, name, None);
    }
    after_switch(&state, Some(character.as_deref()));
    Ok(())
}

fn busy_error(builds: &Builds) -> ImportError {
    let code = if builds.running.load(Ordering::SeqCst) {
        "build_busy_pricing"
    } else {
        "build_busy_changing"
    };
    ImportError {
        message: busy_message(builds),
        text: Some(domain::Text::new(code, &[])),
    }
}

fn busy_message(builds: &Builds) -> String {
    if builds.running.load(Ordering::SeqCst) {
        "The build is being priced; cancel it first".into()
    } else {
        "The build is being changed; try again in a moment".into()
    }
}

/// The running build price, if any (busy flag and last progress).
#[tauri::command]
pub fn get_build_price_state(state: tauri::State<'_, Arc<State>>) -> PriceState {
    let builds = &state.builds;
    let running = builds.running.load(Ordering::SeqCst);
    PriceState {
        running,
        set: *lock(&builds.running_set),
        cancelling: running && builds.cancel.load(Ordering::SeqCst),
        progress: if running {
            lock(&builds.progress).clone()
        } else {
            None
        },
    }
}

/// The last build price result for the active build in the current league, if any: the
/// one "Price missing only" resumes from. Asks poe2scout for the current league when it is
/// not known yet (refreshed when stale; never a trade request).
#[tauri::command]
pub async fn get_build_cost(
    state: tauri::State<'_, Arc<State>>,
    set: Option<PriceSet>,
) -> Result<Option<pricing::BuildCost>, String> {
    let state = state.inner().clone();
    let league = current_league(&state).await;
    Ok(match set.unwrap_or_default() {
        PriceSet::Build => state.builds.current_cost(league.as_deref()),
        PriceSet::Gear => state.builds.current_gear_cost(league.as_deref()),
    })
}

/// The league prices are for: the one set, else the blank setting's league (asking for it
/// when not known yet). `None` when no league is set and none is decidable (the league
/// lists unavailable or empty): never a cached snapshot's league.
pub(crate) async fn current_league(state: &State) -> Option<String> {
    if let Some(league) = state.pricer.current_league() {
        return Some(league);
    }
    // Refreshes `detected` when due; the snapshot itself is not a league source.
    let _ = state.pricer.rates_snapshot().await;
    state.pricer.current_league()
}

/// Prices the active build. Only the "Price this build" (`mode` all, the default) and
/// "Price missing only" (`mode` missing: only the tiers the last result left pending or
/// off) buttons call it: trade searches one at a time through the rate limiter (progress
/// as `build-price` events), only with trade pricing on (otherwise uniques only), stopped
/// by `cancel_build_price`. Reads no clipboard and sends nothing to the game.
#[tauri::command]
pub async fn price_build(
    window: WebviewWindow,
    state: tauri::State<'_, Arc<State>>,
    mode: Option<pricing::PriceMode>,
    set: Option<PriceSet>,
) -> Result<pricing::BuildCost, String> {
    let state = state.inner().clone();
    let builds = &state.builds;
    // Taken before loading the build, so a Remove or a Cancel during the first decode is
    // not lost and nothing is searched for a build that is gone.
    if builds.busy.swap(true, Ordering::SeqCst) {
        return Err(if builds.running.load(Ordering::SeqCst) {
            "The build is already being priced".into()
        } else {
            busy_message(builds)
        });
    }
    let busy = BusyGuard(&builds.busy);
    builds.cancel.store(false, Ordering::SeqCst);
    *lock(&builds.progress) = None;
    *lock(&builds.running_set) = set.unwrap_or_default();
    builds.running.store(true, Ordering::SeqCst);
    let running = BusyGuard(&builds.running);

    let result = run_price(
        &window,
        &state,
        mode.unwrap_or_default(),
        set.unwrap_or_default(),
    )
    .await;
    drop(running);
    drop(busy);
    // For views that opened during the run and have no pending call; `null` without a
    // result.
    let _ = window.emit(
        DONE_EVENT,
        PriceDone {
            set: set.unwrap_or_default(),
            cost: result.as_ref().ok().cloned(),
        },
    );
    result
}

async fn run_price(
    window: &WebviewWindow,
    state: &Arc<State>,
    mode: pricing::PriceMode,
    set: PriceSet,
) -> Result<pricing::BuildCost, String> {
    let builds = &state.builds;
    // The price does not depend on the passive tree, and `is_active` compares this build.
    let build = builds
        .gear_active()
        .await?
        .ok_or_else(|| "Import a build first".to_string())?;
    if builds.cancel.load(Ordering::SeqCst) {
        return Err("cancelled".into());
    }

    // The same per-slot pricing for either set; the gear's items are the captured ones.
    let slots: Vec<pricing::BuildSlot> = match set {
        PriceSet::Build => build
            .equipped_items()
            .into_iter()
            .filter_map(|e| {
                Some(pricing::BuildSlot {
                    slots: e.slots,
                    item: e.item?,
                })
            })
            .collect(),
        PriceSet::Gear => builds
            .gear_equipment()
            .into_iter()
            .filter_map(|e| {
                Some(pricing::BuildSlot {
                    slots: e.slots,
                    item: e.item?,
                })
            })
            .collect(),
    };
    if slots.is_empty() {
        return Err("There are no items to price".into());
    }
    let key = builds.key_of(set);
    // The character whose gear this run prices (the active one may change meanwhile).
    let character = state.gear.active_name();
    let options = pricing::BuildCostOptions {
        trade_enabled: state.settings().trade_enabled,
    };
    let emitter = window.clone();
    let progress_state = state.clone();
    let progress = move |p: pricing::BuildProgress| {
        *lock(&progress_state.builds.progress) = Some(p.clone());
        let _ = emitter.emit(PROGRESS_EVENT, ProgressOut { set, progress: p });
    };
    // The same result the view counted "missing" tiers from (`get_build_cost`).
    let previous = match mode {
        pricing::PriceMode::Missing => {
            let league = current_league(state).await;
            match set {
                PriceSet::Build => builds.current_cost(league.as_deref()),
                PriceSet::Gear => builds.current_gear_cost(league.as_deref()),
            }
        }
        pricing::PriceMode::All => None,
    };
    let cost = state
        .pricer
        .price_build_resuming(
            &slots,
            options,
            previous.as_ref(),
            &builds.cancel,
            &progress,
        )
        .await;
    log::info!(
        "build priced: {} slots, {} trade searches, {} tiers kept{}",
        cost.slots.len(),
        cost.searches,
        cost.reused,
        cost.stopped
            .as_deref()
            .map(|s| format!(", stopped: {s}"))
            .unwrap_or_default()
    );
    // Import and removal are refused while busy, so the build can't have changed; check
    // anyway before keeping the result.
    let same = match set {
        PriceSet::Build => builds.is_active(&build),
        PriceSet::Gear => builds.key_of(set) == key,
    };
    if same {
        match set {
            PriceSet::Build => *lock(&builds.cost) = Some(cost.clone()),
            PriceSet::Gear => *lock(&builds.gear_cost) = Some(cost.clone()),
        }
        // The captured items' own prices (Wealth's gear value), kept per slot and item:
        // a run of the captured gear, or of the build when the captured gear is the build.
        if (set == PriceSet::Gear || !builds.has_code())
            && let Some(character) = &character
        {
            state.gear.record_run_prices(character, &cost, false);
        }
        if let Some(key) = key {
            let text = {
                let mut saved = lock(&builds.saved);
                saved.put(&key, cost.clone());
                saved.to_json()
            };
            let file = builds.price_file.clone();
            // A failed save keeps the result in memory; only a restart loses it.
            match tauri::async_runtime::spawn_blocking(move || write_atomic(&file, &text)).await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => log::warn!("could not save the build price: {e}"),
                Err(e) => log::warn!("could not save the build price: {e}"),
            }
        }
    }
    Ok(cost)
}

/// Stops a running build price before its next search (the one in flight finishes).
#[tauri::command]
pub fn cancel_build_price(state: tauri::State<'_, Arc<State>>) {
    state.builds.cancel.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_atomic_writes_never_leave_a_torn_file_or_a_temp_file() {
        let dir = std::env::temp_dir().join(format!("exiled-write-atomic-{}", std::process::id()));
        let file = dir.join("data.json");
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let file = file.clone();
                std::thread::spawn(move || {
                    for n in 0..25 {
                        let text = format!("{{\"writer\":{i},\"n\":{n}}}");
                        let _ = write_atomic(&file, &text);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            serde_json::from_str::<serde_json::Value>(&text).is_ok(),
            "{text}"
        );
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "tmp")
            })
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
