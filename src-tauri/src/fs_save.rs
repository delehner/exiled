//! The one guarded writer into a game folder, shared by the guide's **Save .build**, the Build
//! view's **Export .build** and the loot filter's **Save filter** (CLAUDE.md, the two write
//! exceptions).
//!
//! Only on the player's click (the caller is a command), only to the path the player
//! confirms in a native Save dialog (`rfd`, Windows), and only a file the dialog's name
//! points at: never a folder, never a rename, never a delete. A `.build` may replace the
//! file the dialog asked about (`replace`); a `.filter` only ever creates a new file (the
//! player's own filters sit next to it), and its name must start with a fixed prefix.
//! Nothing is written when the player cancels. One dialog at a time.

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
    /// Replace an existing file the dialog asked about. `false`: only ever create a new file.
    pub replace: bool,
    /// The saved name must start with this (the generated filter: `exiled - `).
    pub name_prefix: Option<&'static str>,
}

static BUSY: AtomicBool = AtomicBool::new(false);

/// Holds the "a Save dialog is open" flag until dropped.
pub struct Busy;

impl Busy {
    pub fn take() -> Result<Busy, String> {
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
pub async fn save_new_file(app: &AppHandle, file: SaveFile) -> Result<Option<String>, String> {
    Ok(save_file(app, file).await?.map(|path| {
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string()
    }))
}

/// [`save_new_file`], returning the saved file's full path.
#[cfg(windows)]
pub async fn save_file(app: &AppHandle, file: SaveFile) -> Result<Option<PathBuf>, String> {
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
    let (replace, prefix) = (file.replace, file.name_prefix);
    let folder = path.parent().map(std::path::Path::to_path_buf);
    let saved = tauri::async_runtime::spawn_blocking(move || {
        write_confirmed(path, extension, &contents, replace, prefix)
    })
    .await
    .map_err(|e| format!("Saving failed: {e}"))??;
    log::info!("saved a .{extension} file");
    Ok(Some(folder.unwrap_or_default().join(saved)))
}

#[cfg(not(windows))]
pub async fn save_file(_app: &AppHandle, file: SaveFile) -> Result<Option<PathBuf>, String> {
    let _busy = Busy::take()?;
    Err(format!(
        "Saving a .{} file is only available on Windows",
        file.extension
    ))
}

/// Writes `text` to the path the dialog returned. With `replace`, a name the dialog asked
/// about may be replaced; a name we change (adding `extension`) it did not ask about, so
/// that file is only created. Without `replace` the file is always created new. A name
/// not starting with `prefix` is refused. Returns the file's name.
#[cfg_attr(not(windows), allow(dead_code))]
fn write_confirmed(
    mut path: PathBuf,
    extension: &str,
    text: &str,
    replace: bool,
    prefix: Option<&str>,
) -> Result<String, String> {
    use std::io::Write;

    let has_extension = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(extension));
    if !has_extension {
        // The extension is appended, not substituted ("a.b" -> "a.b.filter").
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{extension}"));
        path.set_file_name(name);
    }
    let create_new = !replace || !has_extension;
    let saved = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    if let Some(prefix) = prefix
        && !saved.starts_with(prefix)
    {
        return Err(format!("The file name must start with \"{prefix}\""));
    }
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
        .and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            f.sync_all()
        })
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => format!(
                "A file with that name already exists and was not replaced; save again with another name, such as \"{}\"",
                free_name(path.parent().unwrap_or(std::path::Path::new("")), &saved)
            ),
            kind => format!("Saving failed: {kind}"),
        })?;
    Ok(saved)
}

/// `name`, or `<stem> (2).<ext>`, `(3)`... when a file of that name is already in `dir`.
pub fn free_name(dir: &std::path::Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (name, String::new()),
    };
    (2..1000)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|c| !dir.join(c).exists())
        .unwrap_or_else(|| name.to_string())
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
    fn replace_only_when_asked_and_only_what_the_dialog_asked_about() {
        let d = dir("replace");
        std::fs::write(d.join("a.build"), "old").unwrap();
        assert_eq!(
            write_confirmed(d.join("a.build"), "build", "new", true, None).unwrap(),
            "a.build"
        );
        assert_eq!(std::fs::read_to_string(d.join("a.build")).unwrap(), "new");
        // Without `replace` (a .filter) an existing file is never touched.
        let err = write_confirmed(d.join("a.build"), "build", "x", false, None).unwrap_err();
        assert!(err.contains("not replaced"));
        assert_eq!(std::fs::read_to_string(d.join("a.build")).unwrap(), "new");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_name_we_changed_is_only_created_and_the_extension_is_case_insensitive() {
        let d = dir("create-new");
        std::fs::write(d.join("a.filter"), "keep").unwrap();
        let err = write_confirmed(d.join("a"), "filter", "new", true, None).unwrap_err();
        assert!(err.contains("already exists"));
        assert_eq!(std::fs::read_to_string(d.join("a.filter")).unwrap(), "keep");
        assert_eq!(
            write_confirmed(d.join("b"), "filter", "x", true, None).unwrap(),
            "b.filter"
        );
        assert_eq!(
            write_confirmed(d.join("c.FILTER"), "filter", "x", false, None).unwrap(),
            "c.FILTER"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_prefix_is_enforced_and_nothing_is_written_without_it() {
        let d = dir("prefix");
        std::fs::write(d.join("Mine.filter"), "player's").unwrap();
        let err = write_confirmed(
            d.join("Mine.filter"),
            "filter",
            "x",
            false,
            Some("exiled - "),
        )
        .unwrap_err();
        assert!(err.contains("must start with"));
        assert_eq!(
            std::fs::read_to_string(d.join("Mine.filter")).unwrap(),
            "player's"
        );
        assert_eq!(
            write_confirmed(
                d.join("exiled - Mine.filter"),
                "filter",
                "x",
                false,
                Some("exiled - ")
            )
            .unwrap(),
            "exiled - Mine.filter"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn free_names_count_up() {
        let d = dir("free");
        assert_eq!(free_name(&d, "exiled - A.filter"), "exiled - A.filter");
        std::fs::write(d.join("exiled - A.filter"), "x").unwrap();
        assert_eq!(free_name(&d, "exiled - A.filter"), "exiled - A (2).filter");
        std::fs::write(d.join("exiled - A (2).filter"), "x").unwrap();
        assert_eq!(free_name(&d, "exiled - A.filter"), "exiled - A (3).filter");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn never_creates_a_folder() {
        let d = dir("no-folder");
        let err = write_confirmed(d.join("missing").join("a.build"), "build", "x", true, None)
            .unwrap_err();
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
