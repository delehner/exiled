//! Auto-update (ADR 0003): the official Tauri updater, fed by
//! `https://exiledoverlay.com/updates/latest.json` (the old host keeps serving it, see ADR 0011).
//!
//! The app checks once at startup, in the background, and again when asked (the
//! `check_update` command, or [`check_in_background`] from elsewhere in the shell). Nothing
//! is downloaded or installed until the player clicks "Install and restart"
//! (`install_update`). The only requests go to our own site; nothing is reported back.
//!
//! The unit tests below don't run in CI: the app crate's test binary dies on windows-latest
//! with 0xc0000139. Tauri's default `common-controls-v6` feature makes muda import
//! `TaskDialogIndirect` (comctl32 v6), but tauri-build embeds the manifest that selects v6
//! only through `rustc-link-arg-bins`, so the lib test binary loads comctl32 v5. CI still
//! compiles them (`cargo clippy -p exiled --all-targets`); run them on Linux with webkit2gtk.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, Url};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Host of the update endpoint (ADR 0011).
const SITE_HOST: &str = "exiledoverlay.com";
/// Host of the endpoint before ADR 0011. Builds already installed only trust installers on
/// it; this build accepts both, and `latest.json` points at the new host from 1.0.
const LEGACY_SITE_HOST: &str = "exiled.denilsonlehner.com";
/// Value of `plugins.updater.pubkey` in `tauri.conf.json` until the real key is committed.
/// Builds still carrying it never contact the endpoint (and the release workflow refuses
/// to publish them).
const PUBKEY_PLACEHOLDER: &str = "TODO";
/// Limit for the `latest.json` request.
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// Limit for the whole installer download (a few MB).
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
/// Event sent to the overlay with an [`UpdateStatus`].
const EVENT: &str = "update";

/// What the UI receives, from the `update` event and the `check_update` command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UpdateStatus {
    Available { version: String },
    UpToDate,
    Error { message: String },
}

/// The update found by the last check, kept until the player installs it.
#[derive(Default)]
struct Pending {
    update: Mutex<Option<Update>>,
    installing: AtomicBool,
}

/// The updater plugin. Its configuration (endpoint, public key, Windows install mode) is
/// read from `plugins.updater` in `tauri.conf.json`.
pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R, tauri_plugin_updater::Config> {
    tauri_plugin_updater::Builder::new().build()
}

/// Registers the updater state and starts the startup check. Call once from `setup`.
pub fn init(app: &AppHandle) {
    app.manage(Pending::default());
    check_in_background(app, false);
}

/// Checks for an update without blocking the caller and tells the overlay through the
/// `update` event. With `announce_all` off (startup), only a found update is announced;
/// with it on (a check the player asked for), "up to date" and errors are announced too.
pub fn check_in_background(app: &AppHandle, announce_all: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let status = check(&app).await;
        let announce = match &status {
            UpdateStatus::Available { .. } => true,
            UpdateStatus::UpToDate => announce_all,
            UpdateStatus::Error { message } => {
                log::warn!("update check failed: {message}");
                announce_all
            }
        };
        if announce {
            let _ = app.emit(EVENT, status);
        }
    });
}

/// Checks for an update now. A found update is also announced through the `update` event,
/// so the banner shows it wherever the check came from; so is "up to date" when it replaces
/// an update the banner was offering (a release taken back).
#[tauri::command]
pub async fn check_update(app: AppHandle) -> UpdateStatus {
    let had_pending = pending_update(app.clone()).is_some();
    let status = check(&app).await;
    let announce = match status {
        UpdateStatus::Available { .. } => true,
        UpdateStatus::UpToDate => had_pending,
        UpdateStatus::Error { .. } => false,
    };
    if announce {
        let _ = app.emit(EVENT, status.clone());
    }
    status
}

/// The version found by an earlier check and not installed yet, if any. Lets the banner
/// catch up with a startup check that finished before it was listening.
#[tauri::command]
pub fn pending_update(app: AppHandle) -> Option<String> {
    let pending = app.try_state::<Pending>()?;
    let update = pending
        .update
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    update.as_ref().map(|u| u.version.clone())
}

