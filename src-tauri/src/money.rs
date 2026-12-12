//! Currency units for money and budgets (`pricing::units`).
//!
//! The views read the units and their poe2scout prices (`get_currency_rates`, no trade
//! request) to show amounts in the unit the player picked, and send budgets with their
//! unit: `crafting.rs` and `upgrades.rs` convert them once, with the same rates, to the
//! unit their planner works in. The unit picked in a view is remembered per view in
//! `settings.json` (`set_view_unit`); the global default is a normal setting.

use std::sync::{Arc, PoisonError};

use pricing::{CurrencyRates, UnitPrefs, UnitView};

use crate::State;

/// The units to offer and their prices (poe2scout, refreshed when stale).
#[tauri::command]
pub async fn get_currency_rates(
    state: tauri::State<'_, Arc<State>>,
) -> Result<CurrencyRates, String> {
    let state = state.inner().clone();
    let mut rates = state
        .pricer
        .currency_rates()
        .await
        .map_err(|e| e.to_string())?;
    // The trade site's item art fills the icons poe2scout lacks (runes, fragments...). Asked
    // only with the trade setting on, like every other trade request; a failure costs nothing
    // but those icons.
    if state.settings().trade_enabled
        && let Ok(extra) = state.pricer.static_icons().await
    {
        rates.fill_icons(&extra);
    }
    Ok(rates)
}

/// The default unit and the last unit of each view.
#[tauri::command]
pub fn get_unit_prefs(state: tauri::State<'_, Arc<State>>) -> UnitPrefs {
    state.settings().currency_units
}

/// Remembers the unit picked in `view` (saved in `settings.json`).
#[tauri::command]
pub async fn set_view_unit(
    state: tauri::State<'_, Arc<State>>,
    view: UnitView,
    unit: String,
) -> Result<UnitPrefs, String> {
    let state = state.inner().clone();
    let _guard = state.save_lock.lock().await;
    let mut settings = state.settings();
    settings.currency_units.views.insert(view, unit);
    settings.currency_units = settings.currency_units.sanitized();
    let file = state.settings_file.clone();
    let to_save = settings.clone();
    tauri::async_runtime::spawn_blocking(move || crate::settings::save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;
    let prefs = settings.currency_units.clone();
    *state
        .settings
        .write()
        .unwrap_or_else(PoisonError::into_inner) = settings;
    Ok(prefs)
}
