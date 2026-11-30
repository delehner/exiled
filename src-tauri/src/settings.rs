//! Player settings, persisted as JSON in the app config dir (`settings.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Price normal/magic/rare items with the PoE 2 trade API. Off by default (ADR 0002).
    pub trade_enabled: bool,
    /// ± range around each mod value in trade searches, in percent (1..=50).
    pub trade_range_pct: u8,
    /// Read the game log (`Client.txt`) for the current level and zone. Off by default:
    /// the player turns it on knowing what is read (policy, CLAUDE.md).
    pub log_enabled: bool,
    /// `Client.txt` set by the player; `None` = look in the default Steam and standalone
    /// locations.
    pub log_path: Option<String>,
    /// League to price in, as poe2scout and the trade site name it; `None` = poe2scout's
    /// current league. For the first hours of a new league, before poe2scout marks it
    /// current.
    pub league: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trade_enabled: false,
            trade_range_pct: 10,
            log_enabled: false,
            log_path: None,
            league: None,
        }
    }
}

impl Settings {
    pub fn validated(self) -> Self {
        Self {
            trade_range_pct: self.trade_range_pct.clamp(1, 50),
            log_path: self
                .log_path
                .map(|p| p.trim().trim_matches('"').trim().to_owned())
                .filter(|p| !p.is_empty()),
            league: self
                .league
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty()),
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
            serde_json::json!({
                "trade_enabled": false,
                "trade_range_pct": 10,
                "log_enabled": false,
                "log_path": null,
                "league": null
            })
        );
        let partial: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!(partial.trade_range_pct, 10);
    }

    #[test]
    fn range_is_clamped() {
        let s = Settings {
            trade_enabled: true,
            trade_range_pct: 0,
            ..Settings::default()
        }
        .validated();
        assert_eq!(s.trade_range_pct, 1);
        let s = Settings {
            trade_enabled: true,
            trade_range_pct: 90,
            ..Settings::default()
        }
        .validated();
        assert_eq!(s.trade_range_pct, 50);
    }

    #[test]
    fn log_path_is_trimmed_and_blank_means_auto() {
        let with = |p: &str| {
            Settings {
                log_path: Some(p.into()),
                ..Settings::default()
            }
            .validated()
            .log_path
        };
        assert_eq!(with("   "), None);
        assert_eq!(
            with(r#" "C:\PoE2\logs\Client.txt" "#).as_deref(),
            Some(r"C:\PoE2\logs\Client.txt")
        );
    }

    #[test]
    fn league_is_trimmed_and_blank_means_current() {
        let with = |l: &str| {
            Settings {
                league: Some(l.into()),
                ..Settings::default()
            }
            .validated()
            .league
        };
        assert_eq!(with(" \t "), None);
        assert_eq!(
            with("  Dawn of the Hunt ").as_deref(),
            Some("Dawn of the Hunt")
        );
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("roundtrip");
        let file = path(&dir);
        assert_eq!(load(&file), Settings::default());
        let s = Settings {
            trade_enabled: true,
            trade_range_pct: 15,
            log_enabled: true,
            log_path: Some(r"D:\Games\Path of Exile 2\logs\Client.txt".into()),
            league: Some("Dawn of the Hunt".into()),
        };
        save(&file, &s).unwrap();
        assert_eq!(load(&file), s);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(load(&file), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
