//! The league setting: which league prices come from, always the one set. Blank = the
//! league running now (from the league list below), picked up without a restart when a new
//! one starts (`pricing` checks the list every few minutes); with two leagues running at
//! once, the trade site's newest (poe2scout's current one when trade did not answer;
//! Standard when none runs; a hardcore league only when nothing else is listed, and
//! Settings says so). Any name can be typed, listed or not; trade
//! searches use it even when poe2scout has no prices for it yet.
//!
//! The league list (the Settings picker, and the blank setting): the trade site's own list
//! (`/api/trade2/data/leagues`, only while the player has trade on) merged with poe.ninja's
//! economy leagues and poe2scout's running ones. Fetched when Path of Exile 2 starts (unless
//! a fetch ran in the last 5 minutes), every 30 minutes while it runs, and when Settings
//! open with a list older than 5 minutes; nothing while the game is closed. The last good
//! list is saved to `leagues.json` in the app config dir, so an offline start still shows
//! it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::State;

/// Applies the league setting to the pricer; when it changed, downloads the new league's
/// prices in the background so the next check is quick. Never touches the trade API.
pub(crate) fn apply(state: &Arc<State>, league: Option<String>) {
    if !state.pricer.set_league(league) {
        return;
    }
    state.forget_last_price();
    // Profiles belong to a league (change `character-profiles`): another league's active
    // profile goes, with its build and gear.
    state.gear.resync(state);
    match state.pricer.league_setting() {
        Some(name) => log::info!("league set to {name}"),
        None => log::info!("league set to the current league"),
    }
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = state.pricer.warm_up().await {
            log::warn!("price download for the new league failed: {e}");
        }
    });
}

/// How often the league list is fetched in the background while the game runs.
const REFRESH_EVERY: Duration = Duration::from_secs(30 * 60);
/// How often the background thread looks whether a fetch is due.
const TICK: Duration = Duration::from_secs(60);
/// Opening Settings fetches the list again when it is older than this.
const STALE_ON_OPEN: Duration = Duration::from_secs(5 * 60);
const LIST_FILE: &str = "leagues.json";

/// The saved league list in `config_dir`; empty when there is none or it is unreadable.
pub(crate) fn load_saved(config_dir: &Path) -> Vec<String> {
    let file = config_dir.join(LIST_FILE);
    match std::fs::read_to_string(&file) {
        Ok(text) => parse_saved(&text).unwrap_or_else(|| {
            log::warn!("{LIST_FILE} not understood; ignored");
            Vec::new()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            log::warn!("{LIST_FILE} not read: {e}");
            Vec::new()
        }
    }
}

/// A saved list: a JSON array of league names (blank ones dropped).
fn parse_saved(text: &str) -> Option<Vec<String>> {
    let names: Vec<String> = serde_json::from_str(text).ok()?;
    Some(
        names
            .into_iter()
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty())
            .collect(),
    )
}

fn list_file(state: &State) -> PathBuf {
    state.settings_file.with_file_name(LIST_FILE)
}

