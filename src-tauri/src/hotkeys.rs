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
//! settings record a new key combination (the old one would otherwise fire instead).

use std::sync::{Mutex, PoisonError, RwLock};

use hotkey::Action;
use serde::Serialize;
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
    pub fn menu_label(&self) -> String {
        format!("{} unavailable (used by another app)", self.keys)
    }
}

/// Tray tooltip: the app name, plus the unavailable keys when there are any.
pub fn tooltip(issues: &[HotkeyIssue]) -> String {
    if issues.is_empty() {
        return "exiled".into();
    }
    let keys: Vec<&str> = issues.iter().map(|i| i.keys.as_str()).collect();
    format!("exiled - {} unavailable", keys.join(", "))
}

/// The registered hotkeys and the ones that failed. Managed by Tauri.
#[derive(Default)]
pub struct Registry {
    /// Read by the hotkey handler on the main thread. Never held while (un)registering:
    /// that waits for the main thread.
    bound: RwLock<Vec<(Shortcut, Action)>>,
    issues: RwLock<Vec<HotkeyIssue>>,
    /// Serializes [`Registry::apply`] and [`Registry::pause`].
    changing: Mutex<()>,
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

    /// Drops every hotkey exiled registered and registers `hotkeys`, one by one. Returns the
    /// ones that failed. Blocks until the main thread has run each registration: never call
    /// it from an async task without `spawn_blocking`.
    pub fn apply<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        hotkeys: &hotkey::Hotkeys,
    ) -> Vec<HotkeyIssue> {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        self.unregister_all(app);
        let mut bound = Vec::new();
        let mut issues = Vec::new();
        for (action, keys) in hotkeys.bindings() {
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
        *self.bound.write().unwrap_or_else(PoisonError::into_inner) = bound;
        *self.issues.write().unwrap_or_else(PoisonError::into_inner) = issues.clone();
        issues
    }

    /// Unregisters every hotkey while the settings record a new one. The issues are kept;
    /// [`Registry::apply`] puts everything back.
    pub fn pause<R: Runtime>(&self, app: &AppHandle<R>) {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        self.unregister_all(app);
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
        assert_eq!(tooltip(&[]), "exiled");
    }

    #[test]
    fn tooltip_lists_unavailable_keys() {
        let price = issue("F2", "price check");
        let click = issue("F4", "click-through");
        assert_eq!(
            tooltip(std::slice::from_ref(&price)),
            "exiled - F2 unavailable"
        );
        assert_eq!(tooltip(&[price, click]), "exiled - F2, F4 unavailable");
    }

    #[test]
    fn menu_label_names_the_keys() {
        assert_eq!(
            issue("F2", "price check").menu_label(),
            "F2 unavailable (used by another app)"
        );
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
