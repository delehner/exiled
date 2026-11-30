//! League data as published files: one bundle per league version, downloaded and cached by
//! the app, checked against the SHA-256 the index announces.
//!
//! The game-derived data is not in the repository. `cargo xtask crafting-publish` builds a
//! bundle per league and an index; the release workflow uploads them next to the updater
//! files (`https://exiled.denilsonlehner.com/updates/crafting-data/`):
//!
//! - `index.json` (no cache): every league with the path, size and SHA-256 of its bundle;
//! - `<id>/<sha256>.json` (immutable, cached a year): the league's files in one JSON.
//!
//! [`LeagueStore::load`] fetches the index, reuses the cached bundle when its hash still
//! matches, else downloads, verifies (size, hash, the loader and the engine accept it) and
//! caches it. Any failure falls back to the newest valid cached bundle, then to the caller's
//! bundled data (the synthetic fixture), and says why. This crate does no network itself:
//! the app passes a [`Fetch`] (HTTPS, run off the UI thread).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::engine::Engine;
use crate::loader::{League, LeagueFiles, LoadError};

/// Format of [`Bundle`] and [`Index`].
pub const BUNDLE_FORMAT: u32 = 1;
/// Largest index accepted.
pub const MAX_INDEX_BYTES: u64 = 1 << 20;
/// Largest bundle accepted (a league is ~2 MB).
pub const MAX_BUNDLE_BYTES: u64 = 64 << 20;
/// The files a bundle carries, by name; `essences.json` and `omens.json` may be missing.
pub const BUNDLE_FILES: [&str; 8] = [
    "manifest.json",
    "bases.json",
    "mods.json",
    "pools.json",
    "rules.json",
    "currencies.json",
    "essences.json",
    "omens.json",
];

/// Files a league folder or bundle may leave out.
const OPTIONAL_FILES: [&str; 2] = ["essences.json", "omens.json"];

/// Every league published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub format: u32,
    pub leagues: Vec<IndexEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexEntry {
    /// Folder name (`forbidden-rites`): lowercase letters, digits and `-`.
    pub id: String,
    /// League name as the game and poe2scout show it.
    pub league: String,
    pub game_version: String,
    /// Bundle path relative to the index (`<id>/<sha256>.json`).
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

/// One league's files in one JSON document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub format: u32,
    pub id: String,
    /// File name → its JSON.
    pub files: BTreeMap<String, serde_json::Value>,
}

/// Lowercase hex SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn valid_hash(h: &str) -> bool {
    h.len() == 64
        && h.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

impl Bundle {
    /// Reads a league folder into a bundle (what the publisher uploads).
    pub fn from_dir(id: &str, dir: &Path) -> Result<Self, LoadError> {
        if !valid_id(id) {
            return Err(LoadError {
                file: dir.display().to_string(),
                message: format!("bad league id `{id}`"),
            });
        }
        let mut files = BTreeMap::new();
        for name in BUNDLE_FILES {
            let path = dir.join(name);
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e)
                    if e.kind() == std::io::ErrorKind::NotFound
                        && OPTIONAL_FILES.contains(&name) =>
                {
                    continue;
                }
                Err(e) => {
                    return Err(LoadError {
                        file: name.into(),
                        message: format!("reading {}: {e}", path.display()),
                    });
                }
            };
            let value = serde_json::from_str(&text).map_err(|e| LoadError {
                file: name.into(),
                message: e.to_string(),
            })?;
            files.insert(name.to_string(), value);
        }
        Ok(Self {
            format: BUNDLE_FORMAT,
            id: id.into(),
            files,
        })
    }

    /// Compact JSON, the bytes that are hashed and published.
    pub fn to_bytes(&self) -> Vec<u8> {
        // Serializing a tree of plain JSON values can't fail.
        serde_json::to_vec(self).unwrap_or_default()
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, LoadError> {
        let bundle: Bundle = serde_json::from_slice(bytes).map_err(|e| LoadError {
            file: "bundle".into(),
            message: e.to_string(),
        })?;
        if bundle.format != BUNDLE_FORMAT {
            return Err(LoadError {
                file: "bundle".into(),
                message: format!(
                    "format {} (this build reads {BUNDLE_FORMAT})",
                    bundle.format
                ),
            });
        }
        Ok(bundle)
    }

    pub fn league(&self) -> Result<League, LoadError> {
        let text = |name: &str| -> Result<Option<String>, LoadError> {
            Ok(self.files.get(name).map(|v| v.to_string()))
        };
        let required = |name: &str| -> Result<String, LoadError> {
            text(name)?.ok_or_else(|| LoadError {
                file: name.into(),
                message: "missing from the bundle".into(),
            })
        };
        let (manifest, bases, mods, pools, rules, currencies) = (
            required("manifest.json")?,
            required("bases.json")?,
            required("mods.json")?,
            required("pools.json")?,
            required("rules.json")?,
            required("currencies.json")?,
        );
        let essences = text("essences.json")?;
        let omens = text("omens.json")?;
        League::from_files(&LeagueFiles {
            manifest: &manifest,
            bases: &bases,
            mods: &mods,
            pools: &pools,
            rules: &rules,
            currencies: &currencies,
            essences: essences.as_deref(),
            omens: omens.as_deref(),
        })
    }
}

