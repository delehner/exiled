//! The Build view's two export actions (change `build-export`):
//!
//! - **Copy PoB code** (`copy_build_code`): the active build's Path of Building code, as
//!   exiled imported it, onto the clipboard on the player's click, for pasting into
//!   planners and build sites. A clipboard write only, like **Copy whisper**: no key is sent
//!   to the game, nothing is read, never while a hotkey press uses the clipboard.
//! - **Export .build** (`export_build_file`): the active build as a `.build` file for the
//!   in-game Build Planner (`build_export` crate, ported from PoB's exporter), written only
//!   where the player confirms the native Save dialog (`fs_save.rs`, the guarded writer the
//!   guide's **Save .build** uses). The dialog starts in
//!   `<Documents>\My Games\Path of Exile 2\BuildPlanner` when that folder exists (else in
//!   Documents; no folder is created). Documents comes from Tauri's `document_dir`, which on
//!   Windows is `SHGetKnownFolderPath(FOLDERID_Documents)` (a OneDrive-redirected Documents
//!   included). Windows' dialog asks before replacing a file. `open_build_export_folder`
//!   opens the folder of the last export in Explorer.
//!
//! The export itself makes no network call: it reads the passive tree data the guide keeps
//! in the cache dir (`Guide::tree_offline`) and the game ids below. Those ids
//! (`build_export::data`: gems, ascendancies, inventories, unique names of the game's
//! tables) are published on our site under `updates/data/build-export/` and downloaded once
//! at startup (one GET to our own CDN, nothing about the player sent), checked against
//! `data/build-export/manifest.json` (compiled in) and cached. Without them the file
//! carries the passives only, and the view says so.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use build_export::{ExportData, Manifest, Report, TreePassive};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::State;
use crate::fs_save::{self, SaveFile};

const MANIFEST: &str = include_str!("../../data/build-export/manifest.json");
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
/// Prefix of the cached data files (older ones are removed after a download).
const FILE_PREFIX: &str = "build-export-";

/// The export's state kept by the app.
pub struct BuildExport {
    dir: PathBuf,
    data: Mutex<Option<Arc<ExportData>>>,
    /// Folder of the last saved `.build`, for "Open folder" (never a path from the webview).
    last_folder: Mutex<Option<PathBuf>>,
}

impl BuildExport {
    pub fn new(cache_dir: &Path) -> Self {
        Self {
            dir: cache_dir.join("data").join("build-export"),
            data: Mutex::new(None),
            last_folder: Mutex::new(None),
        }
    }

    fn data(&self) -> Option<Arc<ExportData>> {
        lock(&self.data).clone()
    }
}

/// Loads the cached game ids, else downloads them once (startup, off the main thread).
pub fn start(state: Arc<State>) {
    tauri::async_runtime::spawn(async move {
        let export = &state.build_export;
        match load_or_download(&export.dir).await {
            Ok(data) => {
                log::info!("build export data {} loaded", data.game_version);
                *lock(&export.data) = Some(Arc::new(data));
            }
            Err(e) => log::warn!("build export data not available: {e}"),
        }
    });
}

fn manifest() -> Result<Manifest, String> {
    Manifest::from_json(MANIFEST).map_err(|e| format!("bad bundled manifest: {e}"))
}

async fn load_or_download(dir: &Path) -> Result<ExportData, String> {
    let manifest = manifest()?;
    let file = dir.join(&manifest.file);
    let cached = {
        let (file, manifest) = (file.clone(), manifest.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let bytes = std::fs::read(&file).ok()?;
            ExportData::from_verified_bytes(&bytes, &manifest).ok()
        })
        .await
        .map_err(|e| format!("reading the cached data failed: {e}"))?
    };
    if let Some(data) = cached {
        return Ok(data);
    }
    let bytes = download(&manifest).await?;
    let data = ExportData::from_verified_bytes(&bytes, &manifest)
        .map_err(|e| format!("downloaded data rejected: {e}"))?;
    let dir = dir.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || -> std::io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &file)?;
        for entry in std::fs::read_dir(&dir)?.flatten() {
            let path = entry.path();
            if path != file
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(FILE_PREFIX))
            {
                let _ = std::fs::remove_file(path);
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("caching the data failed: {e}"))?
    .map_err(|e| format!("caching the data failed: {e}"))?;
    Ok(data)
}

