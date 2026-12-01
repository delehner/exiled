//! The league setting: which league prices come from. Blank = poe2scout's current
//! league, picked up without a restart when poe2scout moves to a new one (`pricing`
//! checks its league list every few minutes). A league set by hand is for the first
//! hours of a new league, before poe2scout marks it current; trade searches use it even
//! when poe2scout has no prices for it yet.

use std::sync::Arc;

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
        None => log::info!("league set to poe2scout's current league"),
    }
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = state.pricer.warm_up().await {
            log::warn!("price download for the new league failed: {e}");
        }
    });
}

/// Leagues poe2scout knows, as suggestions for the league field (one poe2scout request,
/// when the settings open). A brand-new league may be missing; the player can type it.
#[tauri::command]
pub(crate) async fn get_leagues(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<pricing::LeagueInfo>, String> {
    state.pricer.leagues().await.map_err(|e| e.to_string())
}
