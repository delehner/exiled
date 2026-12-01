//! Read-only access to the player's filter folder: the only file access of this crate.
//!
//! Lists the `*.filter` files at the top of a folder (never subfolders such as
//! `OnlineFilters`, never links) and reads one, bounded. Nothing here writes, creates,
//! renames or deletes, and files are opened with the shared access Rust's `File::open`
//! gives on Windows, so the game's own reading is never blocked.

use std::fs;
use std::io::Read;
use std::path::Path;

use serde::Serialize;

use crate::MAX_BYTES;

/// At most this many files are listed.
pub const MAX_FILES: usize = 300;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the folder could not be read")]
    Folder,
    #[error("not a filter file name")]
    Name,
    #[error("the file could not be read")]
    Read,
    #[error("the file is larger than {MAX_BYTES} bytes")]
    TooLarge,
    #[error("the file is not UTF-8 text")]
    NotUtf8,
}

/// A `*.filter` file of the folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FilterFile {
    pub name: String,
    pub size: u64,
    /// Last change, Unix seconds.
    pub modified: Option<u64>,
    /// Over [`MAX_BYTES`]: listed, but it will not be read.
    pub too_large: bool,
}

/// The `*.filter` files directly in `dir`, by name.
pub fn list(dir: &Path) -> Result<Vec<FilterFile>, StoreError> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).map_err(|_| StoreError::Folder)?.flatten() {
        // `symlink_metadata`: a link is not followed, so a link to elsewhere is not listed.
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !meta.is_file() || !is_filter_name(&name) {
            continue;
        }
        files.push(FilterFile {
            too_large: meta.len() > MAX_BYTES as u64,
            size: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
            name,
        });
    }
    files.sort_by_key(|f| f.name.to_lowercase());
    files.truncate(MAX_FILES);
    Ok(files)
}

/// A plain file name ending in `.filter`: no path, no `..`, no control characters.
pub fn is_filter_name(name: &str) -> bool {
    name.len() <= 255
        && name.len() > ".filter".len()
        && name.to_ascii_lowercase().ends_with(".filter")
        && !name.contains(['/', '\\', ':', '\0'])
        && !name.starts_with('.')
        && !name.chars().any(char::is_control)
}

/// Reads the file `name` of `dir`, at most [`MAX_BYTES`], as UTF-8.
pub fn read(dir: &Path, name: &str) -> Result<String, StoreError> {
    if !is_filter_name(name) {
        return Err(StoreError::Name);
    }
    let path = dir.join(name);
    let meta = fs::symlink_metadata(&path).map_err(|_| StoreError::Read)?;
    if !meta.is_file() {
        return Err(StoreError::Read);
    }
    if meta.len() > MAX_BYTES as u64 {
        return Err(StoreError::TooLarge);
    }
    let file = fs::File::open(&path).map_err(|_| StoreError::Read)?;
    let mut bytes = Vec::new();
    // One byte over the limit tells a file that grew since the check.
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| StoreError::Read)?;
    if bytes.len() > MAX_BYTES {
        return Err(StoreError::TooLarge);
    }
    String::from_utf8(bytes).map_err(|_| StoreError::NotUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("exiled-filter-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lists_only_top_level_filter_files() {
        let d = dir("list");
        fs::write(d.join("b.filter"), "Show\n").unwrap();
        fs::write(d.join("a.filter"), "Show\nHide\n").unwrap();
        fs::write(d.join("notes.txt"), "x").unwrap();
        fs::create_dir_all(d.join("OnlineFilters")).unwrap();
        fs::write(d.join("OnlineFilters").join("c.filter"), "x").unwrap();
        fs::create_dir_all(d.join("dir.filter")).unwrap();
        let names: Vec<_> = list(&d).unwrap().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["a.filter", "b.filter"]);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        assert!(matches!(
            list(Path::new("/definitely/not/here/exiled")),
            Err(StoreError::Folder)
        ));
    }

    #[test]
    fn reads_text_and_refuses_bad_names() {
        let d = dir("read");
        fs::write(d.join("a.filter"), "Show\r\n").unwrap();
        assert_eq!(read(&d, "a.filter").unwrap(), "Show\r\n");
        fs::write(d.join("Upper.FILTER"), "Show\n").unwrap();
        assert!(read(&d, "Upper.FILTER").is_ok());
        for bad in [
            "../a.filter",
            "sub/a.filter",
            "a.txt",
            ".filter",
            "..\\a.filter",
            "c:a.filter",
            ".hidden.filter",
        ] {
            assert!(matches!(read(&d, bad), Err(StoreError::Name)), "{bad}");
        }
        assert!(matches!(read(&d, "missing.filter"), Err(StoreError::Read)));
        fs::write(d.join("latin.filter"), [0x53, 0xE9]).unwrap();
        assert!(matches!(read(&d, "latin.filter"), Err(StoreError::NotUtf8)));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn refuses_files_over_the_limit() {
        let d = dir("big");
        let big = vec![b'#'; MAX_BYTES + 1];
        fs::write(d.join("big.filter"), &big).unwrap();
        assert!(matches!(read(&d, "big.filter"), Err(StoreError::TooLarge)));
        let listed = list(&d).unwrap();
        assert!(listed[0].too_large);
        fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_neither_listed_nor_read() {
        let d = dir("link");
        fs::write(d.join("real.filter"), "Show\n").unwrap();
        std::os::unix::fs::symlink(d.join("real.filter"), d.join("link.filter")).unwrap();
        let names: Vec<_> = list(&d).unwrap().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["real.filter"]);
        assert!(matches!(read(&d, "link.filter"), Err(StoreError::Read)));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn reading_does_not_change_the_file() {
        let d = dir("same");
        fs::write(d.join("a.filter"), "Show\n").unwrap();
        let before = fs::metadata(d.join("a.filter"))
            .unwrap()
            .modified()
            .unwrap();
        let _ = read(&d, "a.filter").unwrap();
        let _ = list(&d).unwrap();
        assert_eq!(fs::read_to_string(d.join("a.filter")).unwrap(), "Show\n");
        assert_eq!(
            fs::metadata(d.join("a.filter"))
                .unwrap()
                .modified()
                .unwrap(),
            before
        );
        fs::remove_dir_all(&d).unwrap();
    }
}
