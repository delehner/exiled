//! Player settings, persisted as JSON in the app config dir (`settings.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Price normal/magic/rare (and unique) items with the PoE 2 trade API: one search and
    /// one fetch per press, behind the trade client's rate limits. On by default since 1.0.2
    /// (change `default-on-log-and-pricing`); the player turns it off in Settings › Privacy.
    pub trade_enabled: bool,
    /// ± range around each mod value in trade searches, in percent (1..=50).
    pub trade_range_pct: u8,
    /// Read the game log (`Client.txt`) for the current level and zone: opened read-only with
    /// shared access, never copied, nothing from it leaves the machine (policy, CLAUDE.md).
    /// On by default since 1.0.2 (change `default-on-log-and-pricing`); the settings say
    /// what is read, and the player turns it off there.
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
    /// "When I press the price-check hotkey": the key copies and selects the item and, by
    /// default, checks its price; the other two run one more action on the press and are
    /// off by default. None of them takes the press away from the item view: the 1.0
    /// `hotkey_open_craft` (open the craft screen on the press) is gone, and a file that
    /// still has it loads with the field ignored (change f2-item-overview).
    ///
    /// Check the price (one trade search and fetch, or the poe2scout lookup). On by default
    /// since 1.0.2 (change `default-on-log-and-pricing`).
    pub hotkey_check_price: bool,
    /// Show the trade listings (the same search as the price).
    pub hotkey_show_listings: bool,
    /// Set the copied currency stack's count in Wealth.
    pub hotkey_update_wealth: bool,
    /// A copied stack is added to the Wealth count instead of replacing it (the stack in
    /// one stash cell is only part of the total).
    pub wealth_add_stacks: bool,
    /// "Vendor search hotkey": one press, with Path of Exile 2 in front, fills the game's
    /// search box with the vendor search (Ctrl+F, Ctrl+A, Ctrl+V once, clipboard restored;
    /// `vendor_hotkey.rs`). Off by default; its key is `hotkeys.vendor_search`.
    pub vendor_hotkey: bool,
    /// What the price-check hotkey (F2, "Select item") opens: the mini HUD's badge near the
    /// cursor (default, `hud.rs`) or the full overlay. An unknown value reads as the default.
    #[serde(deserialize_with = "f2_opens_or_default")]
    pub f2_opens: F2Opens,
    /// "Inventory icons": while Path of Exile 2 runs, the inventory key (observed, never
    /// taken or sent: `inventory.rs`) shows the mini HUD's arrow and price on the inventory
    /// cells of the items pressed with F2 this session. On by default.
    pub inventory_icons: bool,
    /// The values of the equipped items (the icons over the inventory's equipment slots)
    /// are shown; the equipped values hotkey (`hotkeys.gear_values`, default F10) flips it
    /// (change `gear-equipped-only`). Only that hotkey changes it, never a settings save.
    /// On by default.
    pub show_gear_values: bool,
    /// "Active guide" (change `active-guide`): short prompts in the mini HUD from what the
    /// game log shows (zone, level, reminders, maps). Needs **Read game log** on. On by
    /// default, each category too.
    pub active_guide: ActiveGuideSettings,
    /// The active guide's window (change `guide-window`): layout, where the player left it
    /// and the panel's height, relative to the game. Only the window's own controls change
    /// it (`hud.rs`), never a settings save.
    pub guide_window: domain::guide_window::GuideWindow,
    /// The game's inventory key ([`hotkey::watch::canonical`]); an unusable one reads as `I`.
    pub inventory_key: String,
    /// The player's inventory calibrations, one per game client size. Only the calibration
    /// commands change them, never a settings save.
    pub inventory_calibration: Vec<domain::inventory::Calibration>,
    /// Global hotkeys. Files from before configurable hotkeys have no `hotkeys` field and get
    /// the defaults (Alt+D and Alt+Shift+T are gone: they clash with game keys).
    pub hotkeys: hotkey::Hotkeys,
    /// Defaults version the hotkeys were saved under ([`hotkey::DEFAULTS_VERSION`]). Missing
    /// = 1 (ADR 0007's Ctrl+D, Ctrl+Shift+D, Ctrl+Shift+Y): those move to the ADR 0008
    /// defaults when loaded, unless the player changed them.
    #[serde(default = "legacy_defaults_version")]
    pub hotkey_defaults_version: u32,
    /// Defaults version the rest of the settings were saved under ([`DEFAULTS_VERSION`]).
    /// Missing = 0 (before 1.0.2): the file cannot tell a setting the player never touched
    /// from one turned off, so loading it turns the game log and the automatic price check
    /// (trade site included) on once ([`Settings::migrate_defaults`]); the file is written
    /// back with the current version and the player's choices stand from then on.
    #[serde(default)]
    pub defaults_version: u32,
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
    /// "Share passive changes with the AI provider": the names of the last passives
    /// allocated or refunded and the live passive tree, from the game log, only while the
    /// log is on too. A separate consent from the one above; off by default (CLAUDE.md).
    pub assistant_share_passives: bool,
    /// Crafting telemetry consent: off by default; changed only by the terms screen, turning
    /// it off and the deletion request (`telemetry.rs`), never by a settings save.
    pub telemetry: domain::TelemetryConsent,
    /// UI scale of the overlay, in percent ([`UI_SCALE_MIN`]..=[`UI_SCALE_MAX`]), for
    /// readable text on 1440p and 4K screens.
    pub ui_scale_pct: u16,
    /// Text size of the overlay, in percent of the base ([`TEXT_SIZES`]): scales the root
    /// font-size, so only text and what is sized in rem grows, applied live by the UI.
    pub text_size_pct: u16,
    /// Where the player left the overlay window (`None` = the default place). Saved by the
    /// app when the window is moved or resized (`overlay.rs`), never by a settings save.
    pub window: Option<WindowGeometry>,
    /// Show the launcher button (a small always-on-top button that shows or hides the
    /// overlay). On by default.
    pub launcher_enabled: bool,
    /// Where the player left the launcher (`None` = the default place); only its position
    /// is used. Saved by the app, like `window`.
    pub launcher_position: Option<WindowGeometry>,
    /// "Start with Windows": the app starts with Windows in the tray and waits for Path of
    /// Exile 2 (`lifecycle.rs`). On by default, also for files from before it; once the
    /// player turns it off, it stays off.
    pub start_with_windows: bool,
    /// Currency units for money and budgets: the global default (Settings) and the last
    /// unit picked in each view (saved by `set_view_unit`, never by a settings save).
    /// Files from before units get the defaults (divines; the Craft budget in exalted, as
    /// it was).
    pub currency_units: pricing::UnitPrefs,
    /// Language of the overlay (a BCP 47 tag from [`UI_LANGUAGES`]); `None` = the system's,
    /// English when the system's is not one of them. Read by the UI.
    pub ui_language: Option<String>,
    /// Language of the game client whose item text the price check reads; `None` = auto
    /// (English, or the language the text is in). Picks the dictionary to download at start.
    /// An unknown value (a newer version's) reads as auto.
    #[serde(deserialize_with = "language_or_auto")]
    pub game_language: Option<item_parser::ClientLanguage>,
    /// The loot filter's folder and flags (`filter.rs`). Only the filter commands change
    /// it, never a settings save.
    pub loot_filter: LootFilterSettings,
}

