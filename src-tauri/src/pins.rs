//! The prices the player typed for stackables ("seu preço"), one per item and league, kept
//! in `price-pins.json` in the app config dir. They never leave the machine and win over
//! every price source (`Pricer::set_pin`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::State;
use crate::builds::write_atomic;

const FILE: &str = "price-pins.json";
const MAX_FILE_BYTES: u64 = 256 * 1024;

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Saved {
    pins: Vec<pricing::PricePin>,
}

pub fn load(config_dir: &Path) -> Vec<pricing::PricePin> {
    let path = config_dir.join(FILE);
    let Ok(meta) = std::fs::metadata(&path) else {
        return Vec::new();
    };
    if meta.len() > MAX_FILE_BYTES {
        log::warn!("{FILE} is too large; ignored");
        return Vec::new();
    }
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Saved>(&t).ok())
        .map(|s| s.pins)
        .unwrap_or_default()
}

fn file(state: &State) -> PathBuf {
    state.settings_file.with_file_name(FILE)
}

/// The pins of the selected league, for the price view.
#[tauri::command]
pub(crate) fn get_price_pins(state: tauri::State<'_, Arc<State>>) -> Vec<pricing::PricePin> {
    state
        .pricer
        .current_league()
        .map(|league| state.pricer.pins_of(&league))
        .unwrap_or_default()
}

/// The highest pin price (same as `PIN_MAX` in src/lib/PricePin.svelte).
const PIN_MAX: f64 = 1_000_000.0;

/// Sets (`value` a positive number up to `PIN_MAX`) or clears (`None`) the price of `name` in the selected
/// league. Local only; nothing is sent anywhere.
#[tauri::command]
pub(crate) fn set_price_pin(
    state: tauri::State<'_, Arc<State>>,
    name: String,
    value: Option<f64>,
    unit: String,
) -> Result<(), String> {
    let league = state
        .pricer
        .current_league()
        .ok_or("select a league in Settings first")?;
    let name = name.trim().to_owned();
    if name.is_empty() || name.len() > 200 {
        return Err("that item has no usable name".into());
    }
    let price = match value {
        Some(v) if v.is_finite() && v > 0.0 && v <= PIN_MAX && unit_allowed(&unit) => {
            Some((v, unit.trim().to_owned()))
        }
        Some(_) => return Err("type a price above zero, in Exalted or Divine Orbs".into()),
        None => None,
    };
    let pins = state
        .pricer
        .set_pin(&league, &name, price)
        .ok_or("too many saved prices; clear some first")?;
    let text = serde_json::to_string(&Saved { pins }).map_err(|e| e.to_string())?;
    write_atomic(&file(&state), &text).map_err(|e| format!("could not save the price: {e}"))
}

fn unit_allowed(unit: &str) -> bool {
    pricing::PIN_UNITS.contains(&unit.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exalted_and_divine_are_units_of_a_typed_price() {
        assert!(unit_allowed("Exalted Orb"));
        assert!(unit_allowed(" Divine Orb "));
        assert!(!unit_allowed("Chaos Orb"));
        assert!(!unit_allowed(""));
    }
}