/// Refreshes the league list every [`REFRESH_EVERY`] while Path of Exile 2 runs
/// (`lifecycle::in_game`), on a thread of its own (the app's runtime has no timer); ends
/// with the app. With the game closed nothing is fetched: the saved list (and Settings,
/// [`get_leagues`]) covers that time, and [`on_game_start`] catches up when it opens.
pub(crate) fn start(app: AppHandle, state: Arc<State>) {
    // A price check waiting for the trade rate limit (`Pricer::queued`) says so in every
    // window (`trade-wait`: seconds left, 0 when over) instead of failing (B3).
    let to = app.clone();
    state.pricer.on_trade_wait(move |secs| {
        let _ = to.emit("trade-wait", secs);
    });
    let spawned = std::thread::Builder::new()
        .name("league-list".into())
        .spawn(move || {
            loop {
                std::thread::sleep(TICK);
                if crate::lifecycle::in_game(&app) && due(REFRESH_EVERY) {
                    tauri::async_runtime::block_on(refresh(&state));
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("league list refresh not started: {e}");
    }
}

/// The game started: one fetch of the list in the background, unless one ran less than
/// [`STALE_ON_OPEN`] ago (a quick restart of the game asks nothing).
pub(crate) fn on_game_start(state: Arc<State>) {
    if due(STALE_ON_OPEN) {
        tauri::async_runtime::spawn(async move { refresh(&state).await });
    }
}

/// When the last fetch started (any trigger), so the timer and the game start do not
/// repeat one that just ran, also when it failed.
static LAST_TRY: Mutex<Option<Instant>> = Mutex::new(None);

/// No fetch started in the last `every`.
fn due(every: Duration) -> bool {
    LAST_TRY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_none_or(|at| at.elapsed() >= every)
}

/// One fetch of the league list (the trade site only with trade on); a list a source gave
/// is saved for the next offline start.
async fn refresh(state: &Arc<State>) {
    *LAST_TRY.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    let with_trade = state.settings().trade_enabled;
    match state.pricer.refresh_leagues(with_trade).await {
        Ok(list) => {
            log::info!("league list: {} leagues", list.len());
            let names: Vec<String> = list.into_iter().map(|l| l.name).collect();
            let file = list_file(state);
            let saved = tauri::async_runtime::spawn_blocking(move || {
                let text = serde_json::to_string(&names).map_err(std::io::Error::other)?;
                crate::builds::write_atomic(&file, &text)
            })
            .await;
            match saved {
                Ok(Ok(())) => {}
                Ok(Err(e)) => log::warn!("{LIST_FILE} not saved: {e}"),
                Err(e) => log::warn!("{LIST_FILE} not saved: {e}"),
            }
        }
        Err(e) => log::warn!("league list: no source answered ({e}); the last list is kept"),
    }
    save_ended(state).await;
    // The detected league may have changed with the list.
    state.gear.resync(state);
}

/// A league set in Settings that the trade site no longer lists went back to automatic in
/// the pricer (`Pricer::ended_league`); `settings.json` follows, so the next start never
/// searches it either (migration of a saved league that ended).
pub(crate) async fn save_ended(state: &State) {
    let Some(ended) = state.pricer.ended_league() else {
        return;
    };
    let _guard = state.save_lock.lock().await;
    let mut settings = state.settings();
    let same = settings
        .league
        .as_deref()
        .is_some_and(|l| l.trim().eq_ignore_ascii_case(&ended));
    if !same || state.pricer.league_setting().is_some() {
        return;
    }
    settings.league = None;
    let file = state.settings_file.clone();
    let to_save = settings.clone();
    match tauri::async_runtime::spawn_blocking(move || crate::settings::save(&file, &to_save)).await
    {
        Ok(Ok(())) => {
            log::info!("league setting {ended} ended: saved as the current league");
            *state
                .settings
                .write()
                .unwrap_or_else(PoisonError::into_inner) = settings;
        }
        Ok(Err(e)) => log::warn!("settings not saved: {e}"),
        Err(e) => log::warn!("settings not saved: {e}"),
    }
}

/// The picker's list and, when the league set in Settings ended, its name (the notice
/// "X ended; using Y").
#[derive(serde::Serialize)]
pub(crate) struct LeagueList {
    leagues: Vec<pricing::LeagueInfo>,
    ended: Option<String>,
}

/// The league list for the picker in Settings (fetched again when older than
/// [`STALE_ON_OPEN`]): every league the sources name, running ones first, and the league
/// set in Settings that ended, if any. A league missing there can still be typed.
#[tauri::command]
pub(crate) async fn get_leagues(state: tauri::State<'_, Arc<State>>) -> Result<LeagueList, String> {
    let state = state.inner().clone();
    if state
        .pricer
        .leagues_age()
        .is_none_or(|age| age >= STALE_ON_OPEN)
    {
        refresh(&state).await;
    }
    save_ended(&state).await;
    Ok(LeagueList {
        leagues: state.pricer.known_leagues(),
        ended: state.pricer.ended_league(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_list_is_read_and_a_broken_one_ignored() {
        assert_eq!(
            parse_saved(r#"["Conquerors of Wraeclast"," ","Standard "]"#),
            Some(vec![
                "Conquerors of Wraeclast".to_string(),
                "Standard".to_string()
            ])
        );
        assert_eq!(parse_saved("[]"), Some(Vec::new()));
        assert!(parse_saved("{").is_none());
        assert!(parse_saved(r#"{"result":[]}"#).is_none());
    }

    #[test]
    fn a_missing_file_is_an_empty_list() {
        let dir = std::env::temp_dir().join(format!("exiled-leagues-{}", std::process::id()));
        assert!(load_saved(&dir).is_empty());
    }
}