/// HTTPS GET, given by the app. Must refuse bodies over `max_bytes`.
pub trait Fetch {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>, String>;
}

/// Where the league data in use came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DataOrigin {
    /// Downloaded now and verified.
    Downloaded,
    /// The cached bundle the index still announces.
    Current,
    /// An older cached bundle, because the current one could not be had. `since`: when the
    /// bundle was downloaded (seconds since the Unix epoch), when known. `reason` is for the
    /// log: the overlay says only that nothing newer is online.
    Stale { reason: String, since: Option<u64> },
    /// The data bundled with the app (synthetic), because nothing else was usable.
    Bundled { reason: String },
}

/// A league ready to use.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub league: League,
    pub origin: DataOrigin,
    /// Hash of the bundle in use (`None` for bundled data).
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

/// Downloads and caches league bundles.
#[derive(Debug, Clone)]
pub struct LeagueStore {
    /// `https://exiled.denilsonlehner.com/updates/crafting-data/index.json`.
    pub index_url: String,
    /// One folder per league under it, bundles named by their hash.
    pub cache_dir: PathBuf,
    /// Cached bundles kept per league (newest first), at least 1.
    pub keep: usize,
}

/// The published index.
pub const DEFAULT_INDEX_URL: &str =
    "https://exiled.denilsonlehner.com/updates/crafting-data/index.json";

