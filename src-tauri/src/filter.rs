//! The loot filter (change `loot-filter`): the player's own filter, read-only, plus blocks
//! exiled generates for the imported build and poe2scout prices, saved as a NEW file.
//!
//! - The filter folder (default `Documents\My Games\Path of Exile 2`, from Windows' Known
//!   Folder, so OneDrive is followed) is listed and read only after the player confirmed
//!   it once (`filter_set_folder`, kept in `settings.json`). Reads are bounded and
//!   read-only (`filter::store`); nothing from the files leaves the machine.
//! - NeverSink's filter (MIT) is downloaded only on the player's click, from the GitHub
//!   commit and with the SHA-256 pinned in `filter::neversink`, into the app cache folder
//!   (never the game folder, never the repository).
//! - `filter_save` composes `exiled - <name>.filter` (blocks + a copy of the original)
//!   and saves it through the shared guarded writer (`fs_save.rs`): a native Save dialog,
//!   only on the click, never replacing without the dialog's question. The original is
//!   never modified.
//! - exiled never selects, reloads or activates a filter in the game and sends it no
//!   input; the UI tells the player to do it. FilterBlade is only opened in the browser.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use filter::neversink::{self, Pin};
use filter::{ComposeError, FilterInfo, Generated, Known, Mode, Options, Prices};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::State;
use crate::fs_save::{self, SaveFile};
use crate::settings::LootFilterSettings;

/// FilterBlade, NeverSink's editor. Opened in the browser on the player's click; exiled
/// never requests anything from it.
const FILTERBLADE_URL: &str = "https://www.FilterBlade.xyz?game=Poe2";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);

/// Where the proposed folder is, and what the player confirmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderStatus {
    /// The folder the player confirmed (only this one is ever listed or read).
    pub confirmed: Option<String>,
    /// `Documents\My Games\Path of Exile 2`, to propose.
    pub proposed: Option<String>,
    pub proposed_exists: bool,
    /// The confirmed folder still exists.
    pub confirmed_exists: bool,
    /// Saving needs the Windows Save dialog.
    pub can_save: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderChoice {
    /// Confirm the proposed folder.
    Proposed,
    /// Pick another folder in a native dialog.
    Pick,
    /// Forget the confirmed folder.
    Clear,
}

/// The base of the new filter.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// A file of the confirmed folder.
    Own { name: String },
    /// NeverSink's filter at a strictness (0 to 6), from the cache.
    Neversink { strictness: u8 },
}

#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    pub source: Source,
    #[serde(default)]
    pub options: Options,
}

#[derive(Debug, Clone, Serialize)]
pub struct BaseSummary {
    pub name: String,
    pub size: usize,
    pub info: FilterInfo,
}

/// What the Filter view shows before the player saves.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    /// `None` while the base is not available (a NeverSink file not downloaded yet).
    pub base: Option<BaseSummary>,
    /// The base is a NeverSink file that has not been downloaded.
    pub needs_download: bool,
    pub generated: Generated,
    /// The name the saved file will suggest.
    pub output_name: Option<String>,
    pub has_build: bool,
    pub price_league: Option<String>,
}

