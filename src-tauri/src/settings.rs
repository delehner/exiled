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
    /// "Copy the item for me": the price-check hotkey sends one Ctrl+C to the game before
    /// reading the clipboard, only while Path of Exile 2 is the foreground window (ADR 0007).
    /// On by default; off = the player copies with Ctrl+C first.
    pub copy_item: bool,
    /// The overlay told the player once that "Copy the item for me" is on (shown after an
    /// update or a first install, until dismissed), so they know exiled presses Ctrl+C.
    pub copy_item_notice_seen: bool,
    /// Global hotkeys. Files from before configurable hotkeys have no `hotkeys` field and get
    /// the defaults (Alt+D and Alt+Shift+T are gone: they clash with game keys).
    pub hotkeys: hotkey::Hotkeys,
    /// Defaults version the hotkeys were saved under ([`hotkey::DEFAULTS_VERSION`]). Missing
    /// = 1 (ADR 0007's Ctrl+D, Ctrl+Shift+D, Ctrl+Shift+Y): those move to the ADR 0008
    /// defaults when loaded, unless the player changed them.
    #[serde(default = "legacy_defaults_version")]
    pub hotkey_defaults_version: u32,
    /// The assistant's AI provider. The player's own key (BYOK) is kept in the OS keyring,
    /// never here.
    #[serde(deserialize_with = "provider_or_default")]
    pub assistant_provider: AssistantProvider,
    /// Model id sent to the provider. The default lives here, in the settings, not in the
    /// agent code; the player can pick another one.
    pub assistant_model: String,
    /// "Let the assistant search trade": one trade search per message, only while trade
    /// pricing is on too. Off by default (ADR 0009).
    pub assistant_trade: bool,
    /// "Share level and zone with the AI provider": level, class/ascendancy and zone from
    /// the game log, only while the log is on too. Off by default (CLAUDE.md, ADR 0009).
    pub assistant_share_progress: bool,
    /// Crafting telemetry consent: off by default; changed only by the terms screen, turning
    /// it off and the deletion request (`telemetry.rs`), never by a settings save.
    pub telemetry: domain::TelemetryConsent,
}

fn legacy_defaults_version() -> u32 {
    1
}

/// AI providers the assistant can use. Anthropic first; others come later behind the
/// same `agent::LlmProvider` trait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistantProvider {
    #[default]
    Anthropic,
}

/// An unknown provider in the file (e.g. written by a newer version) falls back to the
/// default instead of making the whole file invalid.
fn provider_or_default<'de, D>(deserializer: D) -> Result<AssistantProvider, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// Model used until the player picks another: Claude Sonnet 5.5, the best mix of speed
/// and reasoning in Anthropic's model list (the settings also suggest Haiku 5.5 and
/// Opus 5.5).
pub const DEFAULT_ASSISTANT_MODEL: &str = "claude-sonnet-5-5";
const MAX_MODEL_LEN: usize = 100;

/// A model id as the provider names it: ASCII letters, digits and `-._:@/`, at most
/// [`MAX_MODEL_LEN`] characters.
fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= MAX_MODEL_LEN
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._:@/".contains(c))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trade_enabled: false,
            trade_range_pct: 10,
            log_enabled: false,
            log_path: None,
            league: None,
            copy_item: true,
            copy_item_notice_seen: false,
            hotkeys: hotkey::Hotkeys::default(),
            hotkey_defaults_version: hotkey::DEFAULTS_VERSION,
            assistant_provider: AssistantProvider::Anthropic,
            assistant_model: DEFAULT_ASSISTANT_MODEL.to_string(),
            assistant_trade: false,
            assistant_share_progress: false,
            telemetry: domain::TelemetryConsent::default(),
        }
    }
}