/// What the price-check hotkey opens (change `mini-hud`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum F2Opens {
    /// The badge in the mini HUD; the overlay opens on its click or on the show/hide key.
    #[default]
    Mini,
    /// The full overlay, as before the mini HUD.
    Overlay,
}

fn f2_opens_or_default<'de, D>(deserializer: D) -> Result<F2Opens, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// Longest folder path kept from the file.
/// The active guide's settings (change `active-guide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActiveGuideSettings {
    pub enabled: bool,
    /// The step of the zone entered (and the next zone, in town).
    pub zone: bool,
    /// Passive point and the build's gems on a level up.
    pub level: bool,
    /// Trial, reward, skipped zone, waypoint and idle-in-town reminders.
    pub reminders: bool,
    /// Notes of the endgame map or content area entered.
    pub maps: bool,
    /// The same prompt does not come back for this long, in seconds (30..=900).
    pub cooldown_secs: u16,
}

impl Default for ActiveGuideSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            zone: true,
            level: true,
            reminders: true,
            maps: true,
            cooldown_secs: guide::active::DEFAULT_COOLDOWN_SECS as u16,
        }
    }
}

impl ActiveGuideSettings {
    fn validated(self) -> Self {
        Self {
            cooldown_secs: self.cooldown_secs.clamp(
                guide::active::MIN_COOLDOWN_SECS as u16,
                guide::active::MAX_COOLDOWN_SECS as u16,
            ),
            ..self
        }
    }

