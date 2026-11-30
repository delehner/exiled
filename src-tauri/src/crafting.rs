//! Craft view and "buy vs craft" (issue #67; `docs/architecture.md`, 3.1 and 3.2).
//!
//! - The league's crafting data comes from `data/<league>/` (bundled as a resource;
//!   rules live in data, never in code), loaded once off the UI thread into a
//!   `crafting::EnginePlanner`.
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
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use domain::{
    CraftError, CraftPlanner, CraftPlans, CraftRequest, CraftTarget, Price, PriceOrigin, Rates,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::{BusyGuard, SearchError, State, TRADE_DISABLED};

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
}

/// Crafting state of the shell.
#[derive(Default)]
pub struct Crafting {
    planner: Mutex<Option<Arc<::crafting::EnginePlanner>>>,
    /// Serializes the first load (2 MB of JSON) so two views don't load it twice.
    loading: tauri::async_runtime::Mutex<()>,
    /// Id of the latest plan request; older runs are stale.
    generation: AtomicU64,
    /// Cancel flag of the running plan.
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    running: AtomicBool,
    /// The last plan (any source), for a view that opens in the middle of a run.
    last: Mutex<Option<CraftView>>,
    /// Price of the last checked item (from its price check), in memory only.
    checked_price: Mutex<Option<Price>>,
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
}

/// Why no plan came out: a `CraftError` from the planner, or a message (no rates, no
/// build...).
#[derive(Debug, Clone, Serialize)]
pub struct CraftFailure {
    pub id: u64,
    pub error: Option<CraftError>,
    pub message: String,
}

impl CraftFailure {
    fn new(id: u64, message: impl Into<String>) -> Self {
        Self {
            id,
            error: None,
            message: message.into(),
        }
    }

