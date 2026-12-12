//! Registering the configurable global hotkeys, and the ones that could not be registered
//! (usually because another app owns them).
//!
//! The tests here are not run in CI: the `exiled` test binary fails to load on Windows
//! (comctl32 v6 manifest is only embedded in the bin) and the crate does not build on
//! Linux without webkit2gtk. Run them with `cargo test -p exiled` on Linux with webkit2gtk.
//! Parsing and checking key combinations lives in `crates/hotkey`, tested in CI.
//!
//! Each hotkey registers on its own: one that fails never stops the others or the app. It
//! is logged, shown in the tray and reported to the UI so the overlay can warn the player.
//! Registration runs again when the player saves new hotkeys, and is paused while the
//! settings record a new key combination (the old one would otherwise fire instead): a
//! save or a game start meanwhile waits for the end of the recording ([`Registry::resume`]).
//! Nothing registers while Path of Exile 2 is not running ([`Registry::set_armed`],
//! `lifecycle.rs`): outside the game the keys belong to the other apps.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};

use hotkey::Action;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// A hotkey exiled wanted but could not register.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HotkeyIssue {
    /// Keys as the player types them, e.g. `"F2"`.
    pub keys: String,
    /// What the hotkey does, e.g. `"price check"`.
    pub action: String,
}

impl HotkeyIssue {
    /// Text of the disabled tray menu item.
    pub fn menu_label(&self, labels: &TrayLabels) -> String {
        labels.unavailable.replace("{keys}", &self.keys)
    }
}

/// Tray menu and tooltip text in the overlay's language, sent by the overlay
/// (`set_tray_labels`); English until it does. `{keys}` stands for the hotkeys.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TrayLabels {
    pub show: String,
    /// The zone guide of the place the player is in (change `guide-window`).
    #[serde(default)]
    pub guide: String,
    pub settings: String,
    pub check_updates: String,
    pub log_folder: String,
    pub quit: String,
    pub unavailable: String,
    pub tooltip_unavailable: String,
    /// Tooltip and disabled menu line while Path of Exile 2 is not running.
    #[serde(default)]
    pub waiting: String,
}

impl Default for TrayLabels {
    fn default() -> Self {
        Self {
            show: "Show overlay".into(),
            guide: "Zone guide".into(),
            settings: "Settings".into(),
            check_updates: "Check for updates".into(),
            log_folder: "Open log folder".into(),
            quit: "Quit".into(),
            unavailable: "{keys} unavailable (used by another app)".into(),
            tooltip_unavailable: "exiled - {keys} unavailable".into(),
            waiting: "Waiting for Path of Exile 2".into(),
        }
    }
}

impl TrayLabels {
    /// Each label trimmed to a menu-sized length; an empty one or one that lost `{keys}`
    /// keeps the English text.
    pub fn sanitized(self) -> Self {
        const MAX: usize = 120;
        let english = Self::default();
        let pick = |value: String, fallback: String, keys: bool| {
            let value: String = value
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX)
                .collect();
            let value = value.trim().to_string();
            if value.is_empty() || (keys && !value.contains("{keys}")) {
                fallback
            } else {
                value
            }
        };
        Self {
            show: pick(self.show, english.show, false),
            guide: pick(self.guide, english.guide, false),
            settings: pick(self.settings, english.settings, false),
            check_updates: pick(self.check_updates, english.check_updates, false),
            log_folder: pick(self.log_folder, english.log_folder, false),
            quit: pick(self.quit, english.quit, false),
            unavailable: pick(self.unavailable, english.unavailable, true),
            tooltip_unavailable: pick(self.tooltip_unavailable, english.tooltip_unavailable, true),
            waiting: pick(self.waiting, english.waiting, false),
        }
    }
}

/// Tray tooltip: the app name, plus the unavailable keys when there are any, or that it is
/// waiting for the game (`in_game` false: no hotkey is registered then).
pub fn tooltip(issues: &[HotkeyIssue], labels: &TrayLabels, in_game: bool) -> String {
    if !in_game {
        return format!("exiled - {}", labels.waiting);
    }
    if issues.is_empty() {
        return "exiled".into();
    }
    let keys: Vec<&str> = issues.iter().map(|i| i.keys.as_str()).collect();
    labels
        .tooltip_unavailable
        .replace("{keys}", &keys.join(", "))
}