/// One NeverSink file, for the strictness picker.
#[derive(Debug, Clone, Serialize)]
pub struct NeverSinkFile {
    pub strictness: u8,
    pub label: &'static str,
    pub size: u64,
    /// Already downloaded and verified.
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NeverSinkStatus {
    pub version: &'static str,
    pub license: &'static str,
    pub repository: &'static str,
    pub files: Vec<NeverSinkFile>,
}

// ---- Folder ----------------------------------------------------------------------------

fn proposed_folder(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .document_dir()
        .ok()
        .map(|d| d.join("My Games").join("Path of Exile 2"))
}

fn status(app: &AppHandle, settings: &LootFilterSettings) -> FolderStatus {
    let proposed = proposed_folder(app);
    FolderStatus {
        confirmed_exists: settings
            .folder
            .as_deref()
            .is_some_and(|f| Path::new(f).is_dir()),
        confirmed: settings.folder.clone(),
        proposed_exists: proposed.as_deref().is_some_and(Path::is_dir),
        proposed: proposed.map(|p| p.to_string_lossy().into_owned()),
        can_save: cfg!(windows),
    }
}

/// The confirmed folder, or why there is none. Nothing is listed or read without it.
fn confirmed_folder(state: &State) -> Result<PathBuf, String> {
    state
        .settings()
        .loot_filter
        .folder
        .map(PathBuf::from)
        .ok_or_else(|| "Confirm your filter folder first".to_string())
}

/// Where the player's folder is and whether they confirmed it. Touches no file inside it.
#[tauri::command]
pub fn filter_folder_status(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> FolderStatus {
    status(&app, &state.settings().loot_filter)
}

/// Confirms the proposed folder, lets the player pick another, or forgets the choice.
/// Only the player's click on the Filter view gets here.
#[tauri::command]
pub async fn filter_set_folder(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    choice: FolderChoice,
) -> Result<FolderStatus, String> {
    let state = state.inner().clone();
    let folder = match choice {
        FolderChoice::Clear => None,
        FolderChoice::Proposed => {
            let path = proposed_folder(&app)
                .filter(|p| p.is_dir())
                .ok_or_else(|| "That folder does not exist".to_string())?;
            Some(path)
        }
        FolderChoice::Pick => match pick_folder(&app).await? {
            Some(path) => Some(path),
            None => return Ok(status(&app, &state.settings().loot_filter)),
        },
    };
    let saved = update_settings(&state, |s| {
        s.folder = folder.map(|p| p.to_string_lossy().into_owned());
    })
    .await?;
    Ok(status(&app, &saved))
}

#[cfg(windows)]
async fn pick_folder(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    let _busy = fs_save::Busy::take()?;
    let window = app.get_webview_window("overlay");
    let start = proposed_folder(app)
        .filter(|p| p.is_dir())
        .or_else(|| app.path().document_dir().ok());
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new().set_title("Your Path of Exile 2 filter folder");
        if let Some(start) = &start {
            dialog = dialog.set_directory(start);
        }
        if let Some(window) = &window {
            dialog = dialog.set_parent(window);
        }
        dialog.pick_folder()
    })
    .await
    .map_err(|e| format!("The folder dialog failed: {e}"))
}

#[cfg(not(windows))]
async fn pick_folder(_app: &AppHandle) -> Result<Option<PathBuf>, String> {
    Err("Picking a folder is only available on Windows".into())
}

/// Saves a change of the loot filter settings (under the settings save lock, like
/// `set_view_unit`).
async fn update_settings(
    state: &Arc<State>,
    change: impl FnOnce(&mut LootFilterSettings),
) -> Result<LootFilterSettings, String> {
    let _guard = state.save_lock.lock().await;
    let mut settings = state.settings();
    change(&mut settings.loot_filter);
    settings = settings.validated();
    let file = state.settings_file.clone();
    let to_save = settings.clone();
    tauri::async_runtime::spawn_blocking(move || crate::settings::save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;
    let saved = settings.loot_filter.clone();
    *state
        .settings
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = settings;
    Ok(saved)
}

/// The `*.filter` files of the confirmed folder (top level, names and sizes only).
#[tauri::command]
pub async fn filter_list(
    state: tauri::State<'_, Arc<State>>,
) -> Result<Vec<filter::store::FilterFile>, String> {
    let dir = confirmed_folder(&state)?;
    tauri::async_runtime::spawn_blocking(move || filter::store::list(&dir))
        .await
        .map_err(|e| format!("could not list the folder: {e}"))?
        .map_err(|e| e.to_string())
}

// ---- NeverSink -------------------------------------------------------------------------

fn neversink_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_cache_dir()
        .map_err(|_| "The app cache folder was not found".to_string())?
        .join("neversink")
        .join(neversink::VERSION))
}

fn cache_file(dir: &Path, pin: &Pin) -> PathBuf {
    dir.join(neversink::cache_name(pin))
}

fn pin_of(strictness: u8) -> Result<&'static Pin, String> {
    neversink::pin(strictness).ok_or_else(|| "Unknown strictness".to_string())
}