/// Downloads the pending update, verifies its signature and runs the installer, then
/// restarts the app. Only ever called from the player's click.
///
/// On Windows the installer takes over and the app exits inside `download_and_install`;
/// the NSIS installer (passive mode) relaunches it when done.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let pending = app
        .try_state::<Pending>()
        .ok_or("the updater is not running")?;
    let update = pending
        .update
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or("no update to install; check for updates first")?;
    if pending.installing.swap(true, Ordering::SeqCst) {
        return Err("the update is already being installed".into());
    }
    if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
        pending.installing.store(false, Ordering::SeqCst);
        return Err(format!("could not install the update: {e}"));
    }
    app.restart()
}

/// One check against the endpoint; remembers a found update for `install_update`.
async fn check(app: &AppHandle) -> UpdateStatus {
    match find_update(app).await {
        Ok(Some(update)) => {
            let version = update.version.clone();
            store(app, Some(update));
            UpdateStatus::Available { version }
        }
        Ok(None) => {
            store(app, None);
            UpdateStatus::UpToDate
        }
        Err(message) => UpdateStatus::Error { message },
    }
}

async fn find_update(app: &AppHandle) -> Result<Option<Update>, String> {
    if !pubkey_is_set(configured_pubkey(app)) {
        return Err("updates are not set up in this build".into());
    }
    // Redirects are left at reqwest's default: turning them off needs `configure_client`
    // with a direct `reqwest` dependency. The installer's signature is checked either way.
    let updater = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|e| format!("could not start the updater: {e}"))?;
    let Some(mut update) = updater
        .check()
        .await
        .map_err(|e| format!("could not check for updates: {e}"))?
    else {
        return Ok(None);
    };
    if !is_trusted_download(&update.download_url) {
        return Err(format!(
            "the update is not hosted on {SITE_HOST} or {LEGACY_SITE_HOST}; ignoring it"
        ));
    }
    // The check's timeout is not carried over to the download.
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    Ok(Some(update))
}

fn store(app: &AppHandle, update: Option<Update>) {
    if let Some(pending) = app.try_state::<Pending>() {
        *pending
            .update
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = update;
    }
}

fn configured_pubkey(app: &AppHandle) -> &str {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|c| c.get("pubkey"))
        .and_then(|k| k.as_str())
        .unwrap_or_default()
}

/// False for an empty key or the committed placeholder.
fn pubkey_is_set(pubkey: &str) -> bool {
    let pubkey = pubkey.trim();
    !pubkey.is_empty() && !pubkey.starts_with(PUBKEY_PLACEHOLDER)
}

/// Installers are only downloaded over HTTPS from our own site (current or legacy host),
/// whatever `latest.json` says.
fn is_trusted_download(url: &Url) -> bool {
    url.scheme() == "https"
        && matches!(url.host_str(), Some(SITE_HOST | LEGACY_SITE_HOST))
        && url.port().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_and_empty_keys_are_not_set() {
        assert!(!pubkey_is_set(""));
        assert!(!pubkey_is_set("   "));
        assert!(!pubkey_is_set(
            "TODO: paste the contents of ~/.tauri/exiled.key.pub (docs/release.md)"
        ));
        assert!(pubkey_is_set(
            "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk="
        ));
    }

    #[test]
    fn only_https_downloads_from_our_site_are_trusted() {
        let trusted = |s: &str| is_trusted_download(&Url::parse(s).expect("valid test URL"));
        assert!(trusted(
            "https://exiledoverlay.com/updates/exiled_0.2.0_x64-setup.exe"
        ));
        assert!(trusted(
            "https://exiled.denilsonlehner.com/updates/exiled_0.2.0_x64-setup.exe"
        ));
        assert!(!trusted(
            "https://api.exiledoverlay.com/updates/exiled_0.2.0_x64-setup.exe"
        ));
        assert!(!trusted(
            "http://exiledoverlay.com/updates/exiled_0.2.0_x64-setup.exe"
        ));
        assert!(!trusted(
            "https://example.com/updates/exiled_0.2.0_x64-setup.exe"
        ));
        assert!(!trusted(
            "https://exiledoverlay.com.example.com/updates/x.exe"
        ));
        assert!(!trusted("https://exiledoverlay.com:8443/updates/x.exe"));
    }

    #[test]
    fn status_serializes_for_the_ui() {
        let json = |s: UpdateStatus| serde_json::to_string(&s).expect("serializable");
        assert_eq!(
            json(UpdateStatus::Available {
                version: "0.2.0".into()
            }),
            r#"{"status":"available","version":"0.2.0"}"#
        );
        assert_eq!(json(UpdateStatus::UpToDate), r#"{"status":"up_to_date"}"#);
    }
}