async fn download(manifest: &Manifest) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent(concat!(
            "exiled/",
            env!("CARGO_PKG_VERSION"),
            " (+https://exiledoverlay.com)"
        ))
        .build()
        .map_err(|e| format!("HTTP client: {e}"))?;
    let mut response = client
        .get(manifest.url())
        .send()
        .await
        .map_err(|e| format!("download failed ({})", short(&e)))?;
    if !response.status().is_success() {
        return Err(format!(
            "download failed (HTTP {})",
            response.status().as_u16()
        ));
    }
    let limit = usize::try_from(manifest.size).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(limit.min(1 << 20));
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("download failed ({})", short(&e)))?
    {
        if bytes.len() + chunk.len() > limit {
            return Err("download is larger than the manifest says".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// A reqwest error without its URL.
fn short(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timed out"
    } else if e.is_connect() {
        "no connection"
    } else {
        "network error"
    }
}

/// "Copy PoB code": the active build's code onto the clipboard, on the player's click.
#[tauri::command]
pub fn copy_build_code(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    let code = state.builds.active_code().ok_or_else(|| code("no_build"))?;
    // Never while a price-check press or the vendor press uses the clipboard.
    let Ok(_busy) = crate::capture::INPUT.try_acquire(std::time::Instant::now(), Duration::ZERO)
    else {
        return Err(code("clipboard_busy"));
    };
    app.clipboard().write_text(code).map_err(|e| {
        log::warn!("could not copy the build code: {e}");
        code("copy_failed")
    })?;
    log::info!("copied the build's PoB code");
    Ok(())
}

/// What `export_build_file` returns once the file is saved.
#[derive(Debug, Serialize)]
pub struct Exported {
    pub file_name: String,
    /// Folder the file was saved in, for the confirmation.
    pub folder: String,
    /// The folder is the game's Build Planner folder (the game loads the file by itself).
    pub in_planner: bool,
    pub report: Report,
    /// Game version of the ids the file was checked against, when they were loaded.
    pub data_version: Option<String>,
}

/// "Export .build": converts the active build and saves it where the player confirms.
/// `None` when the player cancelled the dialog.
#[tauri::command]
pub async fn export_build_file(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<Option<Exported>, String> {
    let state = state.inner().clone();
    let code = state.builds.active_code().ok_or_else(|| code("no_build"))?;
    let build = tauri::async_runtime::spawn_blocking(move || build::decode(&code))
        .await
        .map_err(|_| code("bad_code"))?
        .map_err(|_| code("bad_code"))?;
    let tree = state
        .guide
        .tree_offline()
        .await
        .ok_or_else(|| code("no_tree"))?;
    let data = state.build_export.data();
    let name = build_name(&build);
    let export = build_export::export(
        &build,
        &name,
        |id| {
            tree.node(id).map(|n| TreePassive {
                game_id: n.game_id.clone(),
                ascendancy: n.ascendancy.clone(),
            })
        },
        data.as_deref(),
    );
    if export.file.passives.is_empty() {
        return Err(code("no_passives"));
    }
    let documents = app
        .path()
        .document_dir()
        .map_err(|_| code("no_documents"))?;
    let planner = planner_dir(&documents);
    let start = if planner.is_dir() {
        planner.clone()
    } else {
        documents
    };
    let saved = fs_save::save_file(
        &app,
        SaveFile {
            title: "Export for the in-game Build Planner",
            type_name: "Path of Exile 2 build",
            extension: build_export::EXTENSION,
            start,
            file_name: build_export::file_name(&name),
            contents: export.to_json(),
            replace: true,
            name_prefix: None,
        },
    )
    .await?;
    let Some(path) = saved else {
        return Ok(None);
    };
    let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let in_planner = same_dir(&folder, &planner);
    *lock(&state.build_export.last_folder) = Some(folder.clone());
    log::info!(
        "exported a .build: {} passives, {} gems, {} slots, {} skipped",
        export.report.passives,
        export.report.gems,
        export.report.slots,
        export.report.skipped()
    );
    Ok(Some(Exported {
        file_name: path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string(),
        folder: folder.display().to_string(),
        in_planner,
        report: export.report,
        data_version: data.map(|d| d.game_version.clone()),
    }))
}

/// "Open folder": the folder of the last export in Explorer. Never creates a folder and
/// never takes a path from the webview.
#[tauri::command]
pub fn open_build_export_folder(state: tauri::State<'_, Arc<State>>) -> Result<(), String> {
    let folder = lock(&state.build_export.last_folder)
        .clone()
        .filter(|f| f.is_dir())
        .ok_or_else(|| code("no_folder"))?;
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(not(windows))]
    let program = "xdg-open";
    // Not waited on: explorer.exe returns 1 even when it opened the folder.
    std::process::Command::new(program)
        .arg(&folder)
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            log::warn!("could not open the export folder: {e}");
            code("open_failed")
        })
}

/// `<Documents>\My Games\Path of Exile 2\BuildPlanner`.
fn planner_dir(documents: &Path) -> PathBuf {
    documents
        .join("My Games")
        .join("Path of Exile 2")
        .join("BuildPlanner")
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// "Witchhunter Galvanic Shards": ascendancy (else class) and main skill; PoB codes carry
/// no build name.
fn build_name(build: &build::Build) -> String {
    let summary = build.summary();
    let parts: Vec<String> = [
        summary.ascendancy.or(summary.class_name),
        summary.main_skill,
    ]
    .into_iter()
    .flatten()
    .map(|p| p.trim().to_string())
    .filter(|p| !p.is_empty())
    .collect();
    if parts.is_empty() {
        "exiled build".into()
    } else {
        parts.join(" ")
    }
}

/// An error for the view to translate: `build-export:<code>` (`build.export.error.<code>`);
/// errors of the Save dialog (`fs_save`) pass through as they are.
fn code(code: &str) -> String {
    format!("build-export:{code}")
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_manifest_parses() {
        assert!(manifest().is_ok());
    }

    #[test]
    fn planner_folder_under_documents() {
        let p = planner_dir(Path::new("D"));
        assert!(p.ends_with(Path::new("My Games/Path of Exile 2/BuildPlanner")));
    }
}
