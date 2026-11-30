//! Default `Client.txt` locations on Windows.
//!
//! - Steam: `<library>\steamapps\common\Path of Exile 2\logs\Client.txt`, for the main
//!   Steam folder and every library listed in `steamapps\libraryfolders.vdf`.
//! - Standalone (GGG installer): `<Program Files (x86) or Program Files>\Grinding Gear
//!   Games\Path of Exile 2\logs\Client.txt`.
//!
//! Other installs are set by hand in the settings.

use std::path::{Path, PathBuf};

const GAME_DIR: &str = "Path of Exile 2";
const LOG: [&str; 2] = ["logs", "Client.txt"];

/// The first candidate that exists, read from the environment (`ProgramFiles(x86)`,
/// `ProgramFiles`) and Steam's library list. `None` on other systems or when the game is
/// not found.
pub fn discover() -> Option<PathBuf> {
    let x86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let vdf = x86.as_ref().and_then(|dir| {
        std::fs::read_to_string(steam_dir(dir).join("steamapps").join("libraryfolders.vdf")).ok()
    });
    candidates(x86.as_deref(), pf.as_deref(), vdf.as_deref())
        .into_iter()
        .find(|path| path.is_file())
}

/// Every place `Client.txt` may be, most likely first, without touching the disk.
/// `libraryfolders_vdf` is the text of Steam's `steamapps\libraryfolders.vdf`.
pub fn candidates(
    program_files_x86: Option<&Path>,
    program_files: Option<&Path>,
    libraryfolders_vdf: Option<&str>,
) -> Vec<PathBuf> {
    let mut libraries: Vec<PathBuf> = Vec::new();
    if let Some(x86) = program_files_x86 {
        libraries.push(steam_dir(x86));
    }
    if let Some(vdf) = libraryfolders_vdf {
        libraries.extend(steam_library_paths(vdf));
    }

    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |path: PathBuf| {
        if !out.iter().any(|p| same_path(p, &path)) {
            out.push(path);
        }
    };
    for library in libraries {
        push(log_in(
            &library.join("steamapps").join("common").join(GAME_DIR),
        ));
    }
    for root in [program_files_x86, program_files].into_iter().flatten() {
        push(log_in(&root.join("Grinding Gear Games").join(GAME_DIR)));
    }
    out
}

/// Library folders in Steam's `libraryfolders.vdf`: the values of its `"path"` keys, with
/// `\\` unescaped.
pub fn steam_library_paths(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("\"path\"")?.trim();
            let value = rest.strip_prefix('"')?.strip_suffix('"')?;
            (!value.is_empty()).then(|| PathBuf::from(value.replace("\\\\", "\\")))
        })
        .collect()
}

fn steam_dir(program_files_x86: &Path) -> PathBuf {
    program_files_x86.join("Steam")
}

fn log_in(game: &Path) -> PathBuf {
    game.join(LOG[0]).join(LOG[1])
}

/// Windows paths compare without case, either separator.
fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VDF: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"2694490"		"123"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}
"#;

    #[test]
    fn library_paths() {
        assert_eq!(
            steam_library_paths(VDF),
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
        assert!(steam_library_paths("garbage\n\"path\"\n\"path\" \"\"").is_empty());
    }

    #[test]
    fn candidates_in_order_without_duplicates() {
        let got = candidates(
            Some(Path::new(r"C:\Program Files (x86)")),
            Some(Path::new(r"C:\Program Files")),
            Some(VDF),
        );
        let s: Vec<String> = got
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(
            s,
            vec![
                "C:/Program Files (x86)/Steam/steamapps/common/Path of Exile 2/logs/Client.txt",
                "D:/SteamLibrary/steamapps/common/Path of Exile 2/logs/Client.txt",
                "C:/Program Files (x86)/Grinding Gear Games/Path of Exile 2/logs/Client.txt",
                "C:/Program Files/Grinding Gear Games/Path of Exile 2/logs/Client.txt",
            ]
        );
        assert!(candidates(None, None, None).is_empty());
    }
}
