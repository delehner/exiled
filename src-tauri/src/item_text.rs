//! Dictionaries for item text copied from a game client in another language
//! (`item_parser::lang`).
//!
//! Published by the release and data workflows under `updates/data/item-text/` on our own
//! site (`cargo xtask item-text`, from the official trade sites): an `index.json` that is
//! never cached and one content-addressed file per language. The app reads the index at
//! start, keeps the files it downloaded in its cache dir (`data/item-text/<code>/<sha>.json`,
//! checked against their name on load), downloads the language the player picked in the
//! settings at start and, with the setting on "auto", the language of the first item text
//! that is not English. Nothing about the player is sent: plain GETs to our site.

use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use item_parser::lang::{Dictionary, FORMAT, Index, IndexEntry, Published, candidates};
use item_parser::{ClientLanguage, Item, ParseError};

const INDEX_URL: &str = "https://exiled.denilsonlehner.com/updates/data/item-text/index.json";
const BASE_URL: &str = "https://exiled.denilsonlehner.com/updates/data/item-text/";
const MAX_INDEX_BYTES: u64 = 1 << 20;
const MAX_FILE_BYTES: u64 = 16 << 20;
const TIMEOUT: Duration = Duration::from_secs(15);

pub struct ItemText {
    dir: PathBuf,
    index: RwLock<Option<Index>>,
    loaded: RwLock<Vec<Dictionary>>,
}

impl ItemText {
    /// Reads the dictionaries already in the cache (no network).
    pub fn new(cache_dir: &Path) -> Self {
        let dir = cache_dir.join("data").join("item-text");
        let loaded = load_cached(&dir);
        if !loaded.is_empty() {
            let codes: Vec<&str> = loaded.iter().map(|d| d.language.code()).collect();
            log::info!("item text dictionaries cached: {}", codes.join(", "));
        }
        Self {
            dir,
            index: RwLock::new(None),
            loaded: RwLock::new(loaded),
        }
    }

    /// The item, from English text or a language with a loaded dictionary. `preferred`
    /// (the "Game client language" setting) limits the guess to that language.
    pub fn parse(&self, text: &str, preferred: Option<ClientLanguage>) -> Result<Item, ParseError> {
        let loaded = self.loaded.read().unwrap_or_else(PoisonError::into_inner);
        match preferred {
            Some(lang) if lang != ClientLanguage::English => {
                let only: Vec<Dictionary> = loaded
                    .iter()
                    .filter(|d| d.language == lang)
                    .cloned()
                    .collect();
                item_parser::parse_localized(text, &only)
            }
            _ => item_parser::parse_localized(text, &loaded),
        }
    }

    /// Downloads the dictionaries a text that no loaded dictionary recognised may need: the
    /// preferred language, or the ones its rarity words or script point to. `true` when a
    /// new one was loaded (parse again).
    pub async fn fetch_for(&self, text: &str, preferred: Option<ClientLanguage>) -> bool {
        if self.index().is_none()
            && let Err(e) = self.refresh_index().await
        {
            log::warn!("item text index: {e}");
            return false;
        }
        let Some(index) = self.index() else {
            return false;
        };
        let wanted: Vec<ClientLanguage> = match preferred {
            Some(lang) if lang != ClientLanguage::English => vec![lang],
            _ => {
                let detectors: Vec<_> = index.languages.iter().map(IndexEntry::detector).collect();
                candidates(text, &detectors)
            }
        };
        let mut added = false;
        for lang in wanted {
            match self.ensure(&index, lang).await {
                Ok(new) => added |= new,
                Err(e) => log::warn!("item text dictionary {}: {e}", lang.code()),
            }
        }
        added
    }