    /// The guide's configuration.
    pub fn config(&self) -> guide::active::Config {
        guide::active::Config {
            zone: self.zone,
            level: self.level,
            reminders: self.reminders,
            maps: self.maps,
            cooldown_secs: u64::from(self.cooldown_secs),
            ..guide::active::Config::default()
        }
    }
}

const MAX_FOLDER_LEN: usize = 1024;

/// The loot filter's settings (change `loot-filter`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LootFilterSettings {
    /// The item filter folder the player confirmed; `None` until then, and nothing is
    /// listed or read without it.
    pub folder: Option<String>,
    /// Compose with `Import "<original>"` instead of a copy of the original. Off by
    /// default and not in the UI: it is turned on by hand in `settings.json` once `Import`
    /// is verified in the game (`docs/launch-day.md`).
    pub import_mode: bool,
}

impl LootFilterSettings {
    fn validated(self) -> Self {
        Self {
            folder: self
                .folder
                .map(|f| f.trim().to_owned())
                .filter(|f| !f.is_empty() && f.len() <= MAX_FOLDER_LEN),
            ..self
        }
    }
}

/// Languages the overlay is translated to (`src/lib/i18n/`).
pub const UI_LANGUAGES: [&str; 7] = ["en", "pt-BR", "es", "ru", "zh-CN", "ja", "ko"];

/// A window's outer position and size, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Largest window side kept from the file; bigger values are treated as corrupt.
const MAX_WINDOW_SIDE: u32 = 16_384;

impl WindowGeometry {
    fn usable(&self) -> bool {
        (1..=MAX_WINDOW_SIDE).contains(&self.width) && (1..=MAX_WINDOW_SIDE).contains(&self.height)
    }
}

pub const UI_SCALE_MIN: u16 = 90;
pub const UI_SCALE_MAX: u16 = 150;
/// The "Text size" steps (percent); 100 is the default.
pub const TEXT_SIZES: [u16; 4] = [90, 100, 115, 130];

/// The step of [`TEXT_SIZES`] closest to `pct` (the lower one on a tie).
fn nearest_text_size(pct: u16) -> u16 {
    TEXT_SIZES
        .into_iter()
        .min_by_key(|s| s.abs_diff(pct))
        .unwrap_or(100)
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

fn language_or_auto<'de, D>(
    deserializer: D,
) -> Result<Option<item_parser::ClientLanguage>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok().flatten())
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
            trade_enabled: true,
            trade_range_pct: 10,
            log_enabled: true,
            log_path: None,
            league: None,
            copy_item: true,
            copy_item_notice_seen: false,
            hotkey_check_price: true,
            hotkey_show_listings: false,
            hotkey_update_wealth: false,
            wealth_add_stacks: false,
            vendor_hotkey: false,
            f2_opens: F2Opens::Mini,
            inventory_icons: true,
            show_gear_values: true,
            active_guide: ActiveGuideSettings::default(),
            guide_window: domain::guide_window::GuideWindow::default(),
            inventory_key: hotkey::watch::DEFAULT_INVENTORY_KEY.into(),
            inventory_calibration: Vec::new(),
            hotkeys: hotkey::Hotkeys::default(),
            hotkey_defaults_version: hotkey::DEFAULTS_VERSION,
            defaults_version: DEFAULTS_VERSION,
            assistant_provider: AssistantProvider::Anthropic,
            assistant_model: DEFAULT_ASSISTANT_MODEL.to_string(),
            assistant_trade: false,
            assistant_share_progress: false,
            assistant_share_passives: false,
            telemetry: domain::TelemetryConsent::default(),
            ui_scale_pct: 100,
            text_size_pct: 100,
            window: None,
            launcher_enabled: true,
            launcher_position: None,
            start_with_windows: true,
            currency_units: pricing::UnitPrefs::default(),
            ui_language: None,
            game_language: None,
            loot_filter: LootFilterSettings::default(),
        }
    }
}

/// The settings' defaults version ([`Settings::defaults_version`]): 1 = 1.0.2, the game log
/// and the automatic price check (trade site included) on by default.
pub const DEFAULTS_VERSION: u32 = 1;

