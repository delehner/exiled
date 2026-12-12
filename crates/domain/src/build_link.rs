//! Builds linked to characters (change `build-per-character`).
//!
//! What `builds.json` holds: the saved Path of Building codes and which character uses
//! which. The character is the player's own one, by the name the game log gave it (or the
//! one picked by hand), the same name `gear.json` keys the captured gear by; it never
//! leaves the machine. The build shown is always the active character's: a character with
//! no link has no build (the Build view offers the saved ones), never another character's.
//!
//! The `unlinked` slot is the build used while no character is known (the game log off or
//! not naming one yet), and where the single build of an older `build.json` goes: that file
//! never said whose build it was, so it is linked to nobody and only offered.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The most builds kept (each character links at most one, plus the unlinked slot).
pub const MAX_BUILDS: usize = 64;
/// The longest code kept (PoB codes are a few dozen KiB; a bigger one is not a build).
pub const MAX_CODE_BYTES: usize = 2 * 1024 * 1024;
/// The longest character name (as `capture::CharacterId` accepts).
const MAX_NAME_CHARS: usize = 40;

/// One saved build: the export code and a short label for the picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBuild {
    pub id: u32,
    pub code: String,
    /// Class, ascendancy, level and main skill, filled from the decoded build (`None` until
    /// the app decoded it once, e.g. right after the migration).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Seconds since the Unix epoch when it was imported.
    #[serde(default)]
    pub saved_at: u64,
}

/// A saved build the Build view offers to the active character.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildOffer {
    pub id: u32,
    pub label: Option<String>,
    pub saved_at: u64,
    /// The player's characters that use it (local names, never sent anywhere).
    pub characters: Vec<String>,
    /// It is the build of no character (the migrated one, or imported with no character).
    pub unlinked: bool,
}

/// Every saved build and the character each one belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildLibrary {
    #[serde(default)]
    pub builds: Vec<SavedBuild>,
    /// Character name → id of its build.
    #[serde(default)]
    pub links: BTreeMap<String, u32>,
    /// Id of the build used while no character is known.
    #[serde(default)]
    pub unlinked: Option<u32>,
    #[serde(default)]
    pub next_id: u32,
}

impl BuildLibrary {
    /// The library made from an older `build.json` (one global build): the build is kept,
    /// linked to no character, and offered to the next one. The old file never recorded
    /// whose build it was, so no character gets it on its own.
    pub fn migrated(code: String, now: u64) -> Self {
        let mut lib = Self::default();
        lib.link(None, code, None, now);
        lib
    }

    /// A library read from disk made safe: codes within [`MAX_CODE_BYTES`], unique ids,
    /// links only to builds that exist and with names as the capture accepts, at most
    /// [`MAX_BUILDS`] builds, and nothing nobody uses.
    pub fn sanitized(mut self) -> Self {
        let mut seen = std::collections::BTreeSet::new();
        self.builds.retain(|b| {
            !b.code.trim().is_empty() && b.code.len() <= MAX_CODE_BYTES && seen.insert(b.id)
        });
        self.builds.truncate(MAX_BUILDS);
        let ids: std::collections::BTreeSet<u32> = self.builds.iter().map(|b| b.id).collect();
        self.links
            .retain(|name, id| valid_name(name) && ids.contains(id));
        if self.unlinked.is_some_and(|id| !ids.contains(&id)) {
            self.unlinked = None;
        }
        let top = self.builds.iter().map(|b| b.id).max().map_or(0, |m| m + 1);
        self.next_id = self.next_id.max(top);
        self.prune();
        self
    }

    /// The build of `character` (`None`: no character known, the unlinked slot).
    pub fn build_of(&self, character: Option<&str>) -> Option<&SavedBuild> {
        let id = match character {
            Some(name) => *self.links.get(name)?,
            None => self.unlinked?,
        };
        self.builds.iter().find(|b| b.id == id)
    }

    /// The code of `character`'s build, as [`Self::build_of`].
    pub fn code_of(&self, character: Option<&str>) -> Option<&str> {
        self.build_of(character).map(|b| b.code.as_str())
    }

