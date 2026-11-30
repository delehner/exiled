//! Player settings, persisted as JSON in the app config dir (`settings.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Price normal/magic/rare items with the PoE 2 trade API. Off by default (ADR 0002).
    pub trade_enabled: bool,
    /// ± range around each mod value in trade searches, in percent (1..=50).
    pub trade_range_pct: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trade_enabled: false,
            trade_range_pct: 10,
        }
    }
}

impl Settings {
    pub fn validated(self) -> Self {
        Self {
            trade_range_pct: self.trade_range_pct.clamp(1, 50),
            ..self
        }
    }
}

pub fn path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE)
}

/// Reads the settings file; defaults when it is missing or unreadable.
pub fn load(file: &Path) -> Settings {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str::<Settings>(&text)
            .map(Settings::validated)
            .unwrap_or_else(|e| {
                log::warn!("settings file is invalid, using defaults: {e}");
                Settings::default()
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(e) => {
            log::warn!("settings file unreadable, using defaults: {e}");
            Settings::default()
        }
    }
}

/// Writes the settings atomically (temp file + rename).
pub fn save(file: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("exiled-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn serialized_shape_and_defaults() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "trade_enabled": false, "trade_range_pct": 10 })
        );
        let partial: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!(partial.trade_range_pct, 10);
    }

    #[test]
    fn range_is_clamped() {
        let s = Settings {
            trade_enabled: true,
            trade_range_pct: 0,
        }
        .validated();
        assert_eq!(s.trade_range_pct, 1);
        let s = Settings {
            trade_enabled: true,
            trade_range_pct: 90,
        }
        .validated();
        assert_eq!(s.trade_range_pct, 50);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("roundtrip");
        let file = path(&dir);
        assert_eq!(load(&file), Settings::default());
        let s = Settings {
            trade_enabled: true,
            trade_range_pct: 15,
        };
        save(&file, &s).unwrap();
        assert_eq!(load(&file), s);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(load(&file), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