/// The registered hotkeys and the ones that failed. Managed by Tauri.
#[derive(Default)]
pub struct Registry {
    /// Read by the hotkey handler on the main thread. Never held while (un)registering:
    /// that waits for the main thread.
    bound: RwLock<Vec<(Shortcut, Action)>>,
    issues: RwLock<Vec<HotkeyIssue>>,
    /// Serializes [`Registry::apply`], [`Registry::pause`] and [`Registry::resume`]; holds
    /// whether the settings are recording a key (paused: nothing registers until
    /// [`Registry::resume`]).
    changing: Mutex<bool>,
    /// Path of Exile 2 is running: only then does [`Registry::apply`] register anything.
    armed: AtomicBool,
}

impl Registry {
    /// What a pressed shortcut does; `None` for one we no longer own.
    pub fn action(&self, shortcut: &Shortcut) -> Option<Action> {
        self.bound
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(s, _)| s == shortcut)
            .map(|(_, action)| *action)
    }

    pub fn issues(&self) -> Vec<HotkeyIssue> {
        self.issues
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Arms or disarms the hotkeys (the game started or closed). Takes effect on the next
    /// [`Registry::apply`], which the caller runs right after (or on [`Registry::resume`]
    /// while the settings record a key).
    pub fn set_armed(&self, armed: bool) {
        self.armed.store(armed, Ordering::SeqCst);
    }

    /// Drops every hotkey exiled registered and, while armed, registers the ones `hotkeys`
    /// returns, one by one. `hotkeys` runs under the registry's lock, so the settings it
    /// reads are the latest: a save that lands meanwhile applies after this one, never
    /// before. While the settings record a key ([`Registry::pause`]) nothing changes: the
    /// next [`Registry::resume`] applies the state of then. Returns the ones that failed
    /// (none while disarmed; the last ones while paused). Blocks until the main thread has
    /// run each registration: never call it from an async task without `spawn_blocking`.
    pub fn apply<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        hotkeys: impl FnOnce() -> hotkey::Hotkeys,
    ) -> Vec<HotkeyIssue> {
        let paused = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        if *paused {
            log::debug!("hotkeys not applied while a key is being recorded");
            return self.issues();
        }
        self.register(app, &hotkeys())
    }

    /// Unregisters every hotkey while the settings record a new one, and keeps them off
    /// (also when the game starts or the hotkeys are saved) until [`Registry::resume`].
    /// The issues are kept.
    pub fn pause<R: Runtime>(&self, app: &AppHandle<R>) {
        let mut paused = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        *paused = true;
        self.unregister_all(app);
    }

    /// The recording ended: registers what [`Registry::apply`] would now (the saved
    /// hotkeys while the game runs, none otherwise).
    pub fn resume<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        hotkeys: impl FnOnce() -> hotkey::Hotkeys,
    ) -> Vec<HotkeyIssue> {
        let mut paused = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        *paused = false;
        self.register(app, &hotkeys())
    }

    /// The body of [`Registry::apply`]; the caller holds `changing`.
    fn register<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        hotkeys: &hotkey::Hotkeys,
    ) -> Vec<HotkeyIssue> {
        self.unregister_all(app);
        let mut bound = Vec::new();
        let mut issues = Vec::new();
        let bindings = if self.armed.load(Ordering::SeqCst) {
            hotkeys.bindings()
        } else {
            Vec::new()
        };
        for (action, keys) in bindings {
            let keys = keys.to_string();
            // The canonical form of `crates/hotkey` is what the plugin parses.
            let registered = keys
                .parse::<Shortcut>()
                .map_err(|e| e.to_string())
                .and_then(|shortcut| {
                    app.global_shortcut()
                        .register(shortcut)
                        .map(|()| shortcut)
                        .map_err(|e| e.to_string())
                });
            match registered {
                Ok(shortcut) => bound.push((shortcut, action)),
                Err(e) => {
                    log::warn!("could not register {keys} ({}): {e}", action.label());
                    issues.push(HotkeyIssue {
                        keys,
                        action: action.label().into(),
                    });
                }
            }
        }
        if !bound.is_empty() {
            let keys: Vec<String> = bound
                .iter()
                .map(|(shortcut, action)| format!("{shortcut} {}", action.label()))
                .collect();
            log::info!("hotkeys registered: {}", keys.join(", "));
        }
        *self.bound.write().unwrap_or_else(PoisonError::into_inner) = bound;
        *self.issues.write().unwrap_or_else(PoisonError::into_inner) = issues.clone();
        issues
    }

    /// Unregisters the hotkeys exiled registered. `unregister_multiple`, not the plugin's
    /// `unregister_all`: in 2.4.1 that one holds the plugin's shortcut mutex while it waits
    /// for the main thread, which deadlocks if the main thread is dispatching a hotkey.
    fn unregister_all<R: Runtime>(&self, app: &AppHandle<R>) {
        let bound =
            std::mem::take(&mut *self.bound.write().unwrap_or_else(PoisonError::into_inner));
        if bound.is_empty() {
            return;
        }
        let shortcuts: Vec<Shortcut> = bound.into_iter().map(|(shortcut, _)| shortcut).collect();
        if let Err(e) = app.global_shortcut().unregister_multiple(shortcuts) {
            log::warn!("could not unregister the hotkeys: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issue(keys: &str, action: &str) -> HotkeyIssue {
        HotkeyIssue {
            keys: keys.into(),
            action: action.into(),
        }
    }

    #[test]
    fn tooltip_is_the_app_name_without_issues() {
        assert_eq!(tooltip(&[], &TrayLabels::default(), true), "exiled");
    }

    #[test]
    fn tooltip_lists_unavailable_keys() {
        let price = issue("F2", "price check");
        let click = issue("F4", "click-through");
        let en = TrayLabels::default();
        assert_eq!(
            tooltip(std::slice::from_ref(&price), &en, true),
            "exiled - F2 unavailable"
        );
        assert_eq!(
            tooltip(&[price, click], &en, true),
            "exiled - F2, F4 unavailable"
        );
        // Waiting for the game: no hotkey is registered, so the issues are not news.
        assert_eq!(
            tooltip(&[issue("F2", "price check")], &en, false),
            "exiled - Waiting for Path of Exile 2"
        );
    }

    #[test]
    fn menu_label_names_the_keys() {
        assert_eq!(
            issue("F2", "price check").menu_label(&TrayLabels::default()),
            "F2 unavailable (used by another app)"
        );
    }

    #[test]
    fn translated_labels_keep_the_keys_or_fall_back() {
        let pt = TrayLabels {
            show: "Mostrar overlay".into(),
            settings: "  ".into(),
            unavailable: "{keys} indisponível (em uso por outro app)".into(),
            tooltip_unavailable: "exiled - indisponível".into(),
            ..TrayLabels::default()
        }
        .sanitized();
        assert_eq!(pt.show, "Mostrar overlay");
        assert_eq!(pt.settings, "Settings");
        assert_eq!(
            issue("F2", "price check").menu_label(&pt),
            "F2 indisponível (em uso por outro app)"
        );
        assert_eq!(pt.tooltip_unavailable, "exiled - {keys} unavailable");
        let long = TrayLabels {
            quit: "x\n".repeat(200),
            ..TrayLabels::default()
        }
        .sanitized();
        assert_eq!(long.quit.chars().count(), 120);
    }

    /// Every key `crates/hotkey` accepts is one the plugin parses to the same shortcut.
    #[test]
    fn canonical_keys_parse_in_the_plugin() {
        use tauri_plugin_global_shortcut::{Code, Modifiers};
        let mut names: Vec<String> = ('A'..='Z').map(String::from).collect();
        names.extend(('0'..='9').map(String::from));
        names.extend((1..=12).map(|n| format!("F{n}")));
        names.extend((0..=9).map(|n| format!("Numpad{n}")));
        names.extend(
            [
                "Space",
                "Tab",
                "ArrowUp",
                "ArrowDown",
                "ArrowLeft",
                "ArrowRight",
                "Insert",
                "Delete",
                "Home",
                "End",
                "PageUp",
                "PageDown",
                "`",
                "-",
                "=",
                "[",
                "]",
                "\\",
                ";",
                "'",
                ",",
                ".",
                "/",
            ]
            .map(String::from),
        );
        for name in names {
            let text = format!("Ctrl+Alt+Shift+{name}");
            let ours: hotkey::Shortcut = text.parse().unwrap();
            let theirs: Shortcut = ours.to_string().parse().unwrap();
            assert_eq!(
                theirs.mods,
                Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT,
                "{text}"
            );
            assert_ne!(theirs.key, Code::Unidentified, "{text}");
        }
        let d: Shortcut = "Ctrl+D".parse().unwrap();
        assert_eq!(d, Shortcut::new(Some(Modifiers::CONTROL), Code::KeyD));
    }
}