/// The NeverSink release this version knows and which files are already downloaded.
#[tauri::command]
pub async fn filter_neversink_status(app: AppHandle) -> Result<NeverSinkStatus, String> {
    let dir = neversink_dir(&app)?;
    Ok(NeverSinkStatus {
        version: neversink::VERSION,
        license: neversink::LICENSE,
        repository: neversink::REPOSITORY,
        files: neversink::PINS
            .iter()
            .map(|p| NeverSinkFile {
                strictness: p.strictness,
                label: p.label,
                size: p.size,
                cached: neversink::read_cached(&dir, p).is_some(),
            })
            .collect(),
    })
}

/// Downloads one NeverSink file (only on the player's click), checks its size and SHA-256
/// against the pin, and keeps it in the app cache folder.
#[tauri::command]
pub async fn filter_download_neversink(app: AppHandle, strictness: u8) -> Result<(), String> {
    let pin = pin_of(strictness)?;
    let dir = neversink_dir(&app)?;
    if neversink::read_cached(&dir, pin).is_some() {
        return Ok(());
    }
    let bytes = download(pin).await?;
    pin.verify(&bytes)
        .map_err(|e| format!("The download was refused: {e}"))?;
    tauri::async_runtime::spawn_blocking(move || -> std::io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        let target = cache_file(&dir, pin);
        let part = target.with_extension("part");
        std::fs::write(&part, &bytes)?;
        std::fs::rename(&part, &target)
    })
    .await
    .map_err(|e| format!("Saving the download failed: {e}"))?
    .map_err(|e| format!("Saving the download failed: {}", e.kind()))?;
    log::info!("downloaded NeverSink's filter {}", pin.label);
    Ok(())
}