impl LeagueStore {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            index_url: DEFAULT_INDEX_URL.into(),
            cache_dir: cache_dir.into(),
            keep: 2,
        }
    }

    /// The league `id`: current download or cache, else an older cache, else `bundled`.
    /// Never fails unless `bundled` itself fails.
    pub fn load(
        &self,
        id: &str,
        fetch: Option<&dyn Fetch>,
        bundled: impl FnOnce() -> Result<League, LoadError>,
    ) -> Result<Loaded, LoadError> {
        let reason = match fetch {
            Some(f) => match self.fresh(id, f) {
                Ok(loaded) => return Ok(loaded),
                Err(e) => e.0,
            },
            None => "offline".into(),
        };
        if let Some((league, sha, since)) = self.newest_cached(id) {
            return Ok(Loaded {
                league,
                origin: DataOrigin::Stale { reason, since },
                sha256: Some(sha),
            });
        }
        Ok(Loaded {
            league: bundled()?,
            origin: DataOrigin::Bundled { reason },
            sha256: None,
        })
    }

    fn fresh(&self, id: &str, fetch: &dyn Fetch) -> Result<Loaded, StoreError> {
        if !valid_id(id) {
            return Err(StoreError(format!("bad league id `{id}`")));
        }
        let bytes = fetch
            .get(&self.index_url, MAX_INDEX_BYTES)
            .map_err(|e| StoreError(format!("index: {e}")))?;
        let index: Index =
            serde_json::from_slice(&bytes).map_err(|e| StoreError(format!("index: {e}")))?;
        if index.format != BUNDLE_FORMAT {
            return Err(StoreError(format!("index format {}", index.format)));
        }
        let entry = index
            .leagues
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| StoreError(format!("league `{id}` is not published")))?;
        if !valid_hash(&entry.sha256) || entry.path != format!("{id}/{}.json", entry.sha256) {
            return Err(StoreError(format!("index entry for `{id}` is malformed")));
        }
        if entry.size > MAX_BUNDLE_BYTES {
            return Err(StoreError(format!(
                "bundle of {} bytes is too big",
                entry.size
            )));
        }
        let cached = self
            .cache_dir
            .join(id)
            .join(format!("{}.json", entry.sha256));
        if let Ok(league) = read_verified(&cached, &entry.sha256) {
            return Ok(Loaded {
                league,
                origin: DataOrigin::Current,
                sha256: Some(entry.sha256.clone()),
            });
        }
        let base = self
            .index_url
            .rsplit_once('/')
            .map_or(self.index_url.as_str(), |(b, _)| b);
        let url = format!("{base}/{}", entry.path);
        let bytes = fetch
            .get(&url, entry.size)
            .map_err(|e| StoreError(format!("bundle: {e}")))?;
        if bytes.len() as u64 != entry.size {
            return Err(StoreError(format!(
                "bundle is {} bytes, the index says {}",
                bytes.len(),
                entry.size
            )));
        }
        let league = verify(&bytes, &entry.sha256, id)?;
        self.store(id, &entry.sha256, &bytes)?;
        Ok(Loaded {
            league,
            origin: DataOrigin::Downloaded,
            sha256: Some(entry.sha256.clone()),
        })
    }

    fn store(&self, id: &str, sha: &str, bytes: &[u8]) -> Result<(), StoreError> {
        let dir = self.cache_dir.join(id);
        std::fs::create_dir_all(&dir).map_err(|e| StoreError(format!("cache: {e}")))?;
        let tmp = dir.join(format!("{sha}.part"));
        let path = dir.join(format!("{sha}.json"));
        std::fs::write(&tmp, bytes).map_err(|e| StoreError(format!("cache: {e}")))?;
        std::fs::rename(&tmp, &path).map_err(|e| StoreError(format!("cache: {e}")))?;
        // Keep the newest `keep` bundles.
        let mut files = cached_files(&dir);
        for old in files.drain(..).skip(self.keep.max(1)) {
            let _ = std::fs::remove_file(old.0);
        }
        Ok(())
    }

    /// The newest cached bundle of `id` that still verifies.
    fn newest_cached(&self, id: &str) -> Option<(League, String, Option<u64>)> {
        if !valid_id(id) {
            return None;
        }
        cached_files(&self.cache_dir.join(id))
            .into_iter()
            .find_map(|(path, sha)| {
                let league = read_verified(&path, &sha).ok()?;
                let since = std::fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs());
                Some((league, sha, since))
            })
    }
}

/// `(path, hash)` of the cached bundles in `dir`, newest first.
fn cached_files(dir: &Path) -> Vec<(PathBuf, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<(std::time::SystemTime, PathBuf, String)> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            let path = e.path();
            let sha = path
                .file_name()?
                .to_str()?
                .strip_suffix(".json")?
                .to_string();
            if !valid_hash(&sha) {
                return None;
            }
            let modified = e.metadata().ok()?.modified().ok()?;
            Some((modified, path, sha))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    out.into_iter().map(|(_, p, s)| (p, s)).collect()
}

fn read_verified(path: &Path, sha: &str) -> Result<League, StoreError> {
    let bytes = std::fs::read(path).map_err(|e| StoreError(e.to_string()))?;
    let id = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    verify(&bytes, sha, id)
}

/// Hash, format, id, loader and engine all agree, or the bytes are refused.
pub fn verify(bytes: &[u8], sha: &str, id: &str) -> Result<League, StoreError> {
    let got = sha256_hex(bytes);
    if got != sha {
        return Err(StoreError(format!("bundle hash {got} is not {sha}")));
    }
    let bundle = Bundle::parse(bytes).map_err(|e| StoreError(e.to_string()))?;
    if bundle.id != id {
        return Err(StoreError(format!(
            "bundle is `{}`, expected `{id}`",
            bundle.id
        )));
    }
    let league = bundle.league().map_err(|e| StoreError(e.to_string()))?;
    Engine::new(league.dataset.clone()).map_err(|e| StoreError(e.to_string()))?;
    Ok(league)
}