impl Settings {
    /// Range clamped, blank log path = auto, blank league = poe2scout's current. Hotkeys are left as they are: the UI path checks
    /// them with [`hotkey::Hotkeys::check`] and the file path with [`Settings::loaded`].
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
            assistant_model: Some(self.assistant_model.trim())
                .filter(|m| valid_model(m))
                .unwrap_or(DEFAULT_ASSISTANT_MODEL)
                .to_owned(),
            ..self
        }
    }

    /// [`Settings::validated`] for settings coming from the UI, with the hotkeys in canonical
    /// form. A hotkey that fails [`hotkey::Hotkeys::check`] refuses the whole save, with the
    /// message the settings show.
    pub fn validated_from_ui(self) -> Result<Self, String> {
        let model = self.assistant_model.trim();
        if !model.is_empty() && !valid_model(model) {
            return Err(format!(
                "assistant model: use the id the provider gives (letters, digits and -._:@/, \
                 at most {MAX_MODEL_LEN} characters)"
            ));
        }
        let checked = self.hotkeys.check();
        if let Some(problem) = checked.first_error() {
            return Err(format!(
                "{} hotkey: {}",
                problem.action.label(),
                problem.message
            ));
        }
        Ok(Self {
            hotkeys: checked.hotkeys,
            // Hotkeys saved from the UI are the player's choice under the current defaults.
            hotkey_defaults_version: hotkey::DEFAULTS_VERSION,
            ..self.validated()
        })
    }

    /// [`Settings::validated`] for settings read from disk: hotkeys still on the defaults of
    /// an older version move to the current ones, then unusable ones go back to their
    /// defaults (or off). Each change is logged.
    fn loaded(self) -> Self {
        let migrated = self.hotkeys.migrate_defaults(self.hotkey_defaults_version);
        if migrated != self.hotkeys {
            log::info!(
                "settings: hotkeys moved to the new defaults: {:?} -> {:?}",
                self.hotkeys,
                migrated
            );
        }
        let (hotkeys, notes) = migrated.sanitized();
        for note in notes {
            log::warn!("settings: {note}");
        }
        Self {
            hotkeys,
            hotkey_defaults_version: hotkey::DEFAULTS_VERSION,
            ..self.validated()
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
            .map(Settings::loaded)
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
                "league": null,
                "copy_item": true,
                "copy_item_notice_seen": false,
                "hotkeys": {
                    "price_check": "F2",
                    "toggle_overlay": "F3",
                    "click_through": "F4"
                },
                "hotkey_defaults_version": 2,
                "assistant_provider": "anthropic",
                "assistant_model": "claude-sonnet-5-5",
                "assistant_trade": false,
                "assistant_share_progress": false,
                "telemetry": {
                    "enabled": false,
                    "accepted_version": null,
                    "data_types": [],
                    "accepted_at": null,
                    "install_id": null
                }
            })
        );
        let partial: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!(partial.trade_range_pct, 10);
    }

    #[test]
    fn file_from_before_configurable_hotkeys_gets_the_defaults() {
        let dir = temp_dir("migration");
        let file = path(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"trade_enabled":true,"trade_range_pct":15,"log_enabled":false,"log_path":null}"#,
        )
        .unwrap();
        let s = load(&file);
        assert!(s.trade_enabled);
        assert_eq!(s.trade_range_pct, 15);
        assert!(s.copy_item);
        assert!(!s.copy_item_notice_seen, "the update shows the notice once");
        assert_eq!(s.hotkeys, hotkey::Hotkeys::default());
        assert_eq!(
            s.league, None,
            "no league field = poe2scout's current league"
        );
        assert_eq!(
            s.telemetry.state(),
            domain::TelemetryState::Off,
            "no telemetry field = off"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_settings_with_a_bad_hotkey_are_refused() {
        let bad = Settings {
            hotkeys: hotkey::Hotkeys {
                price_check: Some("Ctrl+V".into()),
                ..hotkey::Hotkeys::default()
            },
            ..Settings::default()
        };
        assert_eq!(
            bad.validated_from_ui().unwrap_err(),
            "price check hotkey: Ctrl+V pastes (chat, stash search); pick another"
        );
        let ok = Settings {
            hotkeys: hotkey::Hotkeys {
                price_check: Some("alt + keys".into()),
                ..hotkey::Hotkeys::default()
            },
            ..Settings::default()
        };
        assert_eq!(
            ok.validated_from_ui()
                .unwrap()
                .hotkeys
                .price_check
                .as_deref(),
            Some("Alt+S")
        );
    }

    #[test]
    fn old_default_hotkeys_move_to_the_new_defaults_custom_ones_stay() {
        let dir = temp_dir("old-defaults");
        let file = path(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"hotkeys":{"price_check":"Ctrl+D","toggle_overlay":"Alt+Y","click_through":"Ctrl+Shift+Y"}}"#,
        )
        .unwrap();
        let s = load(&file);
        assert_eq!(s.hotkeys.price_check.as_deref(), Some("F2"));
        assert_eq!(s.hotkeys.toggle_overlay.as_deref(), Some("Alt+Y"));
        assert_eq!(s.hotkeys.click_through.as_deref(), Some("F4"));
        assert_eq!(s.hotkey_defaults_version, hotkey::DEFAULTS_VERSION);
        // Chosen again after the update (saved with the current version): kept.
        std::fs::write(
            &file,
            r#"{"hotkeys":{"price_check":"Ctrl+D"},"hotkey_defaults_version":2}"#,
        )
        .unwrap();
        assert_eq!(load(&file).hotkeys.price_check.as_deref(), Some("Ctrl+D"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unusable_hotkeys_in_the_file_fall_back() {
        let dir = temp_dir("hotkeys");
        let file = path(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"copy_item":false,"hotkeys":{"price_check":"Ctrl+C","toggle_overlay":null,"click_through":"alt+keyy"}}"#,
        )
        .unwrap();
        let s = load(&file);
        assert!(!s.copy_item);
        assert_eq!(s.hotkeys.price_check.as_deref(), Some("F2"));
        assert_eq!(s.hotkeys.toggle_overlay, None);
        assert_eq!(s.hotkeys.click_through.as_deref(), Some("Alt+Y"));
        let _ = std::fs::remove_dir_all(&dir);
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
    fn league_from_the_ui_is_trimmed() {
        let s = Settings {
            league: Some("  Dawn of the Hunt ".into()),
            ..Settings::default()
        }
        .validated_from_ui()
        .unwrap();
        assert_eq!(s.league.as_deref(), Some("Dawn of the Hunt"));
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
    fn assistant_opt_ins_are_off_and_old_files_get_them_off() {
        let s: Settings =
            serde_json::from_str(r#"{"trade_enabled":true,"log_enabled":true}"#).unwrap();
        assert!(!s.assistant_trade);
        assert!(!s.assistant_share_progress);
        assert_eq!(s.assistant_model, DEFAULT_ASSISTANT_MODEL);
        assert_eq!(s.assistant_provider, AssistantProvider::Anthropic);
        // An unknown provider (a newer version) keeps the rest of the file.
        let s: Settings =
            serde_json::from_str(r#"{"trade_enabled":true,"assistant_provider":"other"}"#).unwrap();
        assert!(s.trade_enabled);
        assert_eq!(s.assistant_provider, AssistantProvider::Anthropic);
    }

    #[test]
    fn assistant_model_is_checked() {
        let with = |m: &str| Settings {
            assistant_model: m.into(),
            ..Settings::default()
        };
        assert_eq!(
            with("  claude-opus-5-5 ")
                .validated_from_ui()
                .unwrap()
                .assistant_model,
            "claude-opus-5-5"
        );
        assert_eq!(
            with("   ").validated_from_ui().unwrap().assistant_model,
            DEFAULT_ASSISTANT_MODEL,
            "blank = the default"
        );
        assert!(with("claude sonnet").validated_from_ui().is_err());
        assert!(with(&"x".repeat(101)).validated_from_ui().is_err());
        // From the file: a bad id falls back to the default instead of failing.
        assert_eq!(
            with("<script>").validated().assistant_model,
            DEFAULT_ASSISTANT_MODEL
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
            copy_item: false,
            copy_item_notice_seen: true,
            hotkeys: hotkey::Hotkeys {
                price_check: Some("Alt+S".into()),
                toggle_overlay: None,
                click_through: Some("F6".into()),
            },
            hotkey_defaults_version: hotkey::DEFAULTS_VERSION,
            assistant_provider: AssistantProvider::Anthropic,
            assistant_model: "claude-haiku-5-5".into(),
            assistant_trade: true,
            assistant_share_progress: true,
            telemetry: domain::TelemetryConsent::accept(
                "2026-12-11T00:00:00Z".into(),
                "0123456789abcdef0123456789abcdef".into(),
            ),
        };
        save(&file, &s).unwrap();
        assert_eq!(load(&file), s);
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(load(&file), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