    /// Reads the index and refreshes the cached dictionaries it has a newer file for, plus
    /// `preferred`. Called at start, off the UI thread.
    pub async fn refresh(&self, preferred: Option<ClientLanguage>) {
        if let Err(e) = self.refresh_index().await {
            log::warn!("item text index: {e}");
            return;
        }
        let Some(index) = self.index() else { return };
        let mut wanted: Vec<ClientLanguage> = self
            .loaded
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|d| d.language)
            .collect();
        if let Some(lang) = preferred.filter(|l| *l != ClientLanguage::English) {
            wanted.push(lang);
        }
        wanted.sort();
        wanted.dedup();
        for lang in wanted {
            if let Err(e) = self.ensure(&index, lang).await {
                log::warn!("item text dictionary {}: {e}", lang.code());
            }
        }
    }

    /// English game name → its name in `lang`, from that language's dictionary when it is
    /// loaded (empty otherwise: the overlay shows the English name). No network.
    pub fn localized_names(
        &self,
        lang: ClientLanguage,
    ) -> std::collections::BTreeMap<String, String> {
        self.loaded
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|d| d.language == lang && d.supported)
            .map(Dictionary::localized_names)
            .unwrap_or_default()
    }

    fn index(&self) -> Option<Index> {
        self.index
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    async fn refresh_index(&self) -> Result<(), String> {
        let bytes = get(INDEX_URL, MAX_INDEX_BYTES).await?;
        let index: Index =
            serde_json::from_slice(&bytes).map_err(|e| format!("index is not valid: {e}"))?;
        if index.format != FORMAT {
            return Err(format!("index format {} is not {FORMAT}", index.format));
        }
        *self.index.write().unwrap_or_else(PoisonError::into_inner) = Some(index);
        Ok(())
    }

    /// The index's file for `lang` is loaded: from the cache, else downloaded, checked and
    /// cached. `true` when it was not loaded before.
    async fn ensure(&self, index: &Index, lang: ClientLanguage) -> Result<bool, String> {
        let Some(entry) = index.languages.iter().find(|e| e.language == lang) else {
            return Err("not in the index".into());
        };
        if !valid_path(&entry.path, lang) || !is_sha(&entry.sha256) {
            return Err("bad index entry".into());
        }
        let file = self
            .dir
            .join(lang.code())
            .join(format!("{}.json", entry.sha256));
        let bytes = match std::fs::read(&file) {
            Ok(bytes) if item_sha(&bytes) == entry.sha256 => bytes,
            _ => {
                let bytes = get(
                    &format!("{BASE_URL}{}", entry.path),
                    entry.size.min(MAX_FILE_BYTES),
                )
                .await?;
                if bytes.len() as u64 != entry.size || item_sha(&bytes) != entry.sha256 {
                    return Err("download does not match the index".into());
                }
                bytes
            }
        };
        let dictionary = decode(&bytes, lang)?;
        store(&self.dir, lang, &entry.sha256, &bytes);
        let mut loaded = self.loaded.write().unwrap_or_else(PoisonError::into_inner);
        let new = !loaded.iter().any(|d| d.language == lang);
        loaded.retain(|d| d.language != lang);
        loaded.push(dictionary);
        Ok(new)
    }
}

fn item_sha(bytes: &[u8]) -> String {
    crafting::remote::sha256_hex(bytes)
}

fn is_sha(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// `<code>/<sha>.json`, nothing else (the path is joined to our URL).
fn valid_path(path: &str, lang: ClientLanguage) -> bool {
    path.strip_prefix(lang.code())
        .and_then(|p| p.strip_prefix('/'))
        .and_then(|p| p.strip_suffix(".json"))
        .is_some_and(is_sha)
}

fn decode(bytes: &[u8], lang: ClientLanguage) -> Result<Dictionary, String> {
    let published: Published =
        serde_json::from_slice(bytes).map_err(|e| format!("file is not valid: {e}"))?;
    if published.format != FORMAT || published.dictionary.language != lang {
        return Err("file is for another format or language".into());
    }
    Ok(published.dictionary)
}

/// Keeps the file and drops older ones of the same language.
fn store(dir: &Path, lang: ClientLanguage, sha: &str, bytes: &[u8]) {
    let lang_dir = dir.join(lang.code());
    let name = format!("{sha}.json");
    if let Err(e) = std::fs::create_dir_all(&lang_dir) {
        log::warn!("item text cache: {e}");
        return;
    }
    let file = lang_dir.join(&name);
    if !file.exists() {
        let tmp = lang_dir.join(format!("{sha}.part"));
        if std::fs::write(&tmp, bytes)
            .and_then(|()| std::fs::rename(&tmp, &file))
            .is_err()
        {
            log::warn!("item text cache: could not write {}", lang.code());
            return;
        }
    }
    if let Ok(entries) = std::fs::read_dir(&lang_dir) {
        for e in entries.flatten() {
            if e.file_name().to_str() != Some(name.as_str()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Every cached file whose content matches its name.
fn load_cached(dir: &Path) -> Vec<Dictionary> {
    let mut out = Vec::new();
    for lang in ClientLanguage::ALL {
        let Ok(entries) = std::fs::read_dir(dir.join(lang.code())) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let Some(sha) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if is_sha(sha)
                && item_sha(&bytes) == sha
                && let Ok(d) = decode(&bytes, lang)
            {
                out.push(d);
                break;
            }
        }
    }
    out
}

async fn get(url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!(
            "exiled/",
            env!("CARGO_PKG_VERSION"),
            " (+https://exiled.denilsonlehner.com)"
        ))
        .build()
        .map_err(|e| format!("HTTP client: {e}"))?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| e.without_url().to_string())?
    {
        body.extend_from_slice(&chunk);
        if body.len() as u64 > max_bytes {
            return Err("response too large".into());
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_paths_are_checked() {
        let sha = "a".repeat(64);
        assert!(valid_path(
            &format!("pt-BR/{sha}.json"),
            ClientLanguage::Portuguese
        ));
        assert!(!valid_path(
            &format!("ru/{sha}.json"),
            ClientLanguage::Portuguese
        ));
        assert!(!valid_path(
            "pt-BR/../../latest.json",
            ClientLanguage::Portuguese
        ));
    }
}
