//! The Guide tab's "build levels" marks (R-GUI-003): which steps of a build's guide the player
//! ticked as done, kept per character and per build, in the app config folder
//! (`build-guide-marks.json`, `src-tauri/src/guide.rs`), so they survive a restart and a
//! reinstall and two characters with the same build never share them. Before 1.0.2 they were
//! in the WebView's localStorage keyed by the build only: the overlay moves them once to the
//! character that opens that build's guide ([`BuildMarks::adopt`]). Step ids only, local only.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Most characters kept (the least recently saved go beyond it).
pub const MAX_CHARACTERS: usize = 64;
/// Most builds kept per character (the least recently saved go beyond it).
pub const MAX_BUILDS: usize = 16;
/// Most marks kept per build (a guide has a few hundred steps at most).
pub const MAX_MARKS: usize = 4096;
/// Longest id kept (a step id, a build key, a character key).
pub const MAX_ID: usize = 256;

/// Every character's marks: character key → build key → step ids.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuildMarks {
    pub version: u32,
    characters: BTreeMap<String, Character>,
    /// Character keys by last save, oldest first.
    recent: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Character {
    builds: BTreeMap<String, BTreeSet<String>>,
    /// Build keys by last save, oldest first.
    recent: Vec<String>,
}

/// The file format version.
pub const VERSION: u32 = 1;

impl BuildMarks {
    /// The marks of `character` on `build` (empty when none).
    pub fn get(&self, character: &str, build: &str) -> BTreeSet<String> {
        self.characters
            .get(character)
            .and_then(|c| c.builds.get(build))
            .cloned()
            .unwrap_or_default()
    }

    /// Sets the marks of `character` on `build` (none = the entry goes). `false` when an id
    /// is not acceptable (empty or too long), and nothing changes.
    pub fn set(&mut self, character: &str, build: &str, marks: BTreeSet<String>) -> bool {
        if !ok_id(character) || !ok_id(build) || !marks.iter().all(|m| ok_id(m)) {
            return false;
        }
        let marks: BTreeSet<String> = marks.into_iter().take(MAX_MARKS).collect();
        self.version = VERSION;
        if marks.is_empty() {
            if let Some(c) = self.characters.get_mut(character) {
                c.builds.remove(build);
                c.recent.retain(|b| b != build);
                if c.builds.is_empty() {
                    self.characters.remove(character);
                    self.recent.retain(|k| k != character);
                }
            }
            return true;
        }
        let c = self.characters.entry(character.to_string()).or_default();
        c.builds.insert(build.to_string(), marks);
        touch(&mut c.recent, build);
        while c.builds.len() > MAX_BUILDS && c.recent.len() > 1 {
            let oldest = c.recent.remove(0);
            c.builds.remove(&oldest);
        }
        touch(&mut self.recent, character);
        while self.characters.len() > MAX_CHARACTERS && self.recent.len() > 1 {
            let oldest = self.recent.remove(0);
            self.characters.remove(&oldest);
        }
        true
    }

    /// Marks kept by the WebView before 1.0.2 (by build only), moved to `character`: added
    /// to what it already has on `build`, never removing one. Returns the marks now.
    pub fn adopt(
        &mut self,
        character: &str,
        build: &str,
        legacy: BTreeSet<String>,
    ) -> Option<BTreeSet<String>> {
        let mut marks = self.get(character, build);
        marks.extend(legacy);
        self.set(character, build, marks.clone()).then_some(marks)
    }
}

fn ok_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID
}

/// Puts `key` last in `recent`.
fn touch(recent: &mut Vec<String>, key: &str) {
    recent.retain(|k| k != key);
    recent.push(key.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn marks_are_per_character_even_on_the_same_build() {
        let mut m = BuildMarks::default();
        assert!(m.set("League\0Fenrir", "b1", set(&["p1-n10", "g2"])));
        assert_eq!(m.get("League\0Fenrir", "b1"), set(&["p1-n10", "g2"]));
        // Another character with the same build starts empty.
        assert!(m.get("League\0Nyx", "b1").is_empty());
        // A same-name character of another league is another character.
        assert!(m.get("Old League\0Fenrir", "b1").is_empty());
    }

    #[test]
    fn marks_survive_a_restart_through_the_file_format() {
        let mut m = BuildMarks::default();
        m.set("L\0A", "b1", set(&["s1"]));
        let text = serde_json::to_string(&m).unwrap();
        let back: BuildMarks = serde_json::from_str(&text).unwrap();
        assert_eq!(back.get("L\0A", "b1"), set(&["s1"]));
        assert_eq!(back.version, VERSION);
    }

    #[test]
    fn legacy_marks_move_to_the_active_character_without_losing_any() {
        let mut m = BuildMarks::default();
        m.set("L\0A", "b1", set(&["s1"]));
        let now = m.adopt("L\0A", "b1", set(&["s2", "s1"])).unwrap();
        assert_eq!(now, set(&["s1", "s2"]));
        assert_eq!(m.get("L\0A", "b1"), set(&["s1", "s2"]));
        assert!(m.get("L\0B", "b1").is_empty());
    }

    #[test]
    fn clearing_every_mark_drops_the_entry() {
        let mut m = BuildMarks::default();
        m.set("L\0A", "b1", set(&["s1"]));
        m.set("L\0A", "b1", BTreeSet::new());
        assert_eq!(
            m,
            BuildMarks {
                version: VERSION,
                ..BuildMarks::default()
            }
        );
    }

    #[test]
    fn bad_ids_change_nothing() {
        let mut m = BuildMarks::default();
        assert!(!m.set("", "b1", set(&["s1"])));
        assert!(!m.set("L\0A", "b1", set(&[""])));
        assert!(!m.set("L\0A", &"x".repeat(MAX_ID + 1), set(&["s1"])));
        assert_eq!(m, BuildMarks::default());
    }

    #[test]
    fn the_oldest_characters_and_builds_go_beyond_the_limits() {
        let mut m = BuildMarks::default();
        for i in 0..=MAX_CHARACTERS {
            m.set(&format!("L\0C{i}"), "b", set(&["s"]));
        }
        assert!(m.get("L\0C0", "b").is_empty());
        assert_eq!(m.get(&format!("L\0C{MAX_CHARACTERS}"), "b"), set(&["s"]));
        for i in 0..=MAX_BUILDS {
            m.set("L\0Z", &format!("b{i}"), set(&["s"]));
        }
        assert!(m.get("L\0Z", "b0").is_empty());
        assert_eq!(m.get("L\0Z", &format!("b{MAX_BUILDS}")), set(&["s"]));
    }
}
