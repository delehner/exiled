//! Craft view and "buy vs craft" (issue #67; `docs/architecture.md`, 3.1 and 3.2).
//!
//! - The league's crafting data (rules live in data, never in code) is the published bundle
//!   for the poe2scout league (`crafting::remote::LeagueStore`: downloaded from our site
//!   `updates/crafting-data/`, verified by SHA-256, cached), else an older cache, else the
//!   synthetic league bundled with the app; loaded off the UI thread into a
//!   `crafting::EnginePlanner`, and the view says which one it used.
//! - `craft_plan` plans for a build slot or the last checked item with the poe2scout
//!   rates (`Pricer::rates_snapshot`: no trade request), on a blocking thread with a time
//!   budget; a new plan or `cancel_craft_plan` stops the previous one. The result also
//!   goes out as a `craft-plan` event.
//! - Buy prices: the slot's tiers from the last build price, the price of the last checked
//!   item, and the result of "Search buy price". That search is the only trade request
//!   here: one search + one fetch per click, through the rate limiter (ADR 0005).
//! - `craft_plan_for_agent`: the agent's `craft_plan` tool, same planner (local apart from
//!   poe2scout).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ::crafting::remote::{DataOrigin, Fetch, LeagueStore};
use domain::{
    CraftError, CraftPlanner, CraftPlans, CraftRequest, CraftTarget, Price, PriceOrigin, Rates,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::{BusyGuard, LastCheck, SearchError, State, TRADE_DISABLED};

/// Event with a [`CraftEvent`] when a plan finishes (or fails).
const PLAN_EVENT: &str = "craft-plan";

/// What the Craft view plans for (`nav.svelte.ts`, `ItemSource`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CraftSource {
    /// The last price-checked item (kept in memory by the shell, never re-read).
    LastChecked,
    /// The build's item in this PoB slot.
    Slot { slot: String },
    /// An item the player builds by hand in the Craft tab: the view sends the target.
    Custom,
}

/// Crafting state of the shell.
#[derive(Default)]
pub struct Crafting {
    planner: Mutex<Option<Loaded>>,
    /// Serializes the first load (2 MB of JSON) so two views don't load it twice.
    loading: tauri::async_runtime::Mutex<()>,
    /// Id of the latest plan request; older runs are stale.
    generation: AtomicU64,
    /// Cancel flag of the running plan.
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    running: AtomicBool,
    /// The last plan (any source), for a view that opens in the middle of a run.
    last: Mutex<Option<CraftView>>,
    /// "Search buy price" results, by source, until the build or the checked item changes.
    searched: Mutex<Vec<(CraftSource, Price)>>,
    /// A "Search buy price" in flight.
    search_busy: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One buy price to compare a plan with, in the base unit.
#[derive(Debug, Clone, Serialize)]
pub struct BuyOption {
    /// What it is ("Build price: recommended", "Checked item", "Trade search").
    pub label: String,
    pub base_value: Option<f64>,
    pub price: Option<Price>,
    pub origin: Option<PriceOrigin>,
}

/// What the Craft view shows.
#[derive(Debug, Clone, Serialize)]
pub struct CraftView {
    /// Request id (the latest wins).
    pub id: u64,
    pub source: CraftSource,
    /// Item or slot name.
    pub name: String,
    pub plans: CraftPlans,
    pub buy: Vec<BuyOption>,
    pub divine_price: Option<f64>,
    pub league: String,
    /// Where the crafting data came from: published (downloaded or cached), an older cache,
    /// or the bundled synthetic league (the view warns about the last two).
    pub data_origin: DataOrigin,
}

/// Why no plan came out: a `CraftError` from the planner, or a message (no rates, no
/// build...).
#[derive(Debug, Clone, Serialize)]
pub struct CraftFailure {
    pub id: u64,
    pub error: Option<CraftError>,
    pub message: String,
    /// `message` as a code for the overlay's language (plain text when it has none).
    pub message_text: Option<Box<::domain::Text>>,
}

/// An error of the custom item commands, with its text for the overlay's language.
#[derive(Debug, Clone, Serialize)]
pub struct CustomError {
    pub message: String,
    pub message_text: ::domain::Text,
}

impl CustomError {
    fn new(message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            message_text: ::crafting::texts::coded("custom", &message),
            message,
        }
    }
}

impl CraftFailure {
    fn new(id: u64, message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            id,
            error: None,
            message_text: Some(Box::new(::crafting::texts::coded("custom", &message))),
            message,
        }
    }

    fn craft(id: u64, error: CraftError) -> Self {
        let message_text = match &error {
            CraftError::NotCraftable(class) => Some(Box::new(::domain::Text::new(
                "craft_not_craftable",
                &[("class", class.clone())],
            ))),
            _ => None,
        };
        Self {
            id,
            message: error.to_string(),
            message_text,
            error: Some(error),
        }
    }
}

/// `craft-plan` payload.
#[derive(Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum CraftEvent {
    Done { view: Box<CraftView> },
    Failed { failure: CraftFailure },
}

/// The target as the view starts from, before any edit.
#[derive(Debug, Clone, Serialize)]
pub struct CraftStart {
    pub source: CraftSource,
    pub name: String,
    /// `None` for uniques and items that are not crafted (the view says so).
    pub target: Option<CraftTarget>,
    pub reason: Option<String>,
    /// `reason` and the target's notes as codes for the overlay's language.
    pub reason_text: Option<domain::Text>,
    pub note_texts: Vec<domain::Text>,
}

impl CraftStart {
    fn new(
        source: CraftSource,
        name: String,
        target: Option<CraftTarget>,
        reason: Option<String>,
    ) -> Self {
        Self {
            reason_text: reason
                .as_deref()
                .map(|r| crafting::texts::coded("start", r)),
            note_texts: target
                .as_ref()
                .map(|t| crafting::texts::coded_all("target", &t.notes))
                .unwrap_or_default(),
            source,
            name,
            target,
            reason,
        }
    }
}

/// One currency the player can mark as owned, with its price.
#[derive(Debug, Clone, Serialize)]
pub struct CurrencyOption {
    pub name: String,
    pub base_value: Option<f64>,
}

/// Running state for a view that opens mid-run.
#[derive(Serialize)]
pub struct CraftState {
    running: bool,
    last: Option<CraftView>,
}

impl Crafting {
    /// The checked item changed (`State::set_last_check`): its searches no longer apply.
    /// Its price is read from the shared last check.
    pub fn on_check(&self) {
        lock(&self.searched).retain(|(s, _)| *s != CraftSource::LastChecked);
    }

    /// The build changed: slot searches and plans no longer apply.
    pub fn on_build_changed(&self) {
        lock(&self.searched).retain(|(s, _)| *s == CraftSource::LastChecked);
        let mut last = lock(&self.last);
        if last
            .as_ref()
            .is_some_and(|v| matches!(v.source, CraftSource::Slot { .. }))
        {
            *last = None;
        }
    }

    /// The loaded planner when it still serves `league`: the same league (an empty league,
    /// no rates yet, takes whatever is loaded) and published data, or fallback data younger
    /// than [`RETRY_FALLBACK`]. Returns a copy: the lock is released on return, so callers
    /// may lock `planner` again.
    fn cached(&self, league: &str) -> Option<Loaded> {
        let loaded = lock(&self.planner).clone()?;
        let fresh = (league.is_empty() || loaded.league == league)
            && (matches!(loaded.origin, DataOrigin::Downloaded | DataOrigin::Current)
                || loaded.at.elapsed() < RETRY_FALLBACK);
        fresh.then_some(loaded)
    }

