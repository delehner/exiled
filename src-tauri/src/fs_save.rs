//! The one guarded writer into a game folder, shared by the guide's **Save .build** and the
//! loot filter's **Save filter** (CLAUDE.md, the two write exceptions).
//!
//! Only on the player's click (the caller is a command), only to the path the player
//! confirms in a native Save dialog (`rfd`, Windows), and only a file the dialog's name
//! points at: never a folder, never a rename, never a delete, never a replace the dialog
//! did not ask about. Nothing is written when the player cancels. One dialog at a time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::AppHandle;
#[cfg(windows)]
use tauri::Manager;

/// What to offer in the Save dialog.
pub struct SaveFile {
    /// Dialog title.
    pub title: &'static str,
    /// What the type filter calls the files (e.g. "Path of Exile 2 build").
    pub type_name: &'static str,
    /// Extension without the dot (`build`, `filter`).
    pub extension: &'static str,
    /// Where the dialog starts; the caller picks a folder that exists.
    pub start: PathBuf,
    /// The suggested file name.
    pub file_name: String,
    pub contents: String,
}

static BUSY: AtomicBool = AtomicBool::new(false);

/// Holds the "a Save dialog is open" flag until dropped.
struct Busy;

impl Busy {
    fn take() -> Result<Busy, String> {
        BUSY.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Busy)
            .map_err(|_| "A Save dialog is already open".to_string())
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Shows the Save dialog and, when the player confirms, writes the file. Returns the saved
/// file's name, `None` when the player cancelled.
#[cfg(windows)]
pub async fn save_new_file(app: &AppHandle, file: SaveFile) -> Result<Option<String>, String> {
    let _busy = Busy::take()?;
    let window = app.get_webview_window("overlay");
    let extension = file.extension;
    let start = file.start.clone();
    let name = file.file_name.clone();
    let (title, type_name) = (file.title, file.type_name);
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new()
            .set_title(title)
            .set_directory(&start)
            .set_file_name(&name)
            .add_filter(type_name, &[extension]);
        if let Some(window) = &window {
            dialog = dialog.set_parent(window);
        }
        // IFileSaveDialog: asks before replacing an existing file (FOS_OVERWRITEPROMPT is
        // a Save dialog default).
        dialog.save_file()
    })
    .await
    .map_err(|e| format!("The Save dialog failed: {e}"))?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let contents = file.contents;
    let saved =
        tauri::async_runtime::spawn_blocking(move || write_confirmed(path, extension, &contents))
            .await
            .map_err(|e| format!("Saving failed: {e}"))??;
    log::info!("saved a .{extension} file");
    Ok(Some(saved))
}

#[cfg(not(windows))]
pub async fn save_new_file(_app: &AppHandle, file: SaveFile) -> Result<Option<String>, String> {
    let _busy = Busy::take()?;
    Err(format!(
        "Saving a .{} file is only available on Windows",
        file.extension
    ))
}

/// Writes `text` to the path the dialog returned. The dialog asked about the name it
/// returned; a name we change (adding `extension`) it did not ask about, so that file is
/// only created, never replaced. Returns the file's name.
#[cfg_attr(not(windows), allow(dead_code))]
fn write_confirmed(mut path: PathBuf, extension: &str, text: &str) -> Result<String, String> {
    use std::io::Write;

    let create_new = path.extension().and_then(|e| e.to_str()) != Some(extension);
    if create_new {
        path.set_extension(extension);
    }
    let saved = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    if create_new {
        options.create_new(true);
    } else {
        // Confirmed in the dialog, which asks before replacing an existing file.
        options.create(true).truncate(true);
    }
    options
        .open(&path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                "A file with that name already exists; save again with another name".to_string()
            }
            kind => format!("Saving failed: {kind}"),
        })?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("exiled-fs-save-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn writes_the_confirmed_name_and_replaces_only_what_the_dialog_asked_about() {
        let d = dir("replace");
        std::fs::write(d.join("a.filter"), "old").unwrap();
        // The dialog returned an existing name with the right extension (it asked).
        assert_eq!(
            write_confirmed(d.join("a.filter"), "filter", "new").unwrap(),
            "a.filter"
        );
        assert_eq!(std::fs::read_to_string(d.join("a.filter")).unwrap(), "new");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_name_we_changed_is_only_created() {
        let d = dir("create-new");
        std::fs::write(d.join("a.filter"), "keep").unwrap();
        // The player typed "a": we add the extension, and the existing file stays.
        let err = write_confirmed(d.join("a"), "filter", "new").unwrap_err();
        assert!(err.contains("already exists"));
        assert_eq!(std::fs::read_to_string(d.join("a.filter")).unwrap(), "keep");
        assert_eq!(
            write_confirmed(d.join("b"), "filter", "x").unwrap(),
            "b.filter"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn never_creates_a_folder() {
        let d = dir("no-folder");
        let err = write_confirmed(d.join("missing").join("a.build"), "build", "x").unwrap_err();
        assert!(err.starts_with("Saving failed"));
        assert!(!d.join("missing").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn one_dialog_at_a_time() {
        let first = Busy::take().unwrap();
        assert!(Busy::take().is_err());
        drop(first);
        assert!(Busy::take().is_ok());
    }
}