    /// Makes `code` the build of `character` (`None`: the unlinked slot): an import, or the
    /// player's pick. The same code is stored once. Returns its id; `None` when the name or
    /// the code is not acceptable.
    pub fn link(
        &mut self,
        character: Option<&str>,
        code: String,
        label: Option<String>,
        now: u64,
    ) -> Option<u32> {
        if code.trim().is_empty() || code.len() > MAX_CODE_BYTES {
            return None;
        }
        if character.is_some_and(|n| !valid_name(n)) {
            return None;
        }
        let id = if let Some(b) = self.builds.iter_mut().find(|b| b.code == code) {
            if label.is_some() {
                b.label = label;
            }
            b.id
        } else {
            let id = self.next_id;
            self.next_id += 1;
            self.builds.push(SavedBuild {
                id,
                code,
                label,
                saved_at: now,
            });
            id
        };
        self.set(character, Some(id));
        self.prune();
        if self.builds.len() > MAX_BUILDS {
            // Unreachable while links come from at most a few dozen characters; never drop
            // the build just linked.
            let mut extra = self.builds.len() - MAX_BUILDS;
            self.builds.retain(|b| {
                if extra > 0 && b.id != id {
                    extra -= 1;
                    false
                } else {
                    true
                }
            });
            let ids: Vec<u32> = self.builds.iter().map(|b| b.id).collect();
            self.links.retain(|_, i| ids.contains(i));
            if self.unlinked.is_some_and(|u| !ids.contains(&u)) {
                self.unlinked = None;
            }
        }
        Some(id)
    }

    /// The player picked a saved build (`id`) for `character`. `false` when there is no
    /// such build.
    pub fn choose(&mut self, character: Option<&str>, id: u32) -> bool {
        if character.is_some_and(|n| !valid_name(n)) || !self.builds.iter().any(|b| b.id == id) {
            return false;
        }
        self.set(character, Some(id));
        self.prune();
        true
    }

    /// `character` has no build any more ("Remove"); the code is dropped when nobody else
    /// uses it.
    pub fn unlink(&mut self, character: Option<&str>) {
        self.set(character, None);
        self.prune();
    }

    /// The player forgot a character: its link goes too.
    pub fn forget_character(&mut self, name: &str) {
        self.unlink(Some(name));
    }

    /// The saved builds the Build view offers to `character`: every one but its own, the
    /// unlinked one first, then the newest.
    pub fn offers(&self, character: Option<&str>) -> Vec<BuildOffer> {
        let own = self.build_of(character).map(|b| b.id);
        let mut out: Vec<BuildOffer> = self
            .builds
            .iter()
            .filter(|b| Some(b.id) != own)
            .map(|b| BuildOffer {
                id: b.id,
                label: b.label.clone(),
                saved_at: b.saved_at,
                characters: self
                    .links
                    .iter()
                    .filter(|(_, id)| **id == b.id)
                    .map(|(n, _)| n.clone())
                    .collect(),
                unlinked: self.unlinked == Some(b.id),
            })
            .collect();
        out.sort_by_key(|o| (!o.unlinked, std::cmp::Reverse(o.saved_at)));
        out
    }

    /// Sets the label of build `id` (decoded later than it was saved).
    pub fn set_label(&mut self, id: u32, label: String) {
        if let Some(b) = self.builds.iter_mut().find(|b| b.id == id) {
            b.label = Some(label);
        }
    }

    fn set(&mut self, character: Option<&str>, id: Option<u32>) {
        match (character, id) {
            (Some(name), Some(id)) => {
                self.links.insert(name.to_string(), id);
            }
            (Some(name), None) => {
                self.links.remove(name);
            }
            (None, id) => self.unlinked = id,
        }
    }

    /// Drops the builds no character and no unlinked slot uses.
    fn prune(&mut self) {
        let links = &self.links;
        let unlinked = self.unlinked;
        self.builds
            .retain(|b| unlinked == Some(b.id) || links.values().any(|id| *id == b.id));
    }
}

fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n == name && name.chars().count() <= MAX_NAME_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "OLDCODE";
    const NEW: &str = "NEWCODE";

    #[test]
    fn a_new_character_has_no_build_and_never_sees_another_ones() {
        let mut lib = BuildLibrary::default();
        lib.link(Some("Old_Char"), OLD.into(), Some("Witch".into()), 1);
        assert_eq!(lib.code_of(Some("Old_Char")), Some(OLD));
        assert_eq!(lib.code_of(Some("New_Char")), None);
        assert_eq!(lib.code_of(None), None);
        // The old build is offered, labelled with its character.
        let offers = lib.offers(Some("New_Char"));
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].characters, vec!["Old_Char".to_string()]);
        assert!(!offers[0].unlinked);
    }

    #[test]
    fn switching_back_brings_the_old_build_back() {
        let mut lib = BuildLibrary::default();
        lib.link(Some("Old_Char"), OLD.into(), None, 1);
        lib.link(Some("New_Char"), NEW.into(), None, 2);
        assert_eq!(lib.code_of(Some("New_Char")), Some(NEW));
        assert_eq!(lib.code_of(Some("Old_Char")), Some(OLD));
        assert_eq!(lib.code_of(Some("New_Char")), Some(NEW));
        assert_eq!(lib.builds.len(), 2);
    }

    #[test]
    fn the_migrated_build_is_unlinked_and_offered_to_the_next_character() {
        let lib = BuildLibrary::migrated(OLD.into(), 5);
        // No character gets it on its own…
        assert_eq!(lib.code_of(Some("New_Char")), None);
        assert!(lib.links.is_empty());
        // …it stays the build while no character is known (log off)…
        assert_eq!(lib.code_of(None), Some(OLD));
        // …and is offered first.
        let offers = lib.offers(Some("New_Char"));
        assert_eq!(offers.len(), 1);
        assert!(offers[0].unlinked);
        let mut lib = lib;
        assert!(lib.choose(Some("New_Char"), offers[0].id));
        assert_eq!(lib.code_of(Some("New_Char")), Some(OLD));
        assert!(lib.offers(Some("New_Char")).is_empty());
    }

    #[test]
    fn the_same_code_is_stored_once_and_dropped_when_nobody_uses_it() {
        let mut lib = BuildLibrary::default();
        let a = lib.link(Some("A"), OLD.into(), None, 1);
        let b = lib.link(Some("B"), OLD.into(), None, 2);
        assert_eq!(a, b);
        assert_eq!(lib.builds.len(), 1);
        lib.unlink(Some("A"));
        assert_eq!(lib.code_of(Some("B")), Some(OLD));
        lib.forget_character("B");
        assert!(lib.builds.is_empty());
        // Replacing a character's build drops the old code.
        lib.link(Some("A"), OLD.into(), None, 3);
        lib.link(Some("A"), NEW.into(), None, 4);
        assert_eq!(lib.builds.len(), 1);
        assert_eq!(lib.code_of(Some("A")), Some(NEW));
    }

    #[test]
    fn a_read_library_is_made_safe() {
        let text = r#"{"builds":[{"id":1,"code":"X"},{"id":1,"code":"Y"},{"id":2,"code":"  "},{"id":3,"code":"Z"}],
            "links":{"Good":1,"Gone":9," Spaced":3},"unlinked":7,"next_id":0}"#;
        let lib: BuildLibrary = serde_json::from_str(text).unwrap();
        let lib = lib.sanitized();
        assert_eq!(lib.code_of(Some("Good")), Some("X"));
        assert_eq!(lib.unlinked, None);
        assert_eq!(lib.links.len(), 1);
        // Z had only an invalid link: nobody uses it.
        assert_eq!(lib.builds.len(), 1);
        assert!(lib.next_id >= 2);
    }

    #[test]
    fn bad_names_and_codes_are_refused() {
        let mut lib = BuildLibrary::default();
        assert_eq!(lib.link(Some(""), OLD.into(), None, 1), None);
        assert_eq!(lib.link(Some(&"x".repeat(41)), OLD.into(), None, 1), None);
        assert_eq!(lib.link(Some("A"), "  ".into(), None, 1), None);
        assert!(!lib.choose(Some("A"), 42));
        assert!(lib.builds.is_empty());
    }
}
