//! The league setting: which league prices come from, always the one set. Blank = the
//! only league running now (from the league list below), picked up without a restart when
//! a new one starts (`pricing` checks the list every few minutes); with two leagues running
//! at once nothing is priced until one is set. Any name can be typed, listed or not; trade
//! searches use it even when poe2scout has no prices for it yet.
//!
//! The league list (the Settings picker, and the blank setting): the trade site's own list
//! (`/api/trade2/data/leagues`, only while the player has trade on) merged with poe.ninja's
//! economy leagues and poe2scout's running ones. Fetched at startup, every 30 minutes, and
//! when Settings open with a list older than 5 minutes; the last good list is saved to
//! `leagues.json` in the app config dir, so an offline start still shows it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::State;

/// Applies the league setting to the pricer; when it changed, downloads the new league's
/// prices in the background so the next check is quick. Never touches the trade API.
pub(crate) fn apply(state: &Arc<State>, league: Option<String>) {
    if !state.pricer.set_league(league) {
        return;
    }
    state.forget_last_price();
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

/// How often the league list is fetched in the background.
const REFRESH_EVERY: Duration = Duration::from_secs(30 * 60);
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

/// Fetches the league list in the background now and every [`REFRESH_EVERY`], on a thread
/// of its own (the app's runtime has no timer); ends with the app.
pub(crate) fn start(state: Arc<State>) {
    let spawned = std::thread::Builder::new()
        .name("league-list".into())
        .spawn(move || {
            loop {
                tauri::async_runtime::block_on(refresh(&state));
                std::thread::sleep(REFRESH_EVERY);
            }
        });
    if let Err(e) = spawned {
        log::warn!("league list refresh not started: {e}");
    }
}

/// One fetch of the league list (the trade site only with trade on); a list a source gave
/// is saved for the next offline start.
async fn refresh(state: &Arc<State>) {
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
}

/// The league list for the picker in Settings (fetched again when older than
/// [`STALE_ON_OPEN`]): every league the sources name, running ones first. A league missing
/// there can still be typed.
#[tauri::command]
pub(crate) async fn get_leagues(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<pricing::LeagueInfo>, String> {
    let state = state.inner().clone();
    if state
        .pricer
        .leagues_age()
        .is_none_or(|age| age >= STALE_ON_OPEN)
    {
        refresh(&state).await;
    }
    Ok(state.pricer.known_leagues())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_list_is_read_and_a_broken_one_ignored() {
        assert_eq!(
            parse_saved(r#"["Forbidden Rites"," ","Standard "]"#),
            Some(vec!["Forbidden Rites".to_string(), "Standard".to_string()])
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