    fn stop_running(&self) {
        if let Some(flag) = lock(&self.cancel).take() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

/// How long a planner built from fallback data (older cache, bundled synthetic league) is
/// kept before the next plan tries the download again.
const RETRY_FALLBACK: Duration = Duration::from_secs(10 * 60);
/// Timeout of one data download request.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
/// Every download of one data load together (index and bundle): past it, the load falls
/// back to the cache or the bundled synthetic league, and the view says so.
const LOAD_DEADLINE: Duration = Duration::from_secs(20);

/// The loaded league data.
#[derive(Clone)]
struct Loaded {
    /// The planner with the weights of `weights` (what plans use).
    planner: Arc<::crafting::EnginePlanner>,
    /// The same data with its own weights, to re-weight from when the telemetry weights
    /// change.
    base: Arc<::crafting::EnginePlanner>,
    origin: DataOrigin,
    at: Instant,
    /// League the data was loaded for (the telemetry weights are per league).
    league: String,
    /// Which telemetry weights `planner` uses.
    weights: WeightsStamp,
}

/// Which weights a planner was built with: origin, source and size of the file, so a change
/// (new local counts, a new download, telemetry turned off) re-weights the planner.
#[derive(Clone, Debug, Default, PartialEq)]
struct WeightsStamp {
    origin: Option<domain::WeightsOrigin>,
    source: String,
    entries: usize,
    samples: u64,
}

impl WeightsStamp {
    fn of(w: &crate::telemetry::CraftingWeights) -> Self {
        match &w.weights {
            Some(file) => Self {
                origin: Some(w.origin),
                source: file.source.clone(),
                entries: file.weights.len(),
                samples: file.weights.iter().map(|e| u64::from(e.samples)).sum(),
            },
            None => Self::default(),
        }
    }
}

/// The planner with the telemetry weights of `league` (`get_crafting_weights`: server
/// aggregates only with telemetry on, else this machine's own counts), keyed by stat
/// template (`crafting::TemplateWeights`). Without weights, the data's own.
fn weighted(
    base: &Arc<::crafting::EnginePlanner>,
    weights: &crate::telemetry::CraftingWeights,
) -> Arc<::crafting::EnginePlanner> {
    let Some(file) = &weights.weights else {
        return base.clone();
    };
    let origin = match weights.origin {
        domain::WeightsOrigin::Server => ::crafting::WeightsOrigin::Server,
        domain::WeightsOrigin::Local => ::crafting::WeightsOrigin::Local,
        domain::WeightsOrigin::Uniform => ::crafting::WeightsOrigin::Uniform,
        domain::WeightsOrigin::Data => ::crafting::WeightsOrigin::Data,
    };
    match ::crafting::TemplateWeights::new(
        file.weights
            .iter()
            .map(|e| (e.mod_id.as_str(), e.weight, e.samples)),
        origin,
    ) {
        Ok(w) => Arc::new(base.as_ref().clone().with_weights(Arc::new(w))),
        Err(e) => {
            log::warn!("crafting weights not used: {e}");
            base.clone()
        }
    }
}

/// The telemetry craft detector's [`::telemetry::Inference`] over the crafting engine
/// (`Engine::from_parsed` + `Engine::infer`): every method in the league data with its
/// likelihood, grouped into the currencies a telemetry record names. Items the data can't
/// map fully, and engine errors, fall back to the rules (`telemetry::RuleInference`).
struct EngineInference(Arc<::crafting::EnginePlanner>);

impl ::telemetry::Inference for EngineInference {
    fn candidates(&self, change: &::telemetry::Change<'_>) -> Vec<::telemetry::record::Candidate> {
        let engine = self.0.engine();
        let mapped = engine
            .from_parsed(change.before_item)
            .ok()
            .zip(engine.from_parsed(change.after_item).ok())
            .filter(|(b, a)| b.unmatched.is_empty() && a.unmatched.is_empty());
        let Some((before, after)) = mapped else {
            return ::telemetry::RuleInference.candidates(change);
        };
        let Ok(found) = engine.infer(&before.item, &after.item) else {
            return ::telemetry::RuleInference.candidates(change);
        };
        let mut by_currency: Vec<(::telemetry::record::Currency, f64)> = Vec::new();
        for f in &found {
            let Some(currency) = currency_of(engine, &f.method) else {
                continue;
            };
            match by_currency.iter_mut().find(|(c, _)| *c == currency) {
                Some((_, w)) => *w += f.posterior,
                None => by_currency.push((currency, f.posterior)),
            }
        }
        let total: f64 = by_currency.iter().map(|(_, w)| w).sum();
        if total <= 0.0 {
            return Vec::new();
        }
        by_currency.sort_by(|a, b| b.1.total_cmp(&a.1));
        by_currency
            .into_iter()
            .map(|(currency, w)| ::telemetry::record::Candidate {
                currency,
                weight: w / total,
            })
            .collect()
    }
}

/// The telemetry currency a method of the data counts as: essences by effect (a guaranteed
/// mod), the basic orbs by id (any tier, any omen: `greater_exalt+omen_x` is an exalt).
/// Other methods (desecration, fracturing, Divine Orbs...) are not telemetry currencies.
fn currency_of(engine: &::crafting::Engine, method: &str) -> Option<::telemetry::record::Currency> {
    use ::telemetry::record::Currency::*;
    let def = engine.methods().iter().find(|m| m.id == method)?;
    if def
        .effects
        .iter()
        .any(|e| matches!(e, ::crafting::data::Effect::AddGuaranteed { .. }))
    {
        return Some(Essence);
    }
    let id = method.split('+').next().unwrap_or(method);
    let id = id
        .strip_prefix("greater_")
        .or_else(|| id.strip_prefix("perfect_"))
        .unwrap_or(id);
    Some(match id {
        "transmute" => Transmutation,
        "augment" => Augmentation,
        "regal" => Regal,
        "alchemy" => Alchemy,
        "exalt" => Exalted,
        "chaos" => Chaos,
        "annul" => Annulment,
        _ => return None,
    })
}

/// HTTPS GET for the league data (`crafting::remote::Fetch`): our own site only
/// (`updates/crafting-data/`), nothing about the player is sent. Runs on a blocking thread.
/// Every request ends by `deadline` (one load's downloads share it).
struct HttpFetch {
    client: reqwest::Client,
    deadline: Instant,
}

impl HttpFetch {
    fn new() -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| format!("no HTTP client for the crafting data: {e}"))?;
        Ok(Self {
            client,
            deadline: Instant::now() + LOAD_DEADLINE,
        })
    }
}

impl Fetch for HttpFetch {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("timed out".into());
        }
        tauri::async_runtime::block_on(async {
            let mut response = self
                .client
                .get(url)
                .timeout(left.min(FETCH_TIMEOUT))
                .send()
                .await
                .map_err(|e| e.without_url().to_string())?;
            if !response.status().is_success() {
                return Err(format!("HTTP {}", response.status().as_u16()));
            }
            if response.content_length().is_some_and(|n| n > max_bytes) {
                return Err("response too large".into());
            }
            let mut body = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|e| e.without_url().to_string())?
            {
                body.extend_from_slice(&chunk);
                if body.len() as u64 > max_bytes {
                    return Err("response too large".into());
                }
            }
            Ok(body)
        })
    }
}