    fn craft(id: u64, error: CraftError) -> Self {
        Self {
            id,
            message: error.to_string(),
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
    /// The checked item changed: its old price and searches no longer apply.
    pub fn on_check(&self, price: Option<Price>) {
        *lock(&self.checked_price) = price;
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

    fn stop_running(&self) {
        if let Some(flag) = lock(&self.cancel).take() {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

/// Where the league folders are: the bundled `data/` resource, or the repository's in a
/// debug build run from the source tree.
fn data_roots(app: &AppHandle) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        roots.push(dir.join("data"));
    }
    if cfg!(debug_assertions) {
        roots.push(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../data"
        )));
    }
    roots
}

/// The league folder for `league` (case-insensitive match on the manifest), else the last
/// one (newest by name).
fn pick_league(roots: &[PathBuf], league: &str) -> Result<::crafting::League, String> {
    let folders: Vec<PathBuf> = roots
        .iter()
        .find_map(|r| {
            ::crafting::League::folders(r)
                .ok()
                .filter(|f| !f.is_empty())
        })
        .ok_or_else(|| "no crafting data was found in the app's data folder".to_string())?;
    let mut fallback = None;
    for folder in &folders {
        match ::crafting::League::load(folder) {
            Ok(l) if l.manifest.league.eq_ignore_ascii_case(league) => return Ok(l),
            Ok(l) => fallback = Some(l),
            Err(e) => log::warn!("crafting data in {} is invalid: {e}", folder.display()),
        }
    }
    fallback.ok_or_else(|| "the crafting data could not be read".to_string())
}

/// The planner, loading the league data the first time (off the UI thread).
async fn planner(
    app: &AppHandle,
    state: &State,
    league: &str,
) -> Result<Arc<::crafting::EnginePlanner>, String> {
    if let Some(p) = lock(&state.crafting.planner).clone() {
        return Ok(p);
    }
    let _guard = state.crafting.loading.lock().await;
    if let Some(p) = lock(&state.crafting.planner).clone() {
        return Ok(p);
    }
    let roots = data_roots(app);
    let league = league.to_string();
    let planner = tauri::async_runtime::spawn_blocking(move || {
        let data = pick_league(&roots, &league)?;
        ::crafting::EnginePlanner::from_league(&data)
            .map_err(|e| format!("the crafting data could not be used: {e}"))
    })
    .await
    .map_err(|e| format!("loading the crafting data failed: {e}"))??;
    log::info!("crafting data loaded: {}", planner.data_version());
    let planner = Arc::new(planner);
    *lock(&state.crafting.planner) = Some(planner.clone());
    Ok(planner)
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

fn checked_item(state: &State) -> Option<item_parser::Item> {
    state.last_check()
}

fn item_name(item: &item_parser::Item) -> String {
    item.name.clone().unwrap_or_else(|| item.base_type.clone())
}

/// The craft target of a source, before the player edits it.
async fn start(state: &State, source: &CraftSource) -> Result<CraftStart, String> {
    match source {
        CraftSource::LastChecked => {
            let item = checked_item(state).ok_or_else(|| "no item checked yet".to_string())?;
            let target = CraftTarget::from_item(&item);
            Ok(CraftStart {
                source: source.clone(),
                name: item_name(&item),
                reason: target
                    .is_none()
                    .then(|| "uniques and non-equipment items are bought, never crafted".into()),
                target,
            })
        }
        CraftSource::Slot { slot } => {
            let (name, target, _) = slot_item(state, slot).await?;
            let craft = CraftTarget::from_slot(&target);
            Ok(CraftStart {
                source: source.clone(),
                name,
                reason: craft
                    .is_none()
                    .then(|| "a unique is bought, never crafted".into()),
                target: craft,
            })
        }
    }
}

/// Buy prices for a source: build price tiers or the checked item's price, plus a trade
/// search the player clicked. All from memory.
fn buy_options(state: &State, source: &CraftSource) -> Vec<BuyOption> {
    let mut out = Vec::new();
    match source {
        CraftSource::LastChecked => {
            if let Some(p) = lock(&state.crafting.checked_price).clone() {
                out.push(BuyOption {
                    label: "Checked item".into(),
                    base_value: p.base_value,
                    origin: Some(p.origin),
                    price: Some(p),
                });
            }
        }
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
    start(&state, &source).await
}

/// Plans `target` (the view's edited copy, else the source's own) with the poe2scout rates,
/// off the UI thread; stops the previous plan. Never a trade request.
#[tauri::command]
pub async fn craft_plan(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
    target: Option<CraftTarget>,
    request: Option<CraftRequest>,
) -> Result<CraftView, CraftFailure> {
    let state = state.inner().clone();
    let crafting = &state.crafting;
    let id = crafting.generation.fetch_add(1, Ordering::SeqCst) + 1;
    crafting.stop_running();
    let result = run_plan(
        &app,
        &state,
        id,
        source,
        target,
        request.unwrap_or_default(),
    )
    .await;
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

async fn run_plan(
    app: &AppHandle,
    state: &Arc<State>,
    id: u64,
    source: CraftSource,
    target: Option<CraftTarget>,
    mut request: CraftRequest,
) -> Result<CraftView, CraftFailure> {
    let fail = |m: String| CraftFailure::new(id, m);
    let start = start(state, &source).await.map_err(fail)?;
    let Some(own) = start.target.clone() else {
        return Err(CraftFailure::new(
            id,
            start.reason.unwrap_or_else(|| "not craftable".into()),
        ));
    };
    // The view edits stats, tiers and item level; base and slot stay the source's.
    let target = match target {
        Some(t) => CraftTarget {
            slot: own.slot.clone(),
            item_class: own.item_class.clone(),
            base_type: own.base_type.clone(),
            ..t
        },
        None => own,
    };
    let rates = state.pricer.rates_snapshot().await.ok_or_else(|| {
        CraftFailure::new(
            id,
            "currency prices are unavailable (poe2scout): try again in a minute",
        )
    })?;
    let planner = planner(app, state, rates.league()).await.map_err(fail)?;

    let cancel = Arc::new(AtomicBool::new(false));
    *lock(&state.crafting.cancel) = Some(cancel.clone());
    state.crafting.running.store(true, Ordering::SeqCst);
    request.cancel = Some(cancel);
    let base_price = match &source {
        // A normal checked item is the base itself: its price is the base's.
        CraftSource::LastChecked => checked_item(state)
            .filter(|i| i.rarity == item_parser::Rarity::Normal)
            .and_then(|_| lock(&state.crafting.checked_price).clone())
            .and_then(|p| p.base_value),
        CraftSource::Slot { .. } => None,
    };
    let plan_rates = rates.clone();
    let plans = tauri::async_runtime::spawn_blocking(move || {
        planner.plans(&target, plan_rates.as_ref(), base_price, &request)
    })
    .await
    .map_err(|e| CraftFailure::new(id, format!("the craft plan stopped: {e}")))?
    .map_err(|e| CraftFailure::craft(id, e))?;
    Ok(CraftView {
        id,
        name: start.name,
        buy: buy_options(state, &source),
        divine_price: rates.divine_price(),
        league: rates.league().to_string(),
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
    let planner = planner(&app, &state, &league).await?;
    let names: BTreeSet<String> = planner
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

/// "Search buy price": one trade search + one fetch for the source's item, on the player's
/// click only (ADR 0005), through the rate limiter; only with trade pricing on. The result
/// joins the buy prices of this source.
#[tauri::command]
pub async fn craft_buy_price(
    state: tauri::State<'_, Arc<State>>,
    source: CraftSource,
) -> Result<Price, SearchError> {
    let state = state.inner().clone();
    let settings = state.settings();
    if !settings.trade_enabled {
        return Err(SearchError::new(TRADE_DISABLED));
    }
    let item = match &source {
        CraftSource::LastChecked => checked_item(&state),
        CraftSource::Slot { slot } => slot_item(&state, slot).await.map_err(SearchError::new)?.2,
    }
    .ok_or_else(|| SearchError::new("no item to search for"))?;
    if item.rarity == item_parser::Rarity::Unique {
        return Err(SearchError::new("uniques are priced by the price check"));
    }
    if state.crafting.search_busy.swap(true, Ordering::SeqCst) {
        return Err(SearchError::new("A search is already running"));
    }
    let _busy = BusyGuard(&state.crafting.search_busy);
    let quote = state
        .pricer
        .price_rare(&item, crate::rare_options(&settings))
        .await
        .map_err(|e| {
            log::warn!("craft buy price search failed: {e}");
            SearchError::from(e)
        })?;
    let rates = state.pricer.rates_snapshot().await;
    let price = quote.to_price(rates.as_ref().map(|r| r.as_ref() as &dyn Rates));
    let mut searched = lock(&state.crafting.searched);
    searched.retain(|(s, _)| *s != source);
    searched.push((source, price.clone()));
    Ok(price)
}

/// The price of a checked item as a domain [`Price`], kept for "buy vs craft".
pub async fn remember_check(state: &State, quote: Option<&pricing::Quote>) {
    let price = match quote {
        Some(q) => {
            let rates = state.pricer.rates_snapshot().await;
            Some(q.to_price(rates.as_ref().map(|r| r.as_ref() as &dyn Rates)))
        }
        None => None,
    };
    state.crafting.on_check(price);
}

/// The agent's `craft_plan` tool for a build slot (`domain::ToolCall::CraftPlan`): the same
/// planner as the Craft view, with its default request. poe2scout only.
#[allow(dead_code)] // Called by the agent's `ToolBackend` (#66).
pub async fn craft_plan_for_agent(
    app: &AppHandle,
    state: &Arc<State>,
    slot: String,
) -> Result<domain::ToolOutput, domain::ToolError> {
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
    let planner = planner(app, state, rates.league()).await.map_err(failed)?;
    let profile = build.profile();
    tauri::async_runtime::spawn_blocking(move || {
        ::crafting::craft_plan_tool(planner.as_ref(), Some(&profile), &slot, rates.as_ref())
    })
    .await
    .map_err(|e| failed(format!("the craft plan stopped: {e}")))?
}
