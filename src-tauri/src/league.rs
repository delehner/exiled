//! The league setting: which league prices come from, always the one set. Blank = the
//! only league running now (poe.ninja's economy leagues merged with poe2scout's), picked
//! up without a restart when a new one starts (`pricing` checks the list every few
//! minutes); with two leagues running at once nothing is priced until one is set. Any
//! name can be typed, listed or not; trade searches use it even when poe2scout has no
//! prices for it yet.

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
        None => log::info!("league set to the current league"),
    }
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = state.pricer.warm_up().await {
            log::warn!("price download for the new league failed: {e}");
        }
    });
}

/// The leagues of poe.ninja and poe2scout, as suggestions for the league field (asked when
/// the settings open; poe.ninja's list is cached). A league missing there can be typed.
#[tauri::command]
pub(crate) async fn get_leagues(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<pricing::LeagueInfo>, String> {
    state.pricer.leagues().await.map_err(|e| e.to_string())
}