async fn download(pin: &Pin) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("exiled/", env!("CARGO_PKG_VERSION")))
        .timeout(DOWNLOAD_TIMEOUT)
        .connect_timeout(Duration::from_secs(10))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "could not start the download".to_string())?;
    let mut response = client
        .get(pin.url())
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("The download failed ({})", reason(&e)))?;
    let limit = usize::try_from(pin.size).unwrap_or(usize::MAX);
    let mut bytes = Vec::with_capacity(limit.min(1 << 20));
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("The download failed ({})", reason(&e)))?
    {
        if bytes.len() + chunk.len() > limit {
            return Err("The download is larger than expected".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// A reqwest error without its URL.
fn reason(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timed out"
    } else if e.is_connect() {
        "no connection"
    } else if e.is_status() {
        "the server refused"
    } else {
        "network error"
    }
}

// ---- Preview and save ------------------------------------------------------------------

/// The base filter: its name, text and credit lines.
struct Base {
    name: String,
    text: String,
    credit: &'static [&'static str],
}

enum BaseState {
    Ready(Base),
    NeedsDownload,
}

async fn load_base(app: &AppHandle, state: &State, source: &Source) -> Result<BaseState, String> {
    match source {
        Source::Own { name } => {
            let dir = confirmed_folder(state)?;
            let name = name.clone();
            let read_name = name.clone();
            let text =
                tauri::async_runtime::spawn_blocking(move || filter::store::read(&dir, &read_name))
                    .await
                    .map_err(|e| format!("could not read the filter: {e}"))?
                    .map_err(|e| e.to_string())?;
            Ok(BaseState::Ready(Base {
                name,
                text,
                credit: &[],
            }))
        }
        Source::Neversink { strictness } => {
            let pin = pin_of(*strictness)?;
            let dir = neversink_dir(app)?;
            let text =
                tauri::async_runtime::spawn_blocking(move || neversink::read_cached(&dir, pin))
                    .await
                    .map_err(|e| format!("could not read the download: {e}"))?;
            Ok(match text {
                Some(text) => BaseState::Ready(Base {
                    name: pin.file.to_string(),
                    text,
                    credit: &neversink::CREDIT,
                }),
                None => BaseState::NeedsDownload,
            })
        }
    }
}

/// The build's blocks inputs: the profile and a short label for the header.
async fn build_inputs(
    state: &State,
) -> Result<(Option<domain::BuildProfile>, Option<String>), String> {
    let Some(build) = state.builds.active().await? else {
        return Ok((None, None));
    };
    let profile = build.profile();
    let label = [
        profile.ascendancy.clone().or(profile.class_name.clone()),
        profile.main_skill.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    Ok((Some(profile), Some(label).filter(|l| !l.is_empty())))
}

/// poe2scout's prices by name; `None` when poe2scout is not reachable (the tiers are then
/// left out with a warning, never guessed).
async fn prices(state: &State, wanted: bool) -> Option<Prices> {
    if !wanted {
        return None;
    }
    let lists = state.pricer.price_lists().await.ok()?;
    Some(Prices {
        league: lists.league,
        unit: lists.unit,
        divine_price: lists.divine_price,
        currency: lists.currency,
        uniques: lists.uniques,
    })
}

/// The base and class names the game is known to accept: the loaded league's data (never
/// the bundled synthetic league, whose names are made up) and the exact values of the
/// filter the new one is built on.
fn known_names(state: &State, base_text: Option<&str>, prices: Option<&Prices>) -> Known {
    let (bases, classes): (Vec<String>, Vec<String>) = crate::crafting::loaded_planner(state)
        .filter(|p| !p.league().eq_ignore_ascii_case("synthetic"))
        .map(|p| {
            let data = p.engine().data();
            (
                data.bases.iter().map(|b| b.name.clone()).collect(),
                data.classes.iter().map(|c| c.name.clone()).collect(),
            )
        })
        .unwrap_or_default();
    // The league's `bases` have no currency: its names come from the price list the tiers
    // are made from (poe2scout).
    let priced = prices
        .into_iter()
        .flat_map(|p| p.currency.iter().map(|(n, _)| n.clone()));
    let known = Known::new(bases, classes).with_currency(priced);
    match base_text.map(filter::Document::parse) {
        Some(Ok(doc)) => known.with_filter(&doc),
        _ => known,
    }
}

/// Why the save was refused, as `filter-save:<code>[:<value>]` for the panel to translate
/// (the panel falls back to the English text after the last colon-free part).
fn save_refusal(e: &ComposeError) -> String {
    match e {
        ComposeError::Unknown(name) => format!("filter-save:unknown_name:{name}"),
        ComposeError::Malformed(line) => format!("filter-save:malformed_line:{line}"),
        other => format!("The filter was not offered for saving: {other}"),
    }
}

/// Generates the blocks and summarizes the base, without writing anything.
#[tauri::command]
pub async fn filter_preview(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    request: Request,
) -> Result<Preview, String> {
    let state = state.inner().clone();
    let options = request.options.clamped();
    let base = load_base(&app, &state, &request.source).await?;
    let (profile, _) = build_inputs(&state).await?;
    let prices = prices(&state, options.price_tiers).await;
    let known = known_names(
        &state,
        match &base {
            BaseState::Ready(b) => Some(b.text.as_str()),
            BaseState::NeedsDownload => None,
        },
        prices.as_ref(),
    );
    let generated = filter::generate(profile.as_ref(), prices.as_ref(), &options, &known);
    let (summary, output_name, needs_download) = match base {
        BaseState::Ready(base) => {
            let text = base.text.clone();
            let summary = tauri::async_runtime::spawn_blocking(move || {
                filter::Document::parse(&text)
                    .map(|d| filter::info(&d))
                    .map(|info| (info, text.len()))
            })
            .await
            .map_err(|e| format!("could not read the filter: {e}"))?
            .map_err(|e| e.to_string())?;
            let output = filter::output_file_name(&base.name);
            (
                Some(BaseSummary {
                    name: base.name,
                    size: summary.1,
                    info: summary.0,
                }),
                Some(output),
                false,
            )
        }
        BaseState::NeedsDownload => (None, None, true),
    };
    Ok(Preview {
        base: summary,
        needs_download,
        generated,
        output_name,
        has_build: profile.is_some(),
        price_league: prices.map(|p| p.league),
    })
}

/// Composes the new filter and saves it through the Save dialog (only on the click of
/// **Save filter**). Returns the saved file's name, `None` when the player cancelled. The
/// original filter is read, never changed; the game is never told anything.
#[tauri::command]
pub async fn filter_save(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    request: Request,
) -> Result<Option<String>, String> {
    let state = state.inner().clone();
    let options = request.options.clamped();
    let base = match load_base(&app, &state, &request.source).await? {
        BaseState::Ready(base) => base,
        BaseState::NeedsDownload => return Err("Download NeverSink's filter first".into()),
    };
    let (profile, build_label) = build_inputs(&state).await?;
    let prices = prices(&state, options.price_tiers).await;
    let known = known_names(&state, Some(&base.text), prices.as_ref());
    let generated = filter::generate(profile.as_ref(), prices.as_ref(), &options, &known);
    if generated.blocks.is_empty() {
        return Err("Nothing to add: turn an option on or import a build".into());
    }
    let mode = if state.settings().loot_filter.import_mode
        && matches!(request.source, Source::Own { .. })
    {
        Mode::Import
    } else {
        Mode::Copy
    };
    let date = filter::utc_date(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    let price_league = prices.as_ref().map(|p| p.league.clone());
    let name = base.name.clone();
    let text = tauri::async_runtime::spawn_blocking(move || {
        let meta = filter::Meta {
            exiled_version: env!("CARGO_PKG_VERSION"),
            date: &date,
            build_name: build_label.as_deref(),
            price_league: price_league
                .as_deref()
                .filter(|_| generated.thresholds.is_some()),
            credit: base.credit,
        };
        filter::compose(&base.text, &base.name, &generated, &meta, mode, &known)
    })
    .await
    .map_err(|e| format!("could not build the filter: {e}"))?
    .map_err(|e| save_refusal(&e))?;

    let start = save_start(&app, &state);
    fs_save::save_new_file(
        &app,
        SaveFile {
            title: "Save the new loot filter",
            type_name: "Path of Exile 2 item filter",
            extension: "filter",
            file_name: fs_save::free_name(&start, &filter::output_file_name(&name)),
            start,
            contents: text,
            replace: false,
            name_prefix: Some(filter::OUTPUT_PREFIX),
        },
    )
    .await
}

/// Where the Save dialog starts: the confirmed folder when it exists, else Documents.
fn save_start(app: &AppHandle, state: &State) -> PathBuf {
    state
        .settings()
        .loot_filter
        .folder
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| app.path().document_dir().ok())
        .unwrap_or_default()
}

/// Opens FilterBlade in the browser (a fixed URL, never one from the webview). Only the
/// player's click on **Open FilterBlade** gets here; exiled sends nothing to the site.
#[tauri::command]
pub fn open_filterblade() -> Result<(), String> {
    crate::agent::open_in_browser(FILTERBLADE_URL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filterblade_url_is_the_one_the_filters_publish() {
        assert_eq!(FILTERBLADE_URL, "https://www.FilterBlade.xyz?game=Poe2");
    }

    #[test]
    fn requests_read_from_the_ui_shape() {
        let r: Request = serde_json::from_str(
            r#"{"source":{"kind":"neversink","strictness":2},"options":{"hide_useless":true}}"#,
        )
        .unwrap();
        assert!(matches!(r.source, Source::Neversink { strictness: 2 }));
        assert!(r.options.hide_useless && r.options.highlight_bases);
        let r: Request =
            serde_json::from_str(r#"{"source":{"kind":"own","name":"a.filter"}}"#).unwrap();
        assert!(matches!(r.source, Source::Own { .. }));
        assert!(serde_json::from_str::<Request>(r#"{"source":{"kind":"url","u":"x"}}"#).is_err());
    }

    #[test]
    fn unknown_strictness_is_refused() {
        assert!(pin_of(6).is_ok());
        assert!(pin_of(7).is_err());
    }

    #[test]
    fn cache_names_are_ours_not_the_repository_names() {
        let dir = Path::new("cache");
        let name = cache_file(dir, pin_of(2).unwrap());
        assert_eq!(name, dir.join("2-SEMI-STRICT.filter"));
    }
}
