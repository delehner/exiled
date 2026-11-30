//! Vendor helper: the search string for the game's vendor window and the "For your build"
//! verdict on a checked item (`upgrades::vendor`).
//!
//! Policy (CLAUDE.md, ADR 0007): nothing here sends input to the game or reads the
//! clipboard. The string goes to the clipboard only on the player's "Copy" click (one
//! write of our own text); the player pastes it in the game, or, with the opt-in vendor
//! search hotkey on, `vendor_hotkey.rs` does that once per manual press. The verdict reuses the item
//! of the last price check (`last_check`, no new Ctrl+C) and the build in memory; no trade
//! search. Item levels come from the crafting planner: the view's search loads the league
//! data like the Upgrades view does, the verdict and the agent only use it once loaded.

use std::sync::Arc;
use std::sync::PoisonError;

use domain::{BuildProfile, BuildVerdict, CraftBase, VendorPreset, VendorSearch};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;
use upgrades::vendor::{self, SEARCH_LIMIT};

use crate::State;

/// The search for `preset` without the terms in `off`. Loads the crafting data the first
/// time for the crafting preset (the item levels), as the Upgrades view does.
#[tauri::command]
pub async fn vendor_search(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    preset: VendorPreset,
    off: Vec<String>,
) -> Result<VendorSearch, String> {
    let state = state.inner().clone();
    search(&app, &state, preset, off).await
}

/// Builds the same search and writes it to the clipboard, on the player's click. Never
/// typed into the game; the player pastes it in the vendor's search box.
#[tauri::command]
pub async fn copy_vendor_search(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    preset: VendorPreset,
    off: Vec<String>,
) -> Result<VendorSearch, String> {
    let state = state.inner().clone();
    let search = search(&app, &state, preset, off).await?;
    if search.text.is_empty() {
        return Err("Nothing to copy: no term is included".into());
    }
    app.clipboard()
        .write_text(search.text.clone())
        .map_err(|e| format!("could not copy the search: {e}"))?;
    Ok(search)
}

/// The preset and the turned-off terms the player chose in the Vendor section, which the
/// vendor search hotkey fills the game with. In memory: a restart goes back to the default,
/// "Upgrades for my build" with every term on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub preset: VendorPreset,
    pub off: Vec<String>,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            preset: VendorPreset::Upgrades,
            off: Vec::new(),
        }
    }
}

/// The Vendor section tells the backend what the player picked, so the hotkey uses the
/// same search. No input is sent and nothing is read.
#[tauri::command]
pub fn set_vendor_selection(
    state: tauri::State<'_, Arc<State>>,
    preset: VendorPreset,
    off: Vec<String>,
) {
    *state
        .vendor_selection
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Selection { preset, off };
}

/// The text of one hotkey press: the player's last selection (or the default) for the
/// build in memory. Item levels only from a planner already loaded: a press never loads
/// data.
pub async fn hotkey_text(state: &Arc<State>) -> hotkey::press::Text {
    use hotkey::press::Text;
    let selection = state
        .vendor_selection
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let profile = match state.builds.profile_and_cost().await {
        Ok(Some((profile, _))) => profile,
        Ok(None) => return Text::NoBuild,
        Err(e) => {
            log::warn!("vendor hotkey: could not read the build: {e}");
            return Text::NoBuild;
        }
    };
    let planner = crate::crafting::loaded_planner(state);
    let search = tauri::async_runtime::spawn_blocking(move || {
        let bases = match selection.preset {
            VendorPreset::CraftingBases => bases(&profile, planner.as_deref()),
            VendorPreset::Upgrades => Vec::new(),
        };
        vendor::vendor_search(
            Some(&profile),
            selection.preset,
            &bases,
            &selection.off,
            SEARCH_LIMIT,
        )
    })
    .await;
    match search {
        Ok(search) if !search.text.is_empty() => Text::Ready(search.text),
        Ok(_) => Text::Empty,
        Err(e) => {
            log::warn!("vendor hotkey: could not build the search: {e}");
            Text::Empty
        }
    }
}

/// "For your build" for the last checked item: memory only (the build, `last_check`, the
/// planner if loaded). `None` without a build, without a check, or for non-gear items.
#[tauri::command]
pub async fn get_build_verdict(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Option<BuildVerdict>, String> {
    let state = state.inner().clone();
    let Some(checked) = state.last_check() else {
        return Ok(None);
    };
    let Some((profile, _)) = state.builds.profile_and_cost().await? else {
        return Ok(None);
    };
    let planner = crate::crafting::loaded_planner(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let bases = bases(&profile, planner.as_deref());
        vendor::verdict(&profile, &checked, &bases)
    })
    .await
    .map_err(|e| format!("could not check the item for the build: {e}"))
}

/// The agent's `vendor_search_string`: the view's search with every term on, item levels
/// only from a planner already loaded (the tool is local).
pub async fn search_for_agent(
    state: &Arc<State>,
    preset: Option<VendorPreset>,
) -> Result<domain::ToolOutput, domain::ToolError> {
    let profile = state
        .builds
        .profile_and_cost()
        .await
        .map_err(|message| domain::ToolError::Failed { message })?
        .ok_or(domain::ToolError::NoBuild)?
        .0;
    let preset = preset.unwrap_or(VendorPreset::Upgrades);
    let planner = crate::crafting::loaded_planner(state);
    let search = tauri::async_runtime::spawn_blocking(move || {
        let bases = match preset {
            VendorPreset::CraftingBases => bases(&profile, planner.as_deref()),
            VendorPreset::Upgrades => Vec::new(),
        };
        vendor::vendor_search(Some(&profile), preset, &bases, &[], SEARCH_LIMIT)
    })
    .await
    .map_err(|e| domain::ToolError::Failed {
        message: format!("could not build the search: {e}"),
    })?;
    Ok(domain::ToolOutput::VendorSearchString(Box::new(search)))
}

async fn search(
    app: &AppHandle,
    state: &Arc<State>,
    preset: VendorPreset,
    off: Vec<String>,
) -> Result<VendorSearch, String> {
    let profile = state.builds.profile_and_cost().await?.map(|(p, _)| p);
    if preset == VendorPreset::CraftingBases
        && profile.is_some()
        && let Some(rates) = state.pricer.rates_snapshot().await
        && let Err(e) =
            crate::crafting::ensure_planner(app, state, domain::Rates::league(rates.as_ref())).await
    {
        log::warn!("vendor search without item levels: {e}");
    }
    let planner = crate::crafting::loaded_planner(state);
    tauri::async_runtime::spawn_blocking(move || {
        let bases = match (&profile, preset) {
            (Some(p), VendorPreset::CraftingBases) => bases(p, planner.as_deref()),
            _ => Vec::new(),
        };
        vendor::vendor_search(profile.as_ref(), preset, &bases, &off, SEARCH_LIMIT)
    })
    .await
    .map_err(|e| format!("could not build the search: {e}"))
}

/// The build's crafting bases, item levels from the planner's mapping of each slot's
/// target (`None` without a planner or when the data has none of the slot's stats).
fn bases(profile: &BuildProfile, planner: Option<&::crafting::EnginePlanner>) -> Vec<CraftBase> {
    vendor::crafting_bases(profile, |target| {
        planner
            // The lowest item level that rolls the wanted tiers, not the PoB item's own.
            .and_then(|p| {
                let lowest = domain::CraftTarget {
                    min_item_level: None,
                    ..target.clone()
                };
                p.map_target(&lowest, 0).ok()
            })
            .map(|m| m.item_level)
    })
}