/// No network: the cache, else the bundled league.
struct Offline;

impl Fetch for Offline {
    fn get(&self, _url: &str, _max_bytes: u64) -> Result<Vec<u8>, String> {
        Err("offline".into())
    }
}

/// The synthetic league bundled with the app (offline fallback), or the repository's in a
/// debug build run from the source tree.
fn bundled_dirs(app: &AppHandle) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        dirs.push(dir.join("data").join(BUNDLED_ID));
    }
    if cfg!(debug_assertions) {
        dirs.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../data")).join(BUNDLED_ID));
    }
    dirs
}

const BUNDLED_ID: &str = "synthetic";

fn load_bundled(dirs: &[PathBuf]) -> Result<::crafting::League, ::crafting::LoadError> {
    let mut last = None;
    for dir in dirs {
        match ::crafting::League::load(dir) {
            Ok(league) => return Ok(league),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or(::crafting::LoadError {
        file: "data".into(),
        message: "the bundled crafting data is missing".into(),
    }))
}

/// The published league id for the poe2scout league: the index entry with that league name
/// (exact, else the one the name contains, e.g. "Hardcore Forbidden Rites"); never another
/// league's data. Offline: the cached league folder with that name.
fn league_id(fetch: &dyn Fetch, cache: &Path, league: &str) -> Option<String> {
    let index = fetch
        .get(
            ::crafting::remote::DEFAULT_INDEX_URL,
            ::crafting::remote::MAX_INDEX_BYTES,
        )
        .ok()
        .and_then(|bytes| serde_json::from_slice::<::crafting::remote::Index>(&bytes).ok());
    if let Some(index) = index {
        let wanted = league.to_lowercase();
        return index
            .leagues
            .iter()
            .find(|e| e.league.to_lowercase() == wanted)
            .or_else(|| {
                index
                    .leagues
                    .iter()
                    .find(|e| !e.league.is_empty() && wanted.contains(&e.league.to_lowercase()))
            })
            .map(|e| e.id.clone());
    }
    let slug: String = league
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let cached: Vec<String> = std::fs::read_dir(cache)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    cached
        .iter()
        .find(|id| slug.ends_with(id.as_str()))
        .cloned()
}

/// Loads the league for `league`: the published bundle (downloaded or cached, verified),
/// else an older cache, else the bundled synthetic league. Blocking: run off the UI thread.
fn load_league(
    fetch: &dyn Fetch,
    cache: &Path,
    league: &str,
    bundled: &[PathBuf],
) -> Result<(::crafting::League, DataOrigin), String> {
    let store = LeagueStore::new(cache);
    let loaded = match league_id(fetch, cache, league) {
        Some(id) => store.load(&id, Some(fetch), || load_bundled(bundled)),
        None => Ok(::crafting::remote::Loaded {
            league: load_bundled(bundled).map_err(|e| e.to_string())?,
            origin: DataOrigin::Bundled {
                reason: "no published crafting data could be reached".into(),
            },
            sha256: None,
        }),
    }
    .map_err(|e| format!("the crafting data could not be read: {e}"))?;
    Ok((loaded.league, loaded.origin))
}

/// `loaded` with the current telemetry weights of its league (re-weighted only when they
/// changed), kept as the shared planner and handed to the upgrades as their craft source.
fn reweigh(state: &State, mut loaded: Loaded) -> Loaded {
    let current = state
        .telemetry
        .crafting_weights(state.settings().telemetry.state(), Some(&loaded.league));
    let stamp = WeightsStamp::of(&current);
    let mut cached = lock(&state.crafting.planner);
    let changed = cached
        .as_ref()
        .is_none_or(|c| c.weights != stamp || !Arc::ptr_eq(&c.base, &loaded.base));
    if !changed {
        return loaded;
    }
    loaded.planner = weighted(&loaded.base, &current);
    loaded.weights = stamp;
    *cached = Some(loaded.clone());
    drop(cached);
    // The upgrades' build-wide plan weighs crafting each slot with the same planner.
    state
        .upgrades
        .set_craft_source(Arc::new(upgrades::PlannerOptions(SlotPlanner(
            loaded.planner.clone(),
        ))));
    loaded
}

/// Loads the league data the first time (which also gives the upgrades their craft
/// options), for features that only need it loaded.
pub(crate) async fn ensure_planner(
    app: &AppHandle,
    state: &State,
    league: &str,
) -> Result<(), String> {
    planner(app, state, league).await.map(|_| ())
}

/// The planner already loaded, without loading or downloading anything (the vendor
/// helper's item levels on a price check).
pub(crate) fn loaded_planner(state: &State) -> Option<Arc<::crafting::EnginePlanner>> {
    lock(&state.crafting.planner)
        .as_ref()
        .map(|l| l.planner.clone())
}

/// Time budget of one slot's plan in the upgrades' build-wide plan: it plans every
/// non-unique slot in one go, so each gets less than the Craft view's search.
const UPGRADE_SLOT_BUDGET_MS: u64 = 1_500;

/// The shared planner as the upgrades see it: the best plan per slot with a shorter
/// search ([`UPGRADE_SLOT_BUDGET_MS`]), so a build-wide plan stays responsive.
struct SlotPlanner(Arc<::crafting::EnginePlanner>);

impl CraftPlanner for SlotPlanner {
    fn plan(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
    ) -> Result<domain::CraftPlanSummary, CraftError> {
        let request = CraftRequest {
            top: 1,
            time_budget_ms: Some(UPGRADE_SLOT_BUDGET_MS),
            ..CraftRequest::default()
        };
        self.0
            .plans(target, rates, base_price, &request)?
            .options
            .into_iter()
            .next()
            .map(|o| o.plan)
            .ok_or(CraftError::Unreachable)
    }

    fn plans(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
        request: &CraftRequest,
    ) -> Result<CraftPlans, CraftError> {
        self.0.plans(target, rates, base_price, request)
    }
}

/// The planner, loading the league data the first time (off the UI thread). A planner on
/// fallback data is replaced after [`RETRY_FALLBACK`].
async fn planner(app: &AppHandle, state: &State, league: &str) -> Result<Loaded, String> {
    // The cached planner is for one league: another league (a league start, the League
    // setting) loads its own data, inference and weights. An empty league (no rates yet)
    // takes whatever is loaded.
    // `reweigh` locks `planner` again: the cached copy is taken by `cached`, which releases
    // the lock before returning (a guard kept alive by an `if let` scrutinee deadlocked the
    // second plan forever).
    if let Some(l) = state.crafting.cached(league) {
        return Ok(reweigh(state, l));
    }
    let _guard = state.crafting.loading.lock().await;
    if let Some(l) = state.crafting.cached(league) {
        return Ok(reweigh(state, l));
    }
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("no cache folder for the crafting data: {e}"))?
        .join("crafting-data");
    let bundled = bundled_dirs(app);
    let league = league.to_string();
    let loaded = tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        let (data, origin) = match HttpFetch::new() {
            Ok(fetch) => load_league(&fetch, &cache, &league, &bundled)?,
            Err(e) => {
                log::warn!("{e}");
                load_league(&Offline, &cache, &league, &bundled)?
            }
        };
        log::info!("crafting data read in {} ms", started.elapsed().as_millis());
        let planner = Arc::new(
            ::crafting::EnginePlanner::from_league(&data)
                .map_err(|e| format!("the crafting data could not be used: {e}"))?,
        );
        Ok::<_, String>(Loaded {
            planner: planner.clone(),
            base: planner,
            origin,
            at: Instant::now(),
            league,
            weights: WeightsStamp::default(),
        })
    })
    .await
    .map_err(|e| format!("loading the crafting data failed: {e}"))??;
    log::info!(
        "crafting data loaded: {} ({:?})",
        loaded.planner.data_version(),
        loaded.origin
    );
    if let DataOrigin::Stale { reason, since } = &loaded.origin {
        log::warn!("using older crafting data (cached since {since:?}): {reason}");
    }
    // Real league data explains the crafts telemetry detects; the bundled synthetic league
    // (made-up numbers) never does.
    if matches!(loaded.origin, DataOrigin::Bundled { .. }) {
        state
            .telemetry
            .set_inference(Box::new(::telemetry::RuleInference));
    } else {
        state
            .telemetry
            .set_inference(Box::new(EngineInference(loaded.base.clone())));
    }
    Ok(reweigh(state, loaded))
}

