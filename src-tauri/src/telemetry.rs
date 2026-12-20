//! Opt-in telemetry (issue #68, change `usage-telemetry`): consent commands, the local
//! files, and the background thread that sends batches (crafting records, usage and
//! gameplay events) and downloads the league's aggregates.
//!
//! Policy (CLAUDE.md; `docs/architecture.md`, section 9; `docs/telemetry.md`):
//! - Off by default. Only `accept_telemetry_terms` turns it on, for the terms version the
//!   UI showed; `set_settings` can never change the consent. Turning it off stops sending
//!   at once and drops what was not sent yet; turning it back on shows the terms again.
//! - Consent is per data type (crafting, app usage, gameplay from `Client.txt`); an event is
//!   queued only with its own type's toggle on, and nothing at all is kept before consent.
//!   Events are enums and numbers (`domain::telemetry::events`); the UI may only send usage
//!   ones, through [`telemetry_event`]; gameplay comes from the game log reader here.
//! - Collection rides on the price check ([`Telemetry::on_check`], called with the item
//!   the hotkey already parsed): no clipboard read, game input or trade request of its
//!   own. Records hold parsed fields only (`telemetry::record`).
//! - Without telemetry only local data is used: the counts learned from the player's own
//!   checks (`telemetry-local.json`, never sent) or uniform weights. The server aggregates
//!   are downloaded and used only while telemetry is on.
//! - Sending never blocks the overlay: a dedicated thread, short HTTP timeouts, batches
//!   put back and retried later with a growing wait when the backend can't be reached.
//! - Logs never hold the installation id or a record.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ::telemetry::queue::{SEND_AFTER, SEND_AT};
use ::telemetry::{
    Backoff, Characters, Client, Collector, EventQueue, Fetched, LocalStore, Observed, Queue,
    SendError, WeightsFile,
};
use domain::telemetry::events::{
    AppView, CraftMethod, CraftResult, ItemCategory, OsFamily, TelemetryEvent,
};
use domain::telemetry::{OFFERED_DATA_TYPES, TERMS_VERSION};
use domain::{TelemetryConsent, TelemetryDataType, TelemetryState, WeightsOrigin};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::State;

const QUEUE_FILE: &str = "telemetry-queue.json";
const LOCAL_FILE: &str = "telemetry-local.json";
const EVENTS_FILE: &str = "telemetry-events.json";
const CHARACTERS_FILE: &str = "telemetry-characters.json";
/// Event with a [`TelemetryStatus`] when the state changes (sent, failed, turned off).
const EVENT: &str = "telemetry-status";
/// How often the background thread wakes up.
const TICK: Duration = Duration::from_secs(30);
/// Batches sent per wake-up at most.
const BATCHES_PER_TICK: usize = 5;
/// How often the league's aggregates are checked again (the backend updates them daily; an
/// unchanged file is a `304` without a body).
const WEIGHTS_REFRESH: Duration = Duration::from_secs(12 * 3600);
/// Wait after a failed aggregates download.
const WEIGHTS_RETRY: Duration = Duration::from_secs(15 * 60);

pub struct Telemetry {
    dir: PathBuf,
    client: Client,
    /// When the app started, for the session length of the stop event.
    started: Instant,
    inner: Mutex<Inner>,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

struct Inner {
    collector: Collector,
    /// Queue or local counts changed since the files were written.
    dirty: bool,
    /// When the oldest record now in the queue was queued (this session).
    first_queued: Option<Instant>,
    /// More records wait than one wake-up sends: send at the next one.
    flush: bool,
    /// When the oldest event now in the event queue was queued (this session).
    first_event_queued: Option<Instant>,
    flush_events: bool,
    /// The id the terms screen shows before the player accepts: made in memory, saved only
    /// when the terms are accepted.
    candidate_id: Option<String>,
    backoff: Backoff,
    retry_at: Option<Instant>,
    last_sent_at: Option<String>,
    last_error: Option<String>,
    /// The league's downloaded aggregates, only while telemetry is on.
    server: Option<ServerWeights>,
    /// Last aggregates download try (league, when), success or not.
    weights_tried: Option<(String, Instant)>,
}

struct ServerWeights {
    league: String,
    file: WeightsFile,
    etag: Option<String>,
}

/// What the UI shows next to the toggle and in the settings.
#[derive(Debug, Clone, Serialize)]
pub struct TelemetryStatus {
    state: TelemetryState,
    /// Terms version this app ships (the one the terms screen shows).
    terms_version: u32,
    /// The toggles of the terms screen, in order.
    offered_data_types: Vec<TelemetryDataType>,
    /// What the player accepted (empty unless the state is `on`).
    data_types: Vec<TelemetryDataType>,
    accepted_at: Option<String>,
    /// An installation id was saved, so a deletion can be requested.
    has_install_id: bool,
    /// The pseudonymous installation ID (the one in use, or the one that would be made), shown
    /// in the terms; deletion requests go by it.
    install_id: Option<String>,
    queued: usize,
    queued_events: usize,
    last_sent_at: Option<String>,
    last_error: Option<String>,
    /// Where crafting weights come from now (league of the last price check).
    weights_origin: WeightsOrigin,
}

/// The weights the crafting engine should use for a league, with their origin
/// (`crafting::weights::FileWeights::from_json(...).with_origin(...)`).
#[derive(Debug, Clone, Serialize)]
pub struct CraftingWeights {
    pub origin: WeightsOrigin,
    pub league: Option<String>,
    /// `None` = uniform.
    pub weights: Option<WeightsFile>,
}

fn read(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            log::warn!("telemetry: could not read {}: {e}", path.display());
            None
        }
    }
}