impl Settings {
    /// Settings saved under an older defaults version get the new defaults once: before
    /// 1.0.2 (version 0) the game log and the automatic price check were off by default, and
    /// the file has no way to tell "never chosen" from "turned off", so they are turned on
    /// (change `default-on-log-and-pricing`). The current version afterwards. `true` when it
    /// changed something.
    pub fn migrate_defaults(&mut self) -> bool {
        if self.defaults_version >= DEFAULTS_VERSION {
            return false;
        }
        let before = (
            self.log_enabled,
            self.hotkey_check_price,
            self.trade_enabled,
        );
        self.log_enabled = true;
        self.hotkey_check_price = true;
        self.trade_enabled = true;
        self.defaults_version = DEFAULTS_VERSION;
        before != (true, true, true)
    }

    /// The equipped values hotkey's change (change `gear-equipped-only`): the values flip,
    /// shown <-> hidden, and nothing else changes.
    pub fn with_gear_values_toggled(self) -> Self {
        Self {
            show_gear_values: !self.show_gear_values,
            ..self
        }
    }

    /// The hotkeys to register: the vendor search only while its setting is on.
    pub fn registered_hotkeys(&self) -> hotkey::Hotkeys {
        self.hotkeys.registered(self.vendor_hotkey)
    }

    /// Range and UI scale clamped, unusable window places dropped, blank log path = auto,
    /// blank league = poe2scout's current. Hotkeys are left as they are: the UI path checks
    /// them with [`hotkey::Hotkeys::check`] and the file path with [`Settings::loaded`].
    pub fn validated(self) -> Self {
        Self {
            trade_range_pct: self.trade_range_pct.clamp(1, 50),
            ui_scale_pct: self.ui_scale_pct.clamp(UI_SCALE_MIN, UI_SCALE_MAX),
            text_size_pct: nearest_text_size(self.text_size_pct),
            window: self.window.filter(WindowGeometry::usable),
            launcher_position: self.launcher_position.filter(WindowGeometry::usable),
            log_path: self
                .log_path
                .map(|p| p.trim().trim_matches('"').trim().to_owned())
                .filter(|p| !p.is_empty()),
            league: self
                .league
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty()),
            currency_units: self.currency_units.sanitized(),
            loot_filter: self.loot_filter.validated(),
            active_guide: self.active_guide.validated(),
            guide_window: self.guide_window.sanitized(),
            inventory_key: hotkey::watch::canonical(&self.inventory_key)
                .unwrap_or_else(|| hotkey::watch::DEFAULT_INVENTORY_KEY.into()),
            ui_language: self
                .ui_language
                .filter(|l| UI_LANGUAGES.contains(&l.as_str())),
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
            // So are the other settings: no migration turns them on again.
            defaults_version: DEFAULTS_VERSION,
            ..self.validated()
        })
    }

    /// [`Settings::validated`] for settings read from disk: hotkeys still on the defaults of
    /// an older version move to the current ones, then unusable ones go back to their
    /// defaults (or off). Each change is logged.
    fn loaded(mut self) -> Self {
        if self.migrate_defaults() {
            log::info!(
                "settings: 1.0.2 defaults applied once: game log, automatic price check and \
                 trade pricing on"
            );
        }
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

/// Reads the settings file; defaults when it is missing or unreadable. A file from before
/// the current defaults version is written back once migrated
/// ([`Settings::migrate_defaults`]), so the one-time change is never applied again over a
/// choice the player makes later.
pub fn load(file: &Path) -> Settings {
    match std::fs::read_to_string(file) {
        Ok(text) => match serde_json::from_str::<Settings>(&text) {
            Ok(read) => {
                let older = read.defaults_version < DEFAULTS_VERSION;
                let loaded = read.loaded();
                if older && let Err(e) = save(file, &loaded) {
                    log::warn!("settings: could not save the migrated settings: {e}");
                }
                loaded
            }
            Err(e) => {
                log::warn!("settings file is invalid, using defaults: {e}");
                Settings::default()
            }
        },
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
                "trade_enabled": true,
                "trade_range_pct": 10,
                "log_enabled": true,
                "log_path": null,
                "league": null,
                "copy_item": true,
                "copy_item_notice_seen": false,
                "hotkey_check_price": true,
                "hotkey_show_listings": false,
                "hotkey_update_wealth": false,
                "wealth_add_stacks": false,
                "vendor_hotkey": false,
                "f2_opens": "mini",
                "inventory_icons": true,
                "show_gear_values": true,
                "inventory_key": "I",
                "inventory_calibration": [],
                "hotkeys": {
                    "price_check": "F2",
                    "toggle_overlay": "F3",
                    "click_through": "F4",
                    "vendor_search": "F6",
                    "gear_values": "F10",
                    "zone_guide": "F7",
                    "pick_character": "Shift+F3"
                },
                "active_guide": {
                    "enabled": true,
                    "zone": true,
                    "level": true,
                    "reminders": true,
                    "maps": true,
                    "cooldown_secs": 90
                },
                "guide_window": {
                    "layout": "horizontal",
                    "horizontal": null,
                    "vertical": null,
                    "vertical_height": null
                },
                "hotkey_defaults_version": 2,
                "defaults_version": 1,
                "assistant_provider": "anthropic",
                "assistant_model": "claude-sonnet-5-5",
                "assistant_trade": false,
                "assistant_share_progress": false,
                "assistant_share_passives": false,
                "telemetry": {
                    "enabled": false,
                    "accepted_version": null,
                    "data_types": [],
                    "accepted_at": null,
                    "install_id": null
                },
                "ui_scale_pct": 100,
                "text_size_pct": 100,
                "window": null,
                "launcher_enabled": true,
                "launcher_position": null,
                "start_with_windows": true,
                "currency_units": {
                    "default_unit": "Divine Orb",
                    "views": { "craft": "Exalted Orb" }
                },
                "ui_language": null,
                "game_language": null,
                "loot_filter": { "folder": null, "import_mode": false }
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
        assert!(
            s.hotkey_check_price && !s.hotkey_show_listings && !s.hotkey_update_wealth,
            "an old file gets the 1.0.2 defaults: the press checks the price, nothing more"
        );
        assert!(
            s.log_enabled,
            "an old file gets the game log on once (1.0.2)"
        );
        assert!(!s.vendor_hotkey, "the vendor hotkey is opt-in");
        assert_eq!(s.f2_opens, F2Opens::Mini, "an old file gets the mini HUD");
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
    fn a_file_from_before_1_0_2_gets_the_log_and_pricing_on_once() {
        let dir = temp_dir("defaults-1-0-2");
        let file = path(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Saved by 1.0.1: every field written, the three off (never chosen or turned off,
        // the file cannot tell), no `defaults_version`.
        std::fs::write(
            &file,
            r#"{"trade_enabled":false,"log_enabled":false,"hotkey_check_price":false,"copy_item":false,"hotkey_defaults_version":2}"#,
        )
        .unwrap();
        let s = load(&file);
        assert!(s.log_enabled && s.hotkey_check_price && s.trade_enabled);
        assert!(!s.copy_item, "only the three migrated settings change");
        assert_eq!(s.defaults_version, DEFAULTS_VERSION);
        // Written back at once: the next start does not migrate again.
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(saved.contains("\"defaults_version\": 1"), "{saved}");
        // The player turns them off after the update: that choice stands.
        let off = Settings {
            log_enabled: false,
            hotkey_check_price: false,
            trade_enabled: false,
            ..s
        }
        .validated_from_ui()
        .unwrap();
        save(&file, &off).unwrap();
        let again = load(&file);
        assert!(!again.log_enabled && !again.hotkey_check_price && !again.trade_enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_1_0_2_defaults_touch_only_their_own_fields() {
        let dir = temp_dir("defaults-own-fields");
        let file = path(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"inventory_key":"B","hotkeys":{"price_check":"Alt+S","toggle_overlay":"F3","click_through":"F4","vendor_search":"F6","gear_values":"F11","zone_guide":"F7"},"hotkey_defaults_version":2,"log_enabled":false,"show_gear_values":false,"f2_opens":"overlay"}"#,
        )
        .unwrap();
        let first = load(&file);
        assert_eq!(first.inventory_key, "B");
        assert_eq!(first.hotkeys.price_check.as_deref(), Some("Alt+S"));
        assert_eq!(first.hotkeys.gear_values.as_deref(), Some("F11"));
        assert!(!first.show_gear_values);
        assert_eq!(first.f2_opens, F2Opens::Overlay);
        assert!(first.log_enabled && first.hotkey_check_price && first.trade_enabled);
        // Idempotent: a restart (or a reinstall over the same file) changes nothing more.
        let second = load(&file);
        assert_eq!(first, second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_defaults_runs_once_and_reports_a_change() {
        let mut s = Settings {
            defaults_version: 0,
            log_enabled: false,
            ..Settings::default()
        };
        assert!(s.migrate_defaults());
        assert!(s.log_enabled);
        s.log_enabled = false;
        assert!(!s.migrate_defaults(), "already on the current version");
        assert!(!s.log_enabled);
        let mut on = Settings {
            defaults_version: 0,
            ..Settings::default()
        };
        assert!(!on.migrate_defaults(), "already on: nothing changed");
        assert_eq!(on.defaults_version, DEFAULTS_VERSION);
    }

    #[test]
    fn file_with_the_old_craft_on_press_loads_and_drops_it() {
        // 1.0 had "open the craft screen on the press": a file with it on still loads, the
        // press keeps landing on the item view, and the next save no longer writes it
        // (change f2-item-overview).
        let dir = temp_dir("open-craft");
        let file = path(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"trade_enabled":true,"hotkey_check_price":true,"hotkey_open_craft":true,"f2_opens":"overlay"}"#,
        )
        .unwrap();
        let s = load(&file);
        assert!(
            s.trade_enabled && s.hotkey_check_price,
            "the other fields are kept"
        );
        assert_eq!(s.f2_opens, F2Opens::Overlay);
        save(&file, &s).unwrap();
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(!saved.contains("hotkey_open_craft"), "{saved}");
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
    fn ui_scale_is_clamped_and_bad_window_places_dropped() {
        let s: Settings = serde_json::from_str(
            r#"{"ui_scale_pct":400,"window":{"x":10,"y":10,"width":0,"height":600},"launcher_position":{"x":5,"y":5,"width":44,"height":44}}"#,
        )
        .unwrap();
        let s = s.validated();
        assert_eq!(s.ui_scale_pct, UI_SCALE_MAX);
        assert_eq!(s.window, None);
        assert_eq!(s.launcher_position.map(|g| (g.x, g.y)), Some((5, 5)));
        let s = Settings {
            ui_scale_pct: 50,
            ..Settings::default()
        }
        .validated();
        assert_eq!(s.ui_scale_pct, UI_SCALE_MIN);
        // Files from before these fields: default scale, launcher on, default places.
        let s: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!((s.ui_scale_pct, s.launcher_enabled), (100, true));
        // Start with Windows: on for files from before it, and the player's "off" is kept.
        assert!(s.start_with_windows);
        let off: Settings = serde_json::from_str(r#"{"start_with_windows":false}"#).unwrap();
        assert!(!off.start_with_windows);
        assert_eq!(s.text_size_pct, 100);
        assert_eq!((s.window, s.launcher_position), (None, None));
    }

    #[test]
    fn text_size_snaps_to_a_step() {
        let with = |pct: u16| {
            Settings {
                text_size_pct: pct,
                ..Settings::default()
            }
            .validated()
            .text_size_pct
        };
        assert_eq!(
            [with(90), with(100), with(115), with(130)],
            [90, 100, 115, 130]
        );
        assert_eq!(
            [with(0), with(105), with(112), with(400)],
            [90, 100, 115, 130]
        );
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
            league: Some("  Conquerors of Wraeclast ".into()),
            ..Settings::default()
        }
        .validated_from_ui()
        .unwrap();
        assert_eq!(s.league.as_deref(), Some("Conquerors of Wraeclast"));
    }

    #[test]
    fn active_guide_is_on_by_default_also_for_old_files_and_the_cooldown_is_clamped() {
        let s: Settings = serde_json::from_str(r#"{"log_enabled":true}"#).unwrap();
        assert_eq!(s.active_guide, ActiveGuideSettings::default());
        assert!(s.active_guide.enabled && s.active_guide.maps);
        let s: Settings =
            serde_json::from_str(r#"{"active_guide":{"maps":false,"cooldown_secs":5}}"#).unwrap();
        let g = s.validated().active_guide;
        assert!(g.enabled && !g.maps);
        assert_eq!(g.cooldown_secs, 30);
        assert_eq!(
            ActiveGuideSettings {
                cooldown_secs: 60_000,
                ..ActiveGuideSettings::default()
            }
            .validated()
            .cooldown_secs,
            900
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
            with("  Conquerors of Wraeclast ").as_deref(),
            Some("Conquerors of Wraeclast")
        );
    }

    #[test]
    fn assistant_opt_ins_are_off_and_old_files_get_them_off() {
        let s: Settings =
            serde_json::from_str(r#"{"trade_enabled":true,"log_enabled":true}"#).unwrap();
        assert!(!s.assistant_trade);
        assert!(!s.assistant_share_progress);
        assert!(!s.assistant_share_passives);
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
    fn an_older_file_keeps_its_inventory_key() {
        // A 1.0.1 file (no field added since) with the player's own inventory key and hotkey:
        // loading, saving and loading again keeps them (Denilson's B went back to I).
        let dir = temp_dir("older-key");
        let file = dir.join("settings.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &file,
            r#"{"inventory_key":"B","inventory_icons":true,"hotkeys":{"price_check":"F2","toggle_overlay":"F9"}}"#,
        )
        .unwrap();
        let loaded = load(&file);
        assert_eq!(loaded.inventory_key, "B");
        assert_eq!(loaded.hotkeys.toggle_overlay.as_deref(), Some("F9"));
        save(&file, &loaded).unwrap();
        let again = load(&file);
        assert_eq!(again.inventory_key, "B");
        assert_eq!(again.hotkeys.toggle_overlay.as_deref(), Some("F9"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inventory_key_falls_back_to_i() {
        let s: Settings = serde_json::from_str(r#"{"inventory_key":"Ctrl+Q"}"#).unwrap();
        assert_eq!(s.validated().inventory_key, "I");
        let s: Settings = serde_json::from_str(r#"{"inventory_key":"f5"}"#).unwrap();
        assert_eq!(s.validated().inventory_key, "F5");
        assert!(Settings::default().inventory_icons);
    }

    #[test]
    fn equipped_values_are_shown_by_default_and_the_toggle_is_kept() {
        assert!(Settings::default().show_gear_values);
        // A file from before the toggle shows them.
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(s.show_gear_values);
        // Turned off, saved and read back.
        let dir = temp_dir("gear-values");
        let file = path(&dir);
        let off = Settings {
            show_gear_values: false,
            ..Settings::default()
        };
        save(&file, &off).unwrap();
        assert!(!load(&file).show_gear_values);
    }

    #[test]
    fn the_equipped_values_hotkey_flips_both_ways_and_off_survives_a_restart() {
        let dir = temp_dir("gear-values-toggle");
        let file = path(&dir);
        // Each press reads what is saved, flips it and saves it (as the hotkey does).
        let press = || {
            let next = load(&file).with_gear_values_toggled();
            save(&file, &next).unwrap();
            next.show_gear_values
        };
        assert!(load(&file).show_gear_values);
        assert!(!press(), "the first press hides");
        // Off stays off across a restart (read again from the file).
        assert!(!load(&file).show_gear_values);
        assert!(press(), "the second press shows again");
        assert!(load(&file).show_gear_values);
        assert!(!press());
        // Only the values change.
        let before = Settings {
            show_gear_values: false,
            ..load(&file)
        };
        assert_eq!(
            load(&file)
                .with_gear_values_toggled()
                .with_gear_values_toggled(),
            before
        );
    }

    #[test]
    fn f2_opens_reads_unknown_values_as_the_mini_hud() {
        let s: Settings = serde_json::from_str(r#"{"f2_opens":"overlay"}"#).unwrap();
        assert_eq!(s.f2_opens, F2Opens::Overlay);
        let s: Settings = serde_json::from_str(r#"{"f2_opens":"popup"}"#).unwrap();
        assert_eq!(s.f2_opens, F2Opens::Mini);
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
            league: Some("Conquerors of Wraeclast".into()),
            copy_item: false,
            copy_item_notice_seen: true,
            hotkey_check_price: true,
            hotkey_show_listings: true,
            hotkey_update_wealth: true,
            wealth_add_stacks: true,
            vendor_hotkey: true,
            f2_opens: F2Opens::Overlay,
            inventory_icons: false,
            show_gear_values: false,
            active_guide: ActiveGuideSettings {
                enabled: false,
                zone: true,
                level: false,
                reminders: true,
                maps: false,
                cooldown_secs: 300,
            },
            guide_window: domain::guide_window::GuideWindow {
                layout: domain::guide_window::GuideLayout::Vertical,
                horizontal: None,
                vertical: Some(domain::guide_window::GuideAnchor { x: 0.9, y: 0.3 }),
                vertical_height: Some(480.0),
            },
            inventory_key: "F5".into(),
            inventory_calibration: vec![domain::inventory::Calibration {
                client_width: 2560,
                client_height: 1440,
                first: (1730, 780),
                last: (2500, 1100),
            }],
            hotkeys: hotkey::Hotkeys {
                price_check: Some("Alt+S".into()),
                toggle_overlay: None,
                click_through: Some("F7".into()),
                vendor_search: Some("Alt+V".into()),
                gear_values: Some("F11".into()),
                zone_guide: Some("Alt+G".into()),
                pick_character: Some("Shift+F4".into()),
            },
            hotkey_defaults_version: hotkey::DEFAULTS_VERSION,
            defaults_version: DEFAULTS_VERSION,
            assistant_provider: AssistantProvider::Anthropic,
            assistant_model: "claude-haiku-5-5".into(),
            assistant_trade: true,
            assistant_share_progress: true,
            assistant_share_passives: true,
            telemetry: domain::TelemetryConsent::accept(
                "2026-12-11T00:00:00Z".into(),
                "0123456789abcdef0123456789abcdef".into(),
                domain::telemetry::OFFERED_DATA_TYPES,
            ),
            ui_scale_pct: 125,
            text_size_pct: 115,
            window: Some(WindowGeometry {
                x: -1200,
                y: 80,
                width: 720,
                height: 1080,
            }),
            launcher_enabled: false,
            launcher_position: Some(WindowGeometry {
                x: 24,
                y: 540,
                width: 66,
                height: 66,
            }),
            start_with_windows: false,
            currency_units: pricing::UnitPrefs {
                default_unit: "Chaos Orb".into(),
                views: [(pricing::UnitView::Wealth, "Exalted Orb".to_string())].into(),
            },
            ui_language: Some("pt-BR".into()),
            game_language: Some(item_parser::ClientLanguage::Russian),
            loot_filter: LootFilterSettings {
                folder: Some(r"D:\Docs\My Games\Path of Exile 2".into()),
                import_mode: true,
            },
        };
        save(&file, &s).unwrap();
        assert_eq!(load(&file), s);
        // The same file saved by 1.0.1 (no `defaults_version`, the three settings off): the
        // one-time 1.0.2 defaults change only those three; the calibration and every other
        // field the player set come back as they were, and the migrated file says so too.
        let mut old = serde_json::to_value(Settings {
            trade_enabled: false,
            log_enabled: false,
            hotkey_check_price: false,
            ..s.clone()
        })
        .unwrap();
        old.as_object_mut().unwrap().remove("defaults_version");
        std::fs::write(&file, old.to_string()).unwrap();
        let migrated = load(&file);
        assert_eq!(migrated, s, "only the three 1.0.2 defaults change");
        assert_eq!(migrated.inventory_calibration.len(), 1);
        assert_eq!(load(&file), s, "written back as migrated, nothing lost");
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(load(&file), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn loot_filter_settings_default_off_and_are_cleaned() {
        let s: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!(s.loot_filter, LootFilterSettings::default());
        assert!(!s.loot_filter.import_mode, "Import is off until verified");
        let s: Settings =
            serde_json::from_str(r#"{"loot_filter":{"folder":"  ","import_mode":true}}"#).unwrap();
        let s = s.validated();
        assert_eq!(s.loot_filter.folder, None);
        assert!(s.loot_filter.import_mode);
        let long = "x".repeat(MAX_FOLDER_LEN + 1);
        let s = Settings {
            loot_filter: LootFilterSettings {
                folder: Some(long),
                import_mode: false,
            },
            ..Settings::default()
        };
        assert_eq!(s.validated().loot_filter.folder, None);
    }

    #[test]
    fn unknown_ui_language_falls_back_to_the_system() {
        let s: Settings =
            serde_json::from_str(r#"{"ui_language":"xx","game_language":"ko"}"#).unwrap();
        let s = s.validated();
        assert_eq!(s.ui_language, None);
        assert_eq!(s.game_language, Some(item_parser::ClientLanguage::Korean));
        let s: Settings =
            serde_json::from_str(r#"{"game_language":"de","trade_enabled":true}"#).unwrap();
        assert_eq!(s.game_language, None);
        assert!(s.trade_enabled);
    }

    #[test]
    fn currency_units_migrate_and_are_cleaned() {
        // A file from before currency units.
        let old: Settings = serde_json::from_str(r#"{"trade_enabled":true}"#).unwrap();
        assert_eq!(old.currency_units, pricing::UnitPrefs::default());
        let edited: Settings = serde_json::from_str(
            r#"{"currency_units":{"default_unit":" ","views":{"wealth":" Chaos Orb ","nope":"x"}}}"#,
        )
        .unwrap();
        let edited = edited.validated();
        assert_eq!(edited.currency_units.default_unit, "Divine Orb");
        assert_eq!(
            edited.currency_units.unit(pricing::UnitView::Wealth),
            "Chaos Orb"
        );
    }
}