/// The build's item and target for `slot`.
async fn slot_item(
    state: &State,
    slot: &str,
) -> Result<(String, domain::SlotTarget, Option<item_parser::Item>), String> {
    let build = state
        .builds
        .active()
        .await?
        .ok_or_else(|| "no build imported".to_string())?;
    let profile = build.profile();
    let target = profile
        .slot(slot)
        .cloned()
        .ok_or_else(|| format!("the build has no item in {slot}"))?;
    let item = build
        .equipped_items()
        .into_iter()
        .find(|e| e.slots.iter().any(|s| s == slot))
        .and_then(|e| e.item);
    Ok((target.name.clone(), target, item))
}

/// Message when the checked item changed while something was computed for the old one.
const CHECK_CHANGED: &str = "a new item was checked meanwhile: open Craft this again";

fn item_name(item: &item_parser::Item) -> String {
    item.name.clone().unwrap_or_else(|| item.base_type.clone())
}

/// The craft target of a source, before the player edits it. `checked` is the last check
/// the caller read once (so the whole run uses one item and its price).
async fn start(
    state: &State,
    source: &CraftSource,
    checked: Option<&LastCheck>,
) -> Result<CraftStart, String> {
    match source {
        CraftSource::LastChecked => {
            let item = &checked
                .ok_or_else(|| "no item checked yet".to_string())?
                .item;
            let target = CraftTarget::from_item(item);
            let reason = target
                .is_none()
                .then(|| "uniques and non-equipment items are bought, never crafted".into());
            Ok(CraftStart::new(
                source.clone(),
                item_name(item),
                target,
                reason,
            ))
        }
        CraftSource::Custom => Ok(CraftStart::new(
            source.clone(),
            String::new(),
            None,
            Some("a custom item is built in the Craft tab".into()),
        )),
        CraftSource::Slot { slot } => {
            let (name, target, _) = slot_item(state, slot).await?;
            let craft = CraftTarget::from_slot(&target);
            let reason = craft
                .is_none()
                .then(|| "a unique is bought, never crafted".into());
            Ok(CraftStart::new(source.clone(), name, craft, reason))
        }
    }
}

/// Buy prices for a source: build price tiers or the checked item's price (from the
/// `checked` the run read), plus a trade search the player clicked. All from memory.
fn buy_options(
    state: &State,
    source: &CraftSource,
    checked: Option<&LastCheck>,
    rates: Option<&dyn Rates>,
) -> Vec<BuyOption> {
    let mut out = Vec::new();
    match source {
        CraftSource::LastChecked => {
            if let Some(p) = checked.and_then(|c| c.price(rates)) {
                out.push(BuyOption {
                    label: "Checked item".into(),
                    base_value: p.base_value,
                    origin: Some(p.origin),
                    price: Some(p),
                });
            }
        }
        CraftSource::Custom => {}
        CraftSource::Slot { slot } => {
            if let Some(summary) = state.builds.cost_summary()
                && let Some(s) = summary
                    .slots
                    .iter()
                    .find(|s| s.slots.iter().any(|x| x == slot))
            {
                for (label, value) in [
                    ("Build price: budget", s.budget),
                    ("Build price: recommended", s.recommended),
                    ("Build price: ideal", s.ideal),
                ] {
                    if value.is_some() {
                        out.push(BuyOption {
                            label: label.into(),
                            base_value: value,
                            price: None,
                            origin: s.origin,
                        });
                    }
                }
            }
        }
    }
    for (s, p) in lock(&state.crafting.searched).iter() {
        if s == source {
            out.push(BuyOption {
                label: "Trade search".into(),
                base_value: p.base_value,
                origin: Some(p.origin),
                price: Some(p.clone()),
            });
        }
    }
    out
}

/// The craft target of a source, for the view to show and edit. Memory only.
#[tauri::command]
pub async fn craft_start(
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
) -> Result<CraftStart, String> {
    let state = state.inner().clone();
    let checked = state.last_checked();
    start(&state, &source, checked.as_ref()).await
}

/// Time budget of a Craft view plan when the request has none (as `EnginePlanner`'s).
const DEFAULT_PLAN_BUDGET: Duration = Duration::from_secs(20);
/// The longest time budget a request may ask for (as `EnginePlanner`'s cap).
const MAX_PLAN_BUDGET: Duration = Duration::from_secs(60);
/// Before planning (prices, loading the league data): rates and the data load have their
/// own timeouts, this is the hard stop if anything still hangs.
const PLAN_PREPARE_LIMIT: Duration = Duration::from_secs(45);
/// What a plan may take beyond its time budget (building the summaries, a solver step
/// that overruns) before it counts as stuck.
const PLAN_MARGIN: Duration = Duration::from_secs(3);
/// After Cancel or a timeout, how long the plan may still return what it priced so far.
const PLAN_GRACE: Duration = Duration::from_secs(2);

/// The hard wall-clock limits of one `craft_plan`.
fn plan_limits(request: &CraftRequest) -> ::crafting::bounded::Limits {
    let budget = request
        .time_budget_ms
        .map(Duration::from_millis)
        .unwrap_or(DEFAULT_PLAN_BUDGET)
        .min(MAX_PLAN_BUDGET);
    ::crafting::bounded::Limits {
        prepare: PLAN_PREPARE_LIMIT,
        work: budget + PLAN_MARGIN,
        grace: PLAN_GRACE,
        poll: Duration::from_millis(50),
    }
}

fn source_label(source: &CraftSource) -> String {
    match source {
        CraftSource::LastChecked => "the last checked item".into(),
        CraftSource::Slot { slot } => format!("slot {slot}"),
        CraftSource::Custom => "a custom item".into(),
    }
}