/// Temp file + rename, so a crash never leaves half a file.
fn write_atomic(path: &Path, json: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

impl Telemetry {
    /// Reads the queue and the local counts from `data_dir` (small files; missing or
    /// invalid = empty).
    pub fn load(data_dir: &Path) -> Self {
        let queue = read(&data_dir.join(QUEUE_FILE))
            .map(|t| Queue::from_json(&t))
            .unwrap_or_default();
        let local = read(&data_dir.join(LOCAL_FILE))
            .map(|t| LocalStore::from_json(&t))
            .unwrap_or_default();
        let events = read(&data_dir.join(EVENTS_FILE))
            .map(|t| EventQueue::from_json(&t))
            .unwrap_or_default();
        let characters = read(&data_dir.join(CHARACTERS_FILE))
            .map(|t| Characters::from_json(&t))
            .unwrap_or_default();
        let first_queued = (!queue.is_empty()).then(Instant::now);
        let first_event_queued = (!events.is_empty()).then(Instant::now);
        Self {
            dir: data_dir.to_path_buf(),
            client: Client::production(),
            started: Instant::now(),
            inner: Mutex::new(Inner {
                collector: Collector::new(local, queue).with_events(events, characters),
                dirty: false,
                first_queued,
                flush: false,
                first_event_queued,
                flush_events: false,
                candidate_id: None,
                backoff: Backoff::default(),
                retry_at: None,
                last_sent_at: None,
                last_error: None,
                server: None,
                weights_tried: None,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A price check's parsed item: local learning, and records queued when telemetry is
    /// on. Cheap (no I/O); the files are written by the background thread.
    pub fn on_check(
        &self,
        item: &item_parser::Item,
        league: Option<&str>,
        consent: &TelemetryConsent,
    ) {
        let mut inner = self.lock();
        let was_empty = inner.collector.queue.is_empty();
        inner.collector.on_check(item, league, consent);
        inner.dirty = true;
        if was_empty && !inner.collector.queue.is_empty() {
            inner.first_queued = Some(Instant::now());
        }
    }

    /// Queues a usage event when the player accepted the usage toggle.
    pub fn track(&self, event: TelemetryEvent, consent: &TelemetryConsent) {
        let mut inner = self.lock();
        let was_empty = inner.collector.events.is_empty();
        if inner.collector.track(unix_now(), event, None, consent) {
            inner.dirty = true;
            if was_empty {
                inner.first_event_queued = Some(Instant::now());
            }
        }
    }

    /// The overlay opened `view`.
    pub fn on_view(&self, view: AppView, consent: &TelemetryConsent) {
        let mut inner = self.lock();
        let was_empty = inner.collector.events.is_empty();
        if inner.collector.on_view(unix_now(), view, consent) > 0 {
            inner.dirty = true;
            if was_empty {
                inner.first_event_queued = Some(Instant::now());
            }
        }
    }

    /// The playing character died (counted for the session's `deaths` event).
    pub fn on_death(&self, consent: &TelemetryConsent) {
        self.lock().collector.on_death(consent);
    }

    /// A passive node was allocated (its number only).
    pub fn on_passive(&self, node: u32, consent: &TelemetryConsent) {
        let mut inner = self.lock();
        let was_empty = inner.collector.events.is_empty();
        if inner.collector.on_passive(unix_now(), node, consent) {
            inner.dirty = true;
            if was_empty {
                inner.first_event_queued = Some(Instant::now());
            }
        }
    }

    /// The overlay was hidden or shown again.
    pub fn on_visibility(&self, visible: bool, consent: &TelemetryConsent) {
        let mut inner = self.lock();
        let was_empty = inner.collector.events.is_empty();
        inner.collector.on_visibility(unix_now(), visible, consent);
        if was_empty && !inner.collector.events.is_empty() {
            inner.first_event_queued = Some(Instant::now());
            inner.dirty = true;
        }
    }

    /// The game log reported progress: gameplay events, with the gameplay toggle only.
    pub fn on_log(&self, obs: &Observed<'_>, consent: &TelemetryConsent) {
        let mut inner = self.lock();
        let was_empty = inner.collector.events.is_empty();
        let queued = inner.collector.on_log(unix_now(), obs, consent);
        if queued > 0 {
            inner.dirty = true;
            if was_empty {
                inner.first_event_queued = Some(Instant::now());
            }
        }
        // A character id may have been made.
        inner.dirty |= consent.allows(TelemetryDataType::Gameplay);
    }

    /// The app is closing: the open view, the game session and the app's run are reported
    /// (with the toggles on) and everything is written to disk. Blocking.
    pub fn on_exit(&self, consent: &TelemetryConsent) {
        let secs = u32::try_from(self.started.elapsed().as_secs()).unwrap_or(u32::MAX);
        {
            let mut inner = self.lock();
            inner.collector.on_exit(unix_now(), secs, consent);
            inner.dirty = true;
        }
        self.save();
    }

    /// What the player may audit: exactly what waits to be sent (events and crafting
    /// records, as the JSON that goes out), newest first, at most
    /// [`::telemetry::events::AUDIT_LINES`] of them with the total, plus the envelope every
    /// batch carries, once.
    pub fn audit(&self, consent: &TelemetryConsent) -> Option<AuditView> {
        if consent.state() != TelemetryState::On {
            return None;
        }
        let inner = self.lock();
        let mut lines: Vec<AuditLine> = inner
            .collector
            .events
            .pending()
            .filter_map(|e| {
                Some(AuditLine {
                    kind: match e.event.data_type() {
                        TelemetryDataType::Gameplay => "gameplay",
                        _ => "usage",
                    },
                    at: Some(e.at),
                    json: serde_json::to_string(e).ok()?,
                })
            })
            .collect();
        lines.extend(inner.collector.queue.pending().filter_map(|p| {
            Some(AuditLine {
                kind: "craft",
                at: None,
                json: serde_json::to_string(&p.record).ok()?,
            })
        }));
        let total = lines.len();
        lines.reverse();
        lines.truncate(::telemetry::events::AUDIT_LINES);
        let envelope = serde_json::json!({
            "install_id": consent.install_id,
            "app_version": env!("CARGO_PKG_VERSION"),
            "terms_version": consent.accepted_version,
            "data_types": consent.data_types,
        });
        Some(AuditView {
            envelope: envelope.to_string(),
            total,
            lines,
        })
    }

    /// Explains crafts with `inference` from now on (`crafting.rs` plugs the crafting
    /// engine's once real league data is loaded, and the rules back for the bundled
    /// synthetic league).
    pub fn set_inference(&self, inference: Box<dyn ::telemetry::Inference>) {
        self.lock().collector.set_inference(inference);
    }

    /// Weights for the crafting engine: server aggregates only with telemetry on,
    /// otherwise this machine's own counts, otherwise uniform.
    pub fn crafting_weights(&self, state: TelemetryState, league: Option<&str>) -> CraftingWeights {
        let inner = self.lock();
        let Some(league) = league else {
            return CraftingWeights {
                origin: WeightsOrigin::Uniform,
                league: None,
                weights: None,
            };
        };
        let server = inner
            .server
            .as_ref()
            .filter(|s| state == TelemetryState::On && s.league == league)
            .map(|s| s.file.clone());
        let local = inner.collector.local.weights(league);
        let origin = ::telemetry::origin_for(state, server.is_some(), local.is_some());
        let weights = match origin {
            WeightsOrigin::Server => server,
            WeightsOrigin::Local => local,
            WeightsOrigin::Uniform | WeightsOrigin::Data => None,
        };
        CraftingWeights {
            origin,
            league: Some(league.to_owned()),
            weights,
        }
    }

    fn status(&self, consent: &TelemetryConsent, league: Option<&str>) -> TelemetryStatus {
        let origin = self.crafting_weights(consent.state(), league).origin;
        let mut inner = self.lock();
        if consent.install_id.is_none() && inner.candidate_id.is_none() {
            inner.candidate_id = ::telemetry::new_install_id().ok();
        }
        let install_id = consent
            .install_id
            .clone()
            .or_else(|| inner.candidate_id.clone());
        TelemetryStatus {
            state: consent.state(),
            terms_version: TERMS_VERSION,
            offered_data_types: OFFERED_DATA_TYPES.to_vec(),
            data_types: if consent.state() == TelemetryState::On {
                consent.data_types.clone()
            } else {
                Vec::new()
            },
            accepted_at: consent.accepted_at.clone(),
            has_install_id: consent.install_id.is_some(),
            install_id,
            queued: inner.collector.queue.len(),
            queued_events: inner.collector.events.len(),
            last_sent_at: inner.last_sent_at.clone(),
            last_error: inner.last_error.clone(),
            weights_origin: origin,
        }
    }

    /// Off: unsent records and the downloaded aggregates are dropped at once, and the
    /// emptied queue is written.
    fn stop(&self) {
        self.stop_with(false);
    }

    /// Like [`Telemetry::stop`]; with `forget`, the character ids and the id the terms
    /// would show go too (after a deletion request).
    fn stop_with(&self, forget: bool) {
        let mut inner = self.lock();
        if forget {
            inner.collector.forget();
            inner.candidate_id = None;
        } else {
            inner.collector.turn_off();
        }
        inner.first_queued = None;
        inner.first_event_queued = None;
        inner.flush = false;
        inner.flush_events = false;
        inner.server = None;
        inner.weights_tried = None;
        inner.retry_at = None;
        inner.backoff = Backoff::default();
        inner.last_error = None;
        inner.dirty = true;
        drop(inner);
        self.save();
    }

    /// Writes the queue and the local counts when they changed. Blocking.
    fn save(&self) {
        let (queue, local, events, characters) = {
            let mut inner = self.lock();
            if !inner.dirty {
                return;
            }
            inner.dirty = false;
            (
                serde_json::to_string(&inner.collector.queue),
                serde_json::to_string(&inner.collector.local),
                serde_json::to_string(&inner.collector.events),
                serde_json::to_string(&inner.collector.characters),
            )
        };
        for (file, json) in [
            (QUEUE_FILE, queue),
            (LOCAL_FILE, local),
            (EVENTS_FILE, events),
            (CHARACTERS_FILE, characters),
        ] {
            let result = json
                .map_err(std::io::Error::other)
                .and_then(|j| write_atomic(&self.dir.join(file), &j));
            if let Err(e) = result {
                log::warn!("telemetry: could not write {file}: {e}");
            }
        }
    }

    /// One wake-up of the background thread. Blocking (runs the HTTP on the async
    /// runtime with `block_on`): only from that thread.
    fn tick(&self, state: &State) -> bool {
        let consent = state.settings().telemetry;
        let mut changed = false;
        if consent.state() != TelemetryState::On {
            // Records queued under terms that no longer hold (an update changed them)
            // are not sent.
            let mut inner = self.lock();
            if !inner.collector.queue.is_empty()
                || !inner.collector.events.is_empty()
                || inner.server.is_some()
            {
                inner.collector.queue.clear();
                inner.collector.events.clear();
                inner.first_queued = None;
                inner.first_event_queued = None;
                inner.server = None;
                inner.dirty = true;
                changed = true;
            }
        }
        self.save();
        if consent.state() != TelemetryState::On {
            return changed;
        }
        changed |= self.send_due(state);
        changed |= self.send_events_due(state);
        self.refresh_weights(state);
        self.save();
        changed
    }

    fn send_due(&self, state: &State) -> bool {
        let now = Instant::now();
        {
            let inner = self.lock();
            let due = inner.flush
                || inner.collector.queue.len() >= SEND_AT
                || inner
                    .first_queued
                    .is_some_and(|t| now.duration_since(t) >= SEND_AFTER);
            if !due || inner.retry_at.is_some_and(|t| now < t) {
                return false;
            }
        }
        let app_version = env!("CARGO_PKG_VERSION");
        let mut changed = false;
        for _ in 0..BATCHES_PER_TICK {
            let consent = state.settings().telemetry;
            let Some(batch) = self.lock().collector.next_batch(&consent, app_version) else {
                break;
            };
            let result = tauri::async_runtime::block_on(self.client.send(&batch));
            changed = true;
            let mut inner = self.lock();
            match result {
                Ok(()) => {
                    inner.backoff.succeeded();
                    inner.retry_at = None;
                    inner.last_error = None;
                    inner.last_sent_at = Some(::telemetry::now_rfc3339());
                    inner.dirty = true;
                }
                Err(SendError::Rejected { status }) => {
                    // Sending it again would be refused again: dropped.
                    log::warn!(
                        "telemetry: the server refused a batch of {} records ({status}), dropped",
                        batch.records.len()
                    );
                    inner.last_error = Some(SendError::Rejected { status }.to_string());
                    inner.dirty = true;
                }
                Err(e) => {
                    let retry_after = match &e {
                        SendError::RateLimited { retry_after } => *retry_after,
                        _ => None,
                    };
                    // Turned off while the request ran: nothing goes back in the queue.
                    if state.settings().telemetry.state() == TelemetryState::On {
                        inner.collector.queue.put_back(&batch.league, batch.records);
                    }
                    let wait = inner.backoff.failed(retry_after);
                    inner.retry_at = Some(Instant::now() + wait);
                    log::warn!(
                        "telemetry: send failed ({e}); trying again in {} s",
                        wait.as_secs()
                    );
                    inner.last_error = Some(e.to_string());
                    break;
                }
            }
        }
        let mut inner = self.lock();
        if inner.collector.queue.is_empty() {
            inner.first_queued = None;
        }
        // What is left (more than a wake-up's worth) goes at the next one.
        inner.flush = !inner.collector.queue.is_empty() && inner.retry_at.is_none();
        changed
    }

    /// The same loop as [`Telemetry::send_due`] for usage and gameplay events: batches of up
    /// to 100, sent when 50 wait or the oldest waited 30 minutes, the shared backoff.
    fn send_events_due(&self, state: &State) -> bool {
        let now = Instant::now();
        {
            let inner = self.lock();
            let due = inner.flush_events
                || inner.collector.events.len() >= ::telemetry::events::SEND_AT
                || inner
                    .first_event_queued
                    .is_some_and(|t| now.duration_since(t) >= SEND_AFTER);
            if !due || inner.retry_at.is_some_and(|t| now < t) {
                return false;
            }
        }
        let app_version = env!("CARGO_PKG_VERSION");
        let mut changed = false;
        for _ in 0..BATCHES_PER_TICK {
            let consent = state.settings().telemetry;
            let Some(batch) = self
                .lock()
                .collector
                .next_event_batch(&consent, app_version)
            else {
                break;
            };
            let result = tauri::async_runtime::block_on(self.client.send_events(&batch));
            changed = true;
            let mut inner = self.lock();
            match result {
                Ok(()) => {
                    inner.backoff.succeeded();
                    inner.retry_at = None;
                    inner.last_error = None;
                    inner.last_sent_at = Some(::telemetry::now_rfc3339());
                    inner.dirty = true;
                }
                Err(SendError::Rejected { status }) => {
                    log::warn!(
                        "telemetry: the server refused {} events ({status}), dropped",
                        batch.events.len()
                    );
                    inner.last_error = Some(SendError::Rejected { status }.to_string());
                    inner.dirty = true;
                }
                Err(e) => {
                    let retry_after = match &e {
                        SendError::RateLimited { retry_after } => *retry_after,
                        _ => None,
                    };
                    if state.settings().telemetry.state() == TelemetryState::On {
                        inner.collector.events.put_back(batch.events);
                    }
                    let wait = inner.backoff.failed(retry_after);
                    inner.retry_at = Some(Instant::now() + wait);
                    log::warn!(
                        "telemetry: sending events failed ({e}); trying again in {} s",
                        wait.as_secs()
                    );
                    inner.last_error = Some(e.to_string());
                    break;
                }
            }
        }
        let mut inner = self.lock();
        if inner.collector.events.is_empty() {
            inner.first_event_queued = None;
        }
        inner.flush_events = !inner.collector.events.is_empty() && inner.retry_at.is_none();
        changed
    }

    fn refresh_weights(&self, state: &State) {
        let Some(league) = state.pricer.current_league() else {
            return;
        };
        {
            let inner = self.lock();
            let have = inner.server.as_ref().is_some_and(|s| s.league == league);
            let wait = if have { WEIGHTS_REFRESH } else { WEIGHTS_RETRY };
            if let Some((tried, at)) = &inner.weights_tried
                && *tried == league
                && at.elapsed() < wait
            {
                return;
            }
        }
        let etag = {
            let inner = self.lock();
            inner
                .server
                .as_ref()
                .filter(|s| s.league == league)
                .and_then(|s| s.etag.clone())
        };
        let result = tauri::async_runtime::block_on(self.client.weights(&league, etag.as_deref()));
        let mut inner = self.lock();
        inner.weights_tried = Some((league.clone(), Instant::now()));
        // Turned off meanwhile: keep nothing.
        if state.settings().telemetry.state() != TelemetryState::On {
            return;
        }
        match result {
            Ok(Fetched::Fresh { file, etag }) => {
                log::info!(
                    "telemetry: crafting aggregates for {league}: {} mods",
                    file.weights.len()
                );
                inner.server = Some(ServerWeights { league, file, etag });
            }
            Ok(Fetched::NotModified) => {}
            Ok(Fetched::Missing) => inner.server = None,
            Err(e) => log::warn!("telemetry: aggregates download failed: {e}"),
        }
    }
}

/// Starts the background thread (send and download). It holds the state until the app
/// exits.
pub fn start(app: &AppHandle, state: Arc<State>) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("telemetry".into())
        .spawn(move || {
            loop {
                std::thread::sleep(TICK);
                if state.telemetry.tick(&state) {
                    emit_status(&app, &state);
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("telemetry: could not start the background thread: {e}");
    }
}

fn emit_status(app: &AppHandle, state: &State) {
    let status = current_status(state);
    if let Some(window) = app.get_webview_window(crate::OVERLAY) {
        let _ = window.emit(EVENT, &status);
    }
}

fn current_status(state: &State) -> TelemetryStatus {
    let consent = state.settings().telemetry;
    state
        .telemetry
        .status(&consent, state.pricer.current_league().as_deref())
}

/// Saves a consent change to `settings.json` and memory, under the settings save lock.
async fn update_consent(
    state: &Arc<State>,
    change: impl FnOnce(&mut TelemetryConsent) + Send,
) -> Result<(), String> {
    let _guard = state.save_lock.lock().await;
    let mut settings = state.settings();
    change(&mut settings.telemetry);
    let file = state.settings_file.clone();
    let to_save = settings.clone();
    tauri::async_runtime::spawn_blocking(move || crate::settings::save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;
    *state
        .settings
        .write()
        .unwrap_or_else(PoisonError::into_inner) = settings;
    Ok(())
}

#[tauri::command]
pub fn get_telemetry(state: tauri::State<'_, Arc<State>>) -> TelemetryStatus {
    current_status(&state)
}

/// A legal page on the site, linked from the consent screen (change `one-click-consent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegalPage {
    Privacy,
    Terms,
}

/// The page's fixed URL: the Brazilian Portuguese version for `pt-BR`, the English one for
/// every other language (the site has its legal pages in those two only). Never a URL from
/// the webview.
pub fn legal_url(page: LegalPage, locale: Option<&str>) -> &'static str {
    let pt = locale.is_some_and(|l| l.eq_ignore_ascii_case("pt-BR"));
    match (page, pt) {
        (LegalPage::Privacy, true) => "https://exiledoverlay.com/pt-br/privacy/",
        (LegalPage::Privacy, false) => "https://exiledoverlay.com/privacy/",
        (LegalPage::Terms, true) => "https://exiledoverlay.com/pt-br/terms/",
        (LegalPage::Terms, false) => "https://exiledoverlay.com/terms/",
    }
}

/// Opens the site's privacy policy or terms in the browser, on the player's click.
#[tauri::command]
pub fn open_legal_page(page: LegalPage, locale: Option<String>) -> Result<(), String> {
    crate::agent::open_in_browser(legal_url(page, locale.as_deref()))
}

/// The player accepted the terms screen for `version`. Refused when the app ships other
/// terms (the screen was stale): the UI shows the current ones again.
#[tauri::command]
pub async fn accept_telemetry_terms(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    version: u32,
    data_types: Vec<TelemetryDataType>,
) -> Result<TelemetryStatus, String> {
    if version != TERMS_VERSION {
        return Err("The terms changed; read the current terms and accept them again.".into());
    }
    if !OFFERED_DATA_TYPES.iter().any(|t| data_types.contains(t)) {
        return Err("Turn on at least one kind of data, or leave sharing off.".into());
    }
    let state = state.inner().clone();
    // The id of an earlier acceptance is kept, so one deletion request covers all of it;
    // else the one the terms screen showed.
    let install_id = match state.settings().telemetry.install_id {
        Some(id) if ::telemetry::valid_install_id(&id) => id,
        _ => {
            let candidate = state.telemetry.lock().candidate_id.take();
            match candidate {
                Some(id) => id,
                None => ::telemetry::new_install_id()?,
            }
        }
    };
    let accepted_at = ::telemetry::now_rfc3339();
    let chosen = data_types.clone();
    update_consent(&state, move |c| {
        *c = TelemetryConsent::accept(accepted_at, install_id, &chosen);
    })
    .await?;
    log::info!(
        "telemetry: turned on (terms version {TERMS_VERSION}, {} kinds of data)",
        data_types.len()
    );
    emit_status(&app, &state);
    Ok(current_status(&state))
}

/// Off at once: nothing more is sent, unsent records are dropped, and the acceptance is
/// cleared (turning it back on shows the terms again). The installation id stays for a
/// later deletion request.
#[tauri::command]
pub async fn turn_off_telemetry(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<TelemetryStatus, String> {
    let state = state.inner().clone();
    update_consent(&state, |c| c.turn_off()).await?;
    let stopper = state.clone();
    tauri::async_runtime::spawn_blocking(move || stopper.telemetry.stop())
        .await
        .map_err(|e| format!("could not clear the telemetry queue: {e}"))?;
    log::info!("telemetry: turned off");
    emit_status(&app, &state);
    Ok(current_status(&state))
}

/// Asks the backend to delete everything stored for this installation, then turns
/// telemetry off and forgets the id. On failure nothing is forgotten, so the player can
/// try again.
#[tauri::command]
pub async fn request_telemetry_deletion(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<TelemetryStatus, String> {
    let state = state.inner().clone();
    let Some(id) = state.settings().telemetry.install_id else {
        return Err("Nothing to delete: this installation never sent data.".into());
    };
    update_consent(&state, |c| c.turn_off()).await?;
    let stopper = state.clone();
    tauri::async_runtime::spawn_blocking(move || stopper.telemetry.stop())
        .await
        .map_err(|e| format!("could not clear the telemetry queue: {e}"))?;
    state
        .telemetry
        .client
        .delete(&id)
        .await
        .map_err(|e| format!("The deletion request failed ({e}). Try again later."))?;
    update_consent(&state, |c| c.forget()).await?;
    let forgetter = state.clone();
    tauri::async_runtime::spawn_blocking(move || forgetter.telemetry.stop_with(true))
        .await
        .map_err(|e| format!("could not forget the character ids: {e}"))?;
    log::info!("telemetry: deletion requested; installation id forgotten");
    emit_status(&app, &state);
    Ok(current_status(&state))
}

/// The "Ver dados enviados" view: the batch envelope once, then the newest items of the
/// `total` waiting.
#[derive(Debug, Clone, Serialize)]
pub struct AuditView {
    envelope: String,
    total: usize,
    lines: Vec<AuditLine>,
}

/// One line of the "Ver dados enviados" view: what was queued, as the JSON that is sent.
#[derive(Debug, Clone, Serialize)]
pub struct AuditLine {
    /// `usage`, `gameplay` or `craft`.
    kind: &'static str,
    /// Unix seconds (events only).
    at: Option<u64>,
    json: String,
}

/// Everything waiting to be sent, for the player's own audit (`None` unless telemetry is
/// on).
#[tauri::command]
pub fn get_telemetry_events(state: tauri::State<'_, Arc<State>>) -> Option<AuditView> {
    let consent = state.settings().telemetry;
    state.telemetry.audit(&consent)
}

/// A usage event from a view of the overlay. The type is the allowlist: an enum or a
/// number in every field, so text does not even deserialize; and only the events a view
/// may report (gameplay and the ones the shell makes itself are refused).
#[tauri::command]
pub fn telemetry_event(
    state: tauri::State<'_, Arc<State>>,
    event: TelemetryEvent,
) -> Result<(), String> {
    if !event.from_ui() || event.validate().is_err() {
        return Err("this event is not accepted from the overlay".into());
    }
    let consent = state.settings().telemetry;
    state.telemetry.track(event, &consent);
    Ok(())
}

/// The overlay opened a view (the time in the previous one is worked out here).
#[tauri::command]
pub fn telemetry_view(state: tauri::State<'_, Arc<State>>, view: AppView) {
    let consent = state.settings().telemetry;
    state.telemetry.on_view(view, &consent);
}

/// The overlay was hidden (`false`) or shown (`true`): time while hidden is not time in a view.
#[tauri::command]
pub fn telemetry_visible(state: tauri::State<'_, Arc<State>>, visible: bool) {
    let consent = state.settings().telemetry;
    state.telemetry.on_visibility(visible, &consent);
}

/// A craft plan request ended. The item class and the plan id are text; they are mapped to
/// an enum here and dropped.
#[tauri::command]
pub fn telemetry_craft(
    state: tauri::State<'_, Arc<State>>,
    item_class: Option<String>,
    target_size: u8,
    groups: u8,
    method_id: Option<String>,
    result: CraftResult,
) {
    let event = TelemetryEvent::CraftPlanned {
        category: item_class
            .as_deref()
            .map_or(ItemCategory::Other, ItemCategory::from_item_class),
        target_size: target_size.clamp(1, 30),
        groups: groups.min(30),
        method: method_id
            .as_deref()
            .map_or(CraftMethod::None, CraftMethod::from_plan_id),
        result,
    };
    let consent = state.settings().telemetry;
    state.telemetry.track(event, &consent);
}

/// Copies the pseudonymous installation ID to the clipboard (the "Copiar ID" button of the
/// terms), so the player can quote it in a deletion request.
#[tauri::command]
pub fn copy_telemetry_id(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let id = current_status(&state)
        .install_id
        .filter(|id| ::telemetry::valid_install_id(id))
        .ok_or("no installation id")?;
    app.clipboard()
        .write_text(id)
        .map_err(|e| format!("could not copy: {e}"))
}

/// The hotkey `action` was pressed.
pub fn on_hotkey(app: &AppHandle, action: hotkey::Action) {
    use domain::telemetry::events::HotkeyAction;
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let action = match action {
        hotkey::Action::PriceCheck => HotkeyAction::PriceCheck,
        hotkey::Action::ToggleOverlay => HotkeyAction::ToggleOverlay,
        hotkey::Action::ClickThrough => HotkeyAction::ClickThrough,
        hotkey::Action::VendorSearch => HotkeyAction::VendorSearch,
        // Not in the telemetry allowlist (`domain::telemetry::events`): not counted.
        hotkey::Action::GearValues | hotkey::Action::ZoneGuide | hotkey::Action::PickCharacter => {
            return;
        }
    };
    let consent = state.settings().telemetry;
    state
        .telemetry
        .track(TelemetryEvent::HotkeyUsed { action }, &consent);
}

/// The app started (called once from the setup).
pub fn on_start(state: &State) {
    let consent = state.settings().telemetry;
    state.telemetry.track(
        TelemetryEvent::AppStarted {
            os: OsFamily::current(),
        },
        &consent,
    );
}

/// The app is exiting: reports the session and writes the queues.
pub fn on_exit(app: &AppHandle) {
    if let Some(state) = app.try_state::<Arc<State>>() {
        let consent = state.settings().telemetry;
        state.telemetry.on_exit(&consent);
    }
}

/// The game log reported progress (`game_log.rs`); only the gameplay toggle lets it
/// through. A hand-set character is not the log's and is ignored. The name and class text
/// are read here to look up the random character id and the class enum, and go no further.
pub fn on_log_progress(app: &AppHandle, progress: &log_watcher::Progress) {
    if progress.manual {
        return;
    }
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let consent = state.settings().telemetry;
    if !consent.allows(TelemetryDataType::Gameplay) {
        state.telemetry.on_log(&Observed::default(), &consent);
        return;
    }
    let obs = Observed {
        character: progress.character.as_deref(),
        class: progress.class.as_deref(),
        level: progress.level,
        area: progress.area.as_deref(),
        area_level: progress.area_level,
        switches: progress.switches,
    };
    state.telemetry.on_log(&obs, &consent);
}

/// The game log's events of one poll (`game_log.rs`): passive allocations, by node number,
/// with the gameplay toggle only. The first poll is history (`backfill`), not play.
pub fn on_log_events(app: &AppHandle, events: &[log_watcher::Event], backfill: bool) {
    if backfill {
        return;
    }
    let Some(state) = app.try_state::<Arc<State>>() else {
        return;
    };
    let consent = state.settings().telemetry;
    if !consent.allows(TelemetryDataType::Gameplay) {
        return;
    }
    let playing = match state.game_log.status() {
        crate::game_log::LogStatus::Watching(s) if !s.progress.manual => s.progress.character,
        _ => None,
    };
    for event in events {
        match event {
            log_watcher::Event::PassiveAllocated { id, name, .. } => {
                if let Some(node) = crate::passives::node_number(&state, id, name) {
                    state.telemetry.on_passive(node, &consent);
                }
            }
            // The log writes every player's death: only the playing character counts (and
            // none while the log has not named it yet).
            log_watcher::Event::Death { character }
                if playing
                    .as_deref()
                    .is_some_and(|me| me.eq_ignore_ascii_case(character)) =>
            {
                state.telemetry.on_death(&consent);
            }
            _ => {}
        }
    }
}

/// Crafting weights for the current league, with their origin (for the craft view and
/// the crafting engine, #67).
#[tauri::command]
pub fn get_crafting_weights(state: tauri::State<'_, Arc<State>>) -> CraftingWeights {
    let consent = state.settings().telemetry;
    state
        .telemetry
        .crafting_weights(consent.state(), state.pricer.current_league().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: &str = "Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 75\n--------\n+52 to maximum Life\n";

    #[test]
    fn legal_pages_are_fixed_site_urls_per_language() {
        assert_eq!(
            legal_url(LegalPage::Privacy, Some("pt-BR")),
            "https://exiledoverlay.com/pt-br/privacy/"
        );
        assert_eq!(
            legal_url(LegalPage::Terms, Some("pt-br")),
            "https://exiledoverlay.com/pt-br/terms/"
        );
        for other in [None, Some("en"), Some("ja"), Some("zh-CN")] {
            assert_eq!(
                legal_url(LegalPage::Privacy, other),
                "https://exiledoverlay.com/privacy/"
            );
            assert_eq!(
                legal_url(LegalPage::Terms, other),
                "https://exiledoverlay.com/terms/"
            );
        }
    }

    #[test]
    fn local_learning_without_telemetry_and_files_round_trip() {
        let dir = std::env::temp_dir().join(format!("exiled-telemetry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Telemetry::load(&dir);
        let off = TelemetryConsent::default();
        assert_eq!(
            t.crafting_weights(off.state(), Some("Standard")).origin,
            WeightsOrigin::Uniform
        );
        let item = item_parser::parse(RING).unwrap();
        t.on_check(&item, Some("Standard"), &off);
        let w = t.crafting_weights(off.state(), Some("Standard"));
        assert_eq!(w.origin, WeightsOrigin::Local);
        assert!(w.weights.is_some());
        let status = t.status(&off, Some("Standard"));
        assert_eq!(status.queued, 0, "nothing queued while off");
        t.save();
        // Read back: the local counts stay, the queue is empty.
        let again = Telemetry::load(&dir);
        assert_eq!(
            again.crafting_weights(off.state(), Some("Standard")).origin,
            WeightsOrigin::Local
        );
        assert!(again.lock().collector.queue.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("exiled-telemetry-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    const ID: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn events_need_their_own_consent_and_the_audit_shows_them() {
        use domain::telemetry::events::{HubAction, TelemetryEvent};
        let dir = temp("events");
        let t = Telemetry::load(&dir);
        let hub = TelemetryEvent::HubAction {
            action: HubAction::OpenTrade,
        };
        let off = TelemetryConsent::default();
        t.track(hub, &off);
        t.on_view(AppView::Craft, &off);
        assert_eq!(t.status(&off, None).queued_events, 0);
        let crafting_only = TelemetryConsent::accept(
            "t".into(),
            ID.into(),
            &[TelemetryDataType::CraftingOutcomes],
        );
        t.track(hub, &crafting_only);
        assert_eq!(t.status(&crafting_only, None).queued_events, 0);
        assert!(t.audit(&crafting_only).unwrap().lines.is_empty());

        let usage = TelemetryConsent::accept("t".into(), ID.into(), &[TelemetryDataType::AppUsage]);
        t.track(hub, &usage);
        let status = t.status(&usage, None);
        assert_eq!(status.queued_events, 1);
        let view = t.audit(&usage).unwrap();
        assert_eq!((view.total, view.lines.len()), (1, 1));
        assert_eq!(view.lines[0].kind, "usage");
        assert!(view.lines[0].json.contains("\"open_trade\""));
        assert!(view.envelope.contains(ID) && view.envelope.contains("app_usage"));
        // Saved, and read back after a restart.
        t.save();
        assert_eq!(Telemetry::load(&dir).audit(&usage).unwrap().total, 1);
        // Turning it off drops the events and the audit list, on disk too.
        t.stop();
        assert_eq!(t.audit(&usage).unwrap().total, 0);
        assert!(Telemetry::load(&dir).lock().collector.events.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_terms_show_an_id_that_is_kept_only_when_accepted() {
        let dir = temp("candidate");
        let t = Telemetry::load(&dir);
        let off = TelemetryConsent::default();
        let shown = t.status(&off, None).install_id.unwrap();
        assert!(::telemetry::valid_install_id(&shown));
        assert_eq!(
            t.status(&off, None).install_id.as_deref(),
            Some(shown.as_str())
        );
        assert!(
            !t.status(&off, None).has_install_id,
            "not saved before acceptance"
        );
        assert_eq!(
            t.lock().candidate_id.take().as_deref(),
            Some(shown.as_str())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_deletion_forgets_the_character_ids_and_their_file() {
        let dir = temp("forget");
        let t = Telemetry::load(&dir);
        t.lock()
            .collector
            .characters
            .uuid_for("Secret_Name")
            .unwrap();
        t.lock().dirty = true;
        t.save();
        let file = std::fs::read_to_string(dir.join(CHARACTERS_FILE)).unwrap();
        assert!(
            file.contains("secret_name"),
            "the local lookup key stays on this machine"
        );
        t.stop_with(true);
        assert!(t.lock().collector.characters.is_empty());
        let file = std::fs::read_to_string(dir.join(CHARACTERS_FILE)).unwrap();
        assert!(!file.to_lowercase().contains("secret_name"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turning_off_drops_the_queue() {
        let dir = std::env::temp_dir().join(format!("exiled-telemetry-off-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Telemetry::load(&dir);
        let on = TelemetryConsent::accept(
            "t".into(),
            "0123456789abcdef0123456789abcdef".into(),
            domain::telemetry::OFFERED_DATA_TYPES,
        );
        t.on_check(&item_parser::parse(RING).unwrap(), Some("Standard"), &on);
        assert_eq!(t.status(&on, Some("Standard")).queued, 1);
        t.stop();
        assert_eq!(t.status(&on, Some("Standard")).queued, 0);
        assert!(Telemetry::load(&dir).lock().collector.queue.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