/// Plans `target` (the view's edited copy, else the source's own) with the poe2scout rates,
/// off the UI thread; stops the previous plan. Never a trade request. Always answers within
/// [`plan_limits`]: a plan, an error, or why it stopped (cancelled, out of time); Cancel
/// works while the data loads too. `budget_unit` is the currency `request.budget` was typed
/// in; it is converted once to poe2scout's base currency (the planner's unit) at the
/// current rates, and refused when that currency has no price. `None` = already in the
/// base currency.
#[tauri::command]
pub async fn craft_plan(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
    target: Option<CraftTarget>,
    request: Option<CraftRequest>,
    budget_unit: Option<String>,
) -> Result<CraftView, CraftFailure> {
    let state = state.inner().clone();
    let crafting = &state.crafting;
    let request = request.unwrap_or_default();
    // Typed numbers from the overlay: finite and in range, or the plan is refused before it
    // stops the running one (NaN or 1e309 never reach the planner).
    if let Err(message) = check_typed_numbers(&request, target.as_ref()) {
        return Err(CraftFailure::new(
            crafting.generation.load(Ordering::SeqCst),
            message,
        ));
    }
    let id = crafting.generation.fetch_add(1, Ordering::SeqCst) + 1;
    crafting.stop_running();
    let limits = plan_limits(&request);
    let watch = ::crafting::bounded::Watch::new(Arc::new(AtomicBool::new(false)));
    {
        // Registered under the lock `stop_running` takes, after checking this run is still
        // the latest: a newer request that already stopped "the running plan" can't miss
        // this one, and this one never overwrites the newer one's flag.
        let mut slot = lock(&crafting.cancel);
        if crafting.generation.load(Ordering::SeqCst) != id {
            return Err(CraftFailure::new(id, "replaced by a newer plan"));
        }
        *slot = Some(watch.cancel_flag());
        crafting.running.store(true, Ordering::SeqCst);
    }
    let label = source_label(&source);
    log::info!("craft plan {id} started for {label}");
    let started = Instant::now();

    let task = tauri::async_runtime::spawn({
        let (app, state, watch) = (app.clone(), state.clone(), watch.clone());
        async move {
            let _end = ::crafting::bounded::Finished(watch.clone());
            run_plan(
                &app,
                &state,
                id,
                source,
                target,
                request,
                budget_unit,
                &watch,
            )
            .await
        }
    });
    let ended = {
        let watch = watch.clone();
        tauri::async_runtime::spawn_blocking(move || watch.wait(&limits)).await
    };
    let result = match ended {
        Ok(::crafting::bounded::Ended::Finished) => match task.await {
            Ok(result) => result,
            Err(e) => Err(CraftFailure::new(
                id,
                format!("the craft plan stopped unexpectedly: {e}"),
            )),
        },
        Ok(::crafting::bounded::Ended::Cancelled) => {
            task.abort();
            Err(CraftFailure::new(id, "cancelled"))
        }
        Ok(::crafting::bounded::Ended::TimedOut { preparing }) => {
            task.abort();
            Err(CraftFailure::new(
                id,
                if preparing {
                    format!(
                        "the crafting data or the currency prices did not load within {} s: try again",
                        limits.prepare.as_secs()
                    )
                } else {
                    format!(
                        "the planner did not finish within {} s: try a simpler target or a shorter list of currencies",
                        limits.work.as_secs()
                    )
                },
            ))
        }
        Err(e) => {
            // The waiting thread itself failed: stop the run rather than leave it unwatched.
            watch.cancel_flag().store(true, Ordering::SeqCst);
            task.abort();
            Err(CraftFailure::new(
                id,
                format!("the craft plan stopped: {e}"),
            ))
        }
    };
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(view) => log::info!(
            "craft plan {id} for {label} finished in {ms} ms: {} plans{}, data {:?}",
            view.plans.options.len(),
            if view.plans.timed_out {
                " (stopped early)"
            } else {
                ""
            },
            view.data_origin
        ),
        Err(f) => log::info!(
            "craft plan {id} for {label} ended in {ms} ms: {}",
            f.message
        ),
    }

    // Only the latest request reports; an older one was cancelled or overtaken.
    if crafting.generation.load(Ordering::SeqCst) == id {
        crafting.running.store(false, Ordering::SeqCst);
        let event = match &result {
            Ok(view) => {
                *lock(&crafting.last) = Some(view.clone());
                CraftEvent::Done {
                    view: Box::new(view.clone()),
                }
            }
            Err(failure) => CraftEvent::Failed {
                failure: failure.clone(),
            },
        };
        if let Err(e) = app.emit(PLAN_EVENT, event) {
            log::warn!("could not send the craft plan event: {e}");
        }
    }
    result
}

/// Why a target can't be planned on fallback data: with the bundled synthetic league (no
/// published data for the league yet) most bases and stats are simply not in it.
fn no_data_failure(id: u64, error: CraftError, origin: &DataOrigin) -> CraftFailure {
    match (origin, &error) {
        (
            DataOrigin::Bundled { reason },
            CraftError::UnknownBase
            | CraftError::Unreachable
            | CraftError::Infeasible(_)
            | CraftError::Unsupported(_),
        ) => CraftFailure {
            id,
            message_text: None,
            message: format!(
                "no crafting data for this league yet ({reason}); the test data bundled with exiled only covers a few made-up bases ({error})"
            ),
            error: Some(CraftError::NoData),
        },
        _ => CraftFailure::craft(id, error),
    }
}

/// No poe2scout snapshot to price the plan with.
const RATES_UNAVAILABLE: &str =
    "currency prices are unavailable (poe2scout): try again in a minute";

/// The numbers the Craft view lets the player type: budget and fractured base price from 0 to
/// [`crate::upgrades::BUDGET_MAX`], item level from 1 to 100.
fn check_typed_numbers(request: &CraftRequest, target: Option<&CraftTarget>) -> Result<(), String> {
    crate::upgrades::check_budget(request.budget)?;
    crate::upgrades::check_budget(request.fractured_base_price).map_err(|_| {
        "The fractured base price must be a number from 0 to 10,000,000".to_string()
    })?;
    if target
        .and_then(|t| t.min_item_level)
        .is_some_and(|l| !(1..=100).contains(&l))
    {
        return Err("The item level must be from 1 to 100".into());
    }
    Ok(())
}

/// Converts `request.budget`, typed in `unit`, to `rates`' base currency (the planner's
/// unit). `None` = already in the base currency. Refused when the unit has no price.
fn budget_in_base(
    request: &mut CraftRequest,
    unit: Option<&str>,
    rates: &pricing::Snapshot,
) -> Result<(), String> {
    if let (Some(budget), Some(unit)) = (request.budget, unit) {
        request.budget = Some(
            rates
                .budget_to_base(budget, unit)
                .map_err(|e| e.to_string())?,
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_plan(
    app: &AppHandle,
    state: &Arc<State>,
    id: u64,
    source: CraftSource,
    target: Option<CraftTarget>,
    mut request: CraftRequest,
    budget_unit: Option<String>,
    watch: &::crafting::bounded::Watch,
) -> Result<CraftView, CraftFailure> {
    let fail = |m: String| CraftFailure::new(id, m);
    // One read of the last check for the whole run: target, base price and buy price all
    // come from the same item, and a newer check makes the result stale.
    let checked = match source {
        CraftSource::LastChecked => state.last_checked(),
        CraftSource::Slot { .. } | CraftSource::Custom => None,
    };
    let (own, name) = if matches!(source, CraftSource::Custom) {
        // The player's own item: the whole target comes from the view.
        let own = target
            .clone()
            .ok_or_else(|| CraftFailure::new(id, "a custom item needs a target"))?;
        let name = own.base_type.clone().unwrap_or_default();
        (own, name)
    } else {
        let start = start(state, &source, checked.as_ref())
            .await
            .map_err(fail)?;
        let Some(own) = start.target.clone() else {
            return Err(CraftFailure::new(
                id,
                start.reason.unwrap_or_else(|| "not craftable".into()),
            ));
        };
        (own, start.name)
    };
    // The view edits stats, tiers and item level; base and slot stay the source's.
    let target = match target {
        Some(t) if matches!(source, CraftSource::Custom) => t,
        Some(t) => CraftTarget {
            slot: own.slot.clone(),
            item_class: own.item_class.clone(),
            base_type: own.base_type.clone(),
            notes: own.notes.clone(),
            effects: own.effects.clone(),
            ..t
        },
        None => own,
    };
    let rates = state
        .pricer
        .rates_snapshot()
        .await
        .ok_or_else(|| CraftFailure::new(id, RATES_UNAVAILABLE))?;
    // Inside the run (Cancel and the wall-clock limit apply), with the snapshot the
    // planner prices with: the budget and the costs are in the same unit at the same rates.
    budget_in_base(&mut request, budget_unit.as_deref(), &rates).map_err(fail)?;
    let loaded = planner(app, state, rates.league()).await.map_err(fail)?;
    let planner = loaded.planner.clone();
    if matches!(source, CraftSource::Custom) && !planner.validate_custom(&target).is_empty() {
        // The Craft tab checks this too; a target sent any other way still has to hold.
        return Err(CraftFailure::new(
            id,
            "the custom item can't be crafted as it is: change it and plan again",
        ));
    }
    if watch.cancelled() {
        return Err(CraftFailure::new(id, "cancelled"));
    }
    request.cancel = Some(watch.cancel_flag());
    let base_price = match &source {
        // A normal checked item is the base itself: its price is the base's.
        CraftSource::LastChecked => checked
            .as_ref()
            .filter(|c| c.item.rarity == item_parser::Rarity::Normal)
            .and_then(|c| c.price(Some(rates.as_ref())))
            .and_then(|p| p.base_value),
        CraftSource::Slot { .. } | CraftSource::Custom => None,
    };
    let plan_rates = rates.clone();
    watch.start_work();
    let plans = tauri::async_runtime::spawn_blocking(move || {
        planner.plans(&target, plan_rates.as_ref(), base_price, &request)
    })
    .await
    .map_err(|e| CraftFailure::new(id, format!("the craft plan stopped unexpectedly: {e}")))?
    .map_err(|e| no_data_failure(id, e, &loaded.origin))?;
    if checked.as_ref().is_some_and(|c| c.id != state.check_id()) {
        return Err(CraftFailure::new(id, CHECK_CHANGED));
    }
    Ok(CraftView {
        id,
        name,
        buy: buy_options(state, &source, checked.as_ref(), Some(rates.as_ref())),
        divine_price: rates.divine_price(),
        league: rates.league().to_string(),
        data_origin: loaded.origin,
        source,
        plans,
    })
}

/// Stops the running plan (Cancel); it returns what it priced so far.
#[tauri::command]
pub fn cancel_craft_plan(state: tauri::State<'_, Arc<State>>) {
    state.crafting.stop_running();
}

/// Whether a plan runs and the last one, for a view opened in the middle of it.
#[tauri::command]
pub fn get_craft_state(state: tauri::State<'_, Arc<State>>) -> CraftState {
    CraftState {
        running: state.crafting.running.load(Ordering::SeqCst),
        last: lock(&state.crafting.last).clone(),
    }
}

/// The currencies the crafting data uses, with their poe2scout price, for "what I own".
/// Loads the data the first time; no trade request.
#[tauri::command]
pub async fn craft_currencies(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<CurrencyOption>, String> {
    let state = state.inner().clone();
    let rates = state.pricer.rates_snapshot().await;
    let league = rates
        .as_ref()
        .map(|r| r.league().to_string())
        .unwrap_or_default();
    let loaded = planner(&app, &state, &league).await?;
    let names: BTreeSet<String> = loaded
        .planner
        .engine()
        .methods()
        .iter()
        .flat_map(|m| m.cost_items())
        .map(|c| c.item)
        .collect();
    Ok(names
        .into_iter()
        .map(|name| CurrencyOption {
            base_value: rates.as_ref().and_then(|r| {
                ::crafting::Prices::price(&::crafting::RatesPrices(r.as_ref()), &name)
            }),
            name,
        })
        .collect())
}

/// The classes and base types of the crafting data, for the custom item builder.
#[tauri::command]
pub async fn craft_catalog(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<::crafting::custom::Catalog, CustomError> {
    let state = state.inner().clone();
    let loaded = loaded_for_catalog(&app, &state).await?;
    Ok(loaded.planner.catalog())
}

/// The mods `base` can roll at `item_level`, for the custom item builder.
#[tauri::command]
pub async fn craft_mod_pool(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    base: String,
    item_level: u32,
    effects: Option<Vec<::domain::ItemEffect>>,
) -> Result<Vec<::crafting::custom::PoolMod>, CustomError> {
    if base.len() > ::crafting::custom::MAX_TEXT {
        return Err(CustomError::new("the custom item is too large to check"));
    }
    let state = state.inner().clone();
    let loaded = loaded_for_catalog(&app, &state).await?;
    loaded
        .planner
        .mod_pool(
            &base,
            item_level.clamp(1, ::crafting::custom::MAX_ITEM_LEVEL),
            &effects.unwrap_or_default(),
        )
        .ok_or_else(|| CustomError::new(format!("no crafting data for the base {base}")))
}

/// The presets of broadened targets ("any elemental resistance") on `base` at `item_level`,
/// each with the pool lines it includes, derived from the crafting data's mod tags.
#[tauri::command]
pub async fn craft_presets(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    base: String,
    item_level: u32,
    effects: Option<Vec<::domain::ItemEffect>>,
) -> Result<Vec<::crafting::presets::Preset>, CustomError> {
    if base.len() > ::crafting::custom::MAX_TEXT {
        return Err(CustomError::new("the base is too long to look up"));
    }
    let state = state.inner().clone();
    let loaded = loaded_for_catalog(&app, &state).await?;
    loaded
        .planner
        .presets(
            &base,
            item_level.clamp(1, ::crafting::custom::MAX_ITEM_LEVEL),
            &effects.unwrap_or_default(),
        )
        .ok_or_else(|| CustomError::new(format!("no crafting data for the base {base}")))
}

/// What is wrong with a custom target (empty = it can be planned).
#[tauri::command]
pub async fn craft_validate_custom(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    target: CraftTarget,
) -> Result<Vec<::crafting::custom::CustomIssue>, CustomError> {
    let state = state.inner().clone();
    let loaded = loaded_for_catalog(&app, &state).await?;
    Ok(loaded.planner.validate_custom(&target))
}

/// The league data for the catalog commands: the poe2scout league when known, else the
/// cached planner's.
async fn loaded_for_catalog(app: &AppHandle, state: &Arc<State>) -> Result<Loaded, CustomError> {
    let rates = state.pricer.rates_snapshot().await;
    let league = rates
        .as_ref()
        .map(|r| r.league().to_string())
        .unwrap_or_default();
    planner(app, state, &league).await.map_err(CustomError::new)
}

/// "Search buy price": one trade search + one fetch for the source's item, on the player's
/// click only (ADR 0005), through the rate limiter; only with trade pricing on. The result
/// joins the buy prices of this source. With an edited `target` that has broadened groups
/// (change `craft-flexible-targets`) the search is for that target instead: its stats plus
/// each group as a trade `count` group, so the listings match what the craft would accept.
#[tauri::command]
pub async fn craft_buy_price(
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
    target: Option<CraftTarget>,
) -> Result<Price, SearchError> {
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    // The checked item is read once: a search result never lands on a newer check.
    let checked = match &source {
        CraftSource::LastChecked => state.last_checked(),
        CraftSource::Slot { .. } | CraftSource::Custom => None,
    };
    // The webview sends the target: bounded before it becomes a search.
    let broadened = target.filter(|t| !t.groups.is_empty());
    if broadened.as_ref().is_some_and(|t| {
        t.groups.len() > ::crafting::custom::MAX_STATS
            || t.stats.len() > ::crafting::custom::MAX_STATS
            || t.groups
                .iter()
                .any(|g| g.members.len() > ::crafting::custom::MAX_MEMBERS)
    }) {
        return Err(SearchError::new("the target is too large to search for"));
    }
    let item = match &source {
        CraftSource::LastChecked => checked.as_ref().map(|c| c.item.clone()),
        CraftSource::Slot { slot } => slot_item(&state, slot).await.map_err(SearchError::new)?.2,
        CraftSource::Custom => None,
    };
    if broadened.is_none() {
        let item = item
            .as_ref()
            .ok_or_else(|| SearchError::new("no item to search for"))?;
        if item.rarity == item_parser::Rarity::Unique {
            return Err(SearchError::new("uniques are priced by the price check"));
        }
    }
    if state.crafting.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.crafting.search_busy);
    let options = crate::rare_options(&settings);
    let quote = match (&broadened, &item) {
        (Some(target), _) => state.pricer.price_craft_target(target, options).await,
        (None, Some(item)) => state.pricer.price_rare(item, options).await,
        (None, None) => return Err(SearchError::new("no item to search for")),
    }
    .map_err(|e| {
        log::warn!("craft buy price search failed: {e}");
        SearchError::from(e)
    })?;
    let rates = state.pricer.rates_snapshot().await;
    let price = quote.to_price(rates.as_ref().map(|r| r.as_ref() as &dyn Rates));
    // Checked under the lock `on_check` clears: either the check is still current and the
    // result is kept, or a newer check already happened (or will clear it right after).
    let mut searched = lock(&state.crafting.searched);
    if checked.as_ref().is_some_and(|c| c.id != state.check_id()) {
        return Err(SearchError::new(CHECK_CHANGED));
    }
    searched.retain(|(s, _)| *s != source);
    searched.push((source, price.clone()));
    Ok(price)
}

/// "See listings" (Buy vs craft): the listings of the trade search for the source's item,
/// the same search as "Search buy price", on the player's click only (ADR 0005), ten at a
/// time through the rate limiter; only with trade pricing on.
#[tauri::command]
pub async fn craft_listings(
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
) -> Result<pricing::ListingsPage, SearchError> {
    let state = state.inner().clone();
    if !state.settings().trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    let item = match &source {
        CraftSource::LastChecked => state.last_check(),
        CraftSource::Slot { slot } => slot_item(&state, slot).await.map_err(SearchError::new)?.2,
        CraftSource::Custom => None,
    }
    .ok_or_else(|| SearchError::new("no item to search for"))?;
    crate::listings_page(&state, Some(&item), None).await
}

/// "Search fractured base price": one trade search + one fetch for a base with the
/// source item's fractured mod (base type, the mod in the fractured group, at least the
/// item's level, not corrupted), on the player's click only (ADR 0005), through the rate
/// limiter; only with trade pricing on. The view plans again with it as the fractured base
/// price.
#[tauri::command]
pub async fn craft_fractured_base_price(
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
) -> Result<Price, SearchError> {
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    let checked = match &source {
        CraftSource::LastChecked => state.last_checked(),
        CraftSource::Slot { .. } | CraftSource::Custom => None,
    };
    let item = match &source {
        CraftSource::LastChecked => checked.as_ref().map(|c| c.item.clone()),
        CraftSource::Slot { slot } => slot_item(&state, slot).await.map_err(SearchError::new)?.2,
        CraftSource::Custom => None,
    }
    .ok_or_else(|| SearchError::new("no item to search for"))?;
    if !item.modifiers.iter().any(|m| m.fractured) {
        return Err(SearchError::new("the item has no fractured mod"));
    }
    if state.crafting.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.crafting.search_busy);
    let quote = state
        .pricer
        .price_fractured_base(&item, crate::rare_options(&settings))
        .await
        .map_err(|e| {
            log::warn!("fractured base price search failed: {e}");
            SearchError::from(e)
        })?;
    if checked.as_ref().is_some_and(|c| c.id != state.check_id()) {
        return Err(SearchError::new(CHECK_CHANGED));
    }
    let rates = state.pricer.rates_snapshot().await;
    Ok(quote.to_price(rates.as_ref().map(|r| r.as_ref() as &dyn Rates)))
}

/// Time budget of the agent's `craft_plan`: shorter than the Craft view's, so a chat turn
/// doesn't wait long (the plan says when it stopped early).
const AGENT_PLAN_BUDGET: Duration = Duration::from_secs(8);

/// The agent's `craft_plan` tool for a build slot (`domain::ToolCall::CraftPlan`): the same
/// planner as the Craft view, with [`AGENT_PLAN_BUDGET`], inside the same hard bounds as a
/// Craft view plan (`crafting::bounded`): the data and rates load within
/// [`PLAN_PREPARE_LIMIT`], the plan within its budget plus [`PLAN_MARGIN`], and past that the
/// cancel flag stops it. poe2scout only.
pub async fn craft_plan_for_agent(
    app: &AppHandle,
    state: &Arc<State>,
    slot: String,
) -> Result<domain::ToolOutput, domain::ToolError> {
    let failed = |message: String| domain::ToolError::Failed { message };
    let watch = ::crafting::bounded::Watch::new(Arc::new(AtomicBool::new(false)));
    let limits = ::crafting::bounded::Limits {
        prepare: PLAN_PREPARE_LIMIT,
        work: AGENT_PLAN_BUDGET + PLAN_MARGIN,
        grace: PLAN_GRACE,
        poll: Duration::from_millis(50),
    };
    let task = tauri::async_runtime::spawn({
        let (app, state, watch) = (app.clone(), state.clone(), watch.clone());
        async move {
            let _end = ::crafting::bounded::Finished(watch.clone());
            let failed = |message: String| domain::ToolError::Failed { message };
            let build = state
                .builds
                .active()
                .await
                .map_err(failed)?
                .ok_or(domain::ToolError::NoBuild)?;
            let rates = state
                .pricer
                .rates_snapshot()
                .await
                .ok_or_else(|| failed("currency prices are unavailable (poe2scout)".into()))?;
            let planner = planner(&app, &state, rates.league())
                .await
                .map_err(failed)?
                .planner;
            let profile = build.profile();
            let request = CraftRequest {
                top: 1,
                time_budget_ms: Some(AGENT_PLAN_BUDGET.as_millis() as u64),
                cancel: Some(watch.cancel_flag()),
                ..CraftRequest::default()
            };
            watch.start_work();
            tauri::async_runtime::spawn_blocking(move || {
                ::crafting::craft_plan_tool(
                    planner.as_ref(),
                    Some(&profile),
                    &slot,
                    rates.as_ref(),
                    &request,
                )
            })
            .await
            .map_err(|e| failed(format!("the craft plan stopped: {e}")))?
        }
    });
    let ended = {
        let watch = watch.clone();
        tauri::async_runtime::spawn_blocking(move || watch.wait(&limits)).await
    };
    match ended {
        Ok(::crafting::bounded::Ended::Finished) => task
            .await
            .map_err(|e| failed(format!("the craft plan stopped: {e}")))?,
        Ok(::crafting::bounded::Ended::TimedOut { preparing: true }) => {
            task.abort();
            Err(failed(format!(
                "the crafting data or the currency prices did not load within {} s",
                limits.prepare.as_secs()
            )))
        }
        Ok(_) => {
            task.abort();
            Err(failed(format!(
                "the craft plan did not finish within {} s",
                limits.work.as_secs()
            )))
        }
        Err(e) => {
            task.abort();
            Err(failed(format!("the craft plan stopped: {e}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct IndexOnly(&'static str);

    impl Fetch for IndexOnly {
        fn get(&self, _: &str, _: u64) -> Result<Vec<u8>, String> {
            Ok(self.0.as_bytes().to_vec())
        }
    }

    #[test]
    fn a_league_missing_from_the_index_never_gets_another_leagues_data() {
        let index = r#"{"format":1,"leagues":[{"id":"forbidden-rites","league":"Forbidden Rites","game_version":"0.4","path":"p","sha256":"x","size":1}]}"#;
        let dir = std::env::temp_dir().join("exiled-league-test-none");
        let fetch = IndexOnly(index);
        assert_eq!(
            league_id(&fetch, &dir, "Forbidden Rites").as_deref(),
            Some("forbidden-rites")
        );
        assert_eq!(league_id(&fetch, &dir, "Runes of Aldur"), None);
    }

    #[test]
    fn typed_numbers_out_of_range_are_refused() {
        let ok = CraftRequest {
            budget: Some(12.5),
            fractured_base_price: Some(0.0),
            ..CraftRequest::default()
        };
        assert!(check_typed_numbers(&ok, None).is_ok());
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 2e7] {
            let budget = CraftRequest {
                budget: Some(bad),
                ..CraftRequest::default()
            };
            assert!(check_typed_numbers(&budget, None).is_err(), "budget {bad}");
            let price = CraftRequest {
                fractured_base_price: Some(bad),
                ..CraftRequest::default()
            };
            assert!(check_typed_numbers(&price, None).is_err(), "price {bad}");
        }
    }

    #[test]
    fn the_budget_is_converted_to_the_planner_unit_or_refused() {
        let rates = pricing::Snapshot::with_currency_prices(
            "Standard",
            "Exalted Orb",
            Some(200.0),
            [("Chaos Orb".to_string(), 8.0)],
        );
        let mut request = CraftRequest {
            budget: Some(25.0),
            ..CraftRequest::default()
        };
        budget_in_base(&mut request, Some("Chaos Orb"), &rates).unwrap();
        assert_eq!(request.budget, Some(200.0));
        budget_in_base(&mut request, None, &rates).unwrap();
        assert_eq!(request.budget, Some(200.0), "no unit: already base");
        let mut divines = CraftRequest {
            budget: Some(1.5),
            ..CraftRequest::default()
        };
        budget_in_base(&mut divines, Some("Divine Orb"), &rates).unwrap();
        assert_eq!(divines.budget, Some(300.0));
        let mut unknown = CraftRequest {
            budget: Some(1.0),
            ..CraftRequest::default()
        };
        let err = budget_in_base(&mut unknown, Some("Odd Orb"), &rates).unwrap_err();
        assert!(err.contains("Odd Orb"), "{err}");
    }

    fn loaded(league: &str, origin: DataOrigin) -> Loaded {
        let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../data")).join(BUNDLED_ID);
        let data = ::crafting::League::load(&dir).expect("bundled league");
        let planner = Arc::new(::crafting::EnginePlanner::from_league(&data).expect("engine"));
        Loaded {
            planner: planner.clone(),
            base: planner,
            origin,
            at: Instant::now(),
            league: league.into(),
            weights: WeightsStamp::default(),
        }
    }

    /// The Craft view hung forever: the second plan found the planner cached and re-locked
    /// `planner` in `reweigh` while the `if let` scrutinee still held it.
    #[test]
    fn a_cached_planner_is_handed_out_with_the_lock_released() {
        let crafting = Crafting::default();
        *lock(&crafting.planner) = Some(loaded("Standard", DataOrigin::Current));
        if let Some(l) = crafting.cached("Standard") {
            assert!(
                crafting.planner.try_lock().is_ok(),
                "the planner lock is free inside the caller's block"
            );
            assert_eq!(l.league, "Standard");
        } else {
            panic!("a fresh planner is reused");
        }
    }

    #[test]
    fn only_a_fresh_planner_of_the_league_is_reused() {
        let crafting = Crafting::default();
        assert!(crafting.cached("Standard").is_none());
        *lock(&crafting.planner) = Some(loaded("Standard", DataOrigin::Current));
        assert!(
            crafting.cached("").is_some(),
            "no league yet takes what is loaded"
        );
        assert!(crafting.cached("Hardcore").is_none());
        let mut old = loaded(
            "Standard",
            DataOrigin::Bundled {
                reason: "offline".into(),
            },
        );
        old.at = Instant::now() - RETRY_FALLBACK - Duration::from_secs(1);
        *lock(&crafting.planner) = Some(old);
        assert!(
            crafting.cached("Standard").is_none(),
            "fallback data is retried"
        );
    }

    #[test]
    fn plans_on_the_bundled_league_say_there_is_no_data() {
        let bundled = DataOrigin::Bundled {
            reason: "no published crafting data could be reached".into(),
        };
        let f = no_data_failure(7, CraftError::UnknownBase, &bundled);
        assert_eq!(f.error, Some(CraftError::NoData));
        assert!(f.message.contains("no crafting data for this league yet"));
        let real = no_data_failure(7, CraftError::UnknownBase, &DataOrigin::Current);
        assert_eq!(real.error, Some(CraftError::UnknownBase));
    }

    #[test]
    fn every_plan_has_a_hard_limit() {
        let default = plan_limits(&CraftRequest::default());
        assert_eq!(default.work, DEFAULT_PLAN_BUDGET + PLAN_MARGIN);
        let huge = plan_limits(&CraftRequest {
            time_budget_ms: Some(u64::MAX / 2),
            ..CraftRequest::default()
        });
        assert_eq!(huge.work, MAX_PLAN_BUDGET + PLAN_MARGIN);
        assert!(huge.max_wait() < Duration::from_secs(120));
    }
}
