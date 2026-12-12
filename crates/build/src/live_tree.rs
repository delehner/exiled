//! The passive tree kept up to date from the game log (OpenSpec change
//! `passive-tree-from-log`).
//!
//! The tree starts as the Path of Building import (the active spec's allocated nodes) and
//! the log's `Successfully (un)allocated passive skill` lines are applied on top of it, in
//! order, per character. The deltas are saved (never the PoB code), and a new import
//! clears them. Pure Rust: the log reader and the tree data are the caller's; a [`Signal`]
//! says what the log reported and a [`Kind`] says what a passive id is.
//!
//! The log writes these lines for the character tree and the atlas tree alike and says
//! nothing about respecs or weapon sets: atlas passives are dropped by [`Kind::Atlas`],
//! every other line is one allocation or one refund. A line that does not fit the
//! allocation (refunding a node that is not allocated, allocating one that already is)
//! marks the view as diverged: the tree may be out of date, the player imports again.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::model::Build;

const VERSION: u32 = 1;
/// Per character; older changes are dropped (a re-import is long overdue by then).
const MAX_CHANGES: usize = 2_000;
const MAX_CHARACTERS: usize = 32;
/// Changes read while the character was unknown, kept for when it becomes known.
const MAX_PENDING: usize = 500;
const RECENT: usize = 8;

/// One allocation or refund the log reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// `true` for allocated, `false` for unallocated.
    pub allocate: bool,
    /// GGG's string id as the log writes it (e.g. `ranged31`).
    pub id: String,
    pub name: String,
    /// The log's time stamp of the line (`YYYY/MM/DD HH:MM:SS`, local time).
    pub at: String,
}

/// What a passive id is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A node of the character tree (PoB's node id).
    Node(u32),
    /// A node of the atlas tree: not part of the character, ignored.
    Atlas,
    /// No tree data to tell: kept, and told apart later.
    Unknown,
}

/// What the log reported, as far as the live tree cares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// A level-up line named this character (the only line that names one).
    Character(String),
    /// Login or character select screen: nobody is known any more.
    CharacterSelect,
    Passive(Change),
}

/// Where in the log the last passive line was read: its time stamp and how many lines had
/// it (the log has one-second resolution).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    at: String,
    seen: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    mark: Option<Mark>,
    #[serde(default)]
    characters: BTreeMap<String, Vec<Change>>,
    /// Characters whose oldest changes were dropped (more than [`MAX_CHANGES`]).
    #[serde(default)]
    overflowed: BTreeSet<String>,
    /// A read of the log started after the saved position with nothing to connect to it:
    /// lines may have been missed.
    #[serde(default)]
    gap: bool,
}

/// The deltas of every character, and what is waiting for a character name.
#[derive(Debug, Default)]
pub struct LiveTrees {
    saved: Saved,
    /// The character the log named in this session.
    current: Option<String>,
    /// Read while no character was known this session.
    pending: Vec<Change>,
    /// Pending changes thrown away because the session ended before a character showed.
    dropped: u32,
    /// Position of the current stream of lines (a watcher run), to skip history already
    /// applied: the time stamp and the count of lines that had it.
    stream: Option<Mark>,
}

/// What the Build view and the downstream features see.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LiveView {
    /// The character the tree is for (`None`: only the PoB import is shown).
    pub character: Option<String>,
    /// Allocated nodes: the import with the changes applied.
    pub nodes: Vec<u32>,
    /// Changes the log made to this character's tree.
    pub changes: usize,
    /// The last changes, newest first.
    pub recent: Vec<Recent>,
    /// A change did not fit the allocation: the tree may be out of date.
    pub diverged: bool,
    /// Changes whose passive could not be told apart yet (no tree data).
    pub unresolved: usize,
    /// Changes read before the character was known, waiting for its name.
    pub pending: usize,
    /// Changes dropped because the session ended before the character was known.
    pub dropped: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Recent {
    pub allocate: bool,
    pub name: String,
}

impl LiveTrees {
    /// Reads the saved file's text; anything unusable is an empty state (the caller logs
    /// that without the content).
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let mut saved: Saved = serde_json::from_str(text)?;
        if saved.version != VERSION {
            return Ok(Self::default());
        }
        saved.mark = saved.mark.filter(|m| m.at.len() <= 32);
        let mut kept = BTreeMap::new();
        for (name, changes) in std::mem::take(&mut saved.characters) {
            if kept.len() >= MAX_CHARACTERS {
                break;
            }
            if !valid_character(&name) {
                continue;
            }
            let mut changes: Vec<Change> = changes.into_iter().filter(valid_change).collect();
            if changes.len() > MAX_CHANGES {
                changes.drain(..changes.len() - MAX_CHANGES);
            }
            kept.insert(name, changes);
        }
        saved.characters = kept;
        Ok(Self {
            saved,
            ..Self::default()
        })
    }

    pub fn to_json(&self) -> String {
        let saved = Saved {
            version: VERSION,
            mark: self.saved.mark.clone(),
            characters: self.saved.characters.clone(),
            overflowed: self.saved.overflowed.clone(),
            gap: self.saved.gap,
        };
        serde_json::to_string(&saved).unwrap_or_else(|_| "{}".into())
    }

    /// The log reader started (or restarted): what it reports is a new stream, nobody is
    /// known yet and what waited for a character is gone. Returns whether the notice
    /// changed.
    pub fn start_session(&mut self) -> bool {
        let changed = self.end_session();
        self.stream = None;
        changed
    }

    /// Takes what the log reported. `backfill` marks the first batch of a reader, which
    /// is history. Returns whether anything to show or save changed.
    pub fn ingest(
        &mut self,
        signals: &[Signal],
        backfill: bool,
        classify: &dyn Fn(&Change) -> Kind,
    ) -> bool {
        let mut changed = false;
        // Decided once per batch: the first line moves the position.
        let baseline = backfill && self.saved.mark.is_none();
        if backfill && self.detect_gap(signals) {
            changed = true;
        }
        for signal in signals {
            match signal {
                Signal::Character(name) => {
                    if !valid_character(name) || self.current.as_deref() == Some(name) {
                        continue;
                    }
                    self.current = Some(name.clone());
                    for change in std::mem::take(&mut self.pending) {
                        self.push(name, change);
                    }
                    changed = true;
                }
                Signal::CharacterSelect => changed |= self.end_session(),
                Signal::Passive(change) => {
                    if self.is_history(&change.at) {
                        continue;
                    }
                    // No baseline yet (never imported or never read): the log's past is
                    // not this tree's past, only what happens from here on counts.
                    self.advance(&change.at);
                    changed = true;
                    if baseline || classify(change) == Kind::Atlas {
                        continue;
                    }
                    match self.current.clone() {
                        Some(name) => self.push(&name, change.clone()),
                        None if self.pending.len() < MAX_PENDING => {
                            self.pending.push(change.clone());
                        }
                        None => self.dropped = self.dropped.saturating_add(1),
                    }
                }
            }
        }
        changed
    }

    /// A new PoB import: the tree is the import again. The log position stays, so lines
    /// already read are not applied to the new import.
    pub fn reset_after_import(&mut self) {
        self.saved.characters.clear();
        self.saved.overflowed.clear();
        self.saved.gap = false;
        self.pending.clear();
        self.dropped = 0;
    }

    /// Removes the changes of one character (the tree of that character starts over).
    pub fn forget(&mut self, character: &str) {
        self.saved.characters.remove(character);
    }

    /// The changes of `character`, oldest first.
    pub fn changes_of(&self, character: &str) -> &[Change] {
        self.saved
            .characters
            .get(character)
            .map_or(&[], Vec::as_slice)
    }

    /// The character the log named in this session.
    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// The tree of `character` (`None`: the import alone) on top of the import's `base`
    /// nodes.
    pub fn view(
        &self,
        character: Option<&str>,
        base: &[u32],
        classify: &dyn Fn(&Change) -> Kind,
    ) -> LiveView {
        let all = character.map_or(&[][..], |c| self.changes_of(c));
        let mut nodes: BTreeSet<u32> = base.iter().copied().collect();
        let mut diverged = false;
        let mut unresolved = 0;
        // Atlas passives are not part of the character's tree, whatever was saved.
        let mut changes: Vec<&Change> = Vec::with_capacity(all.len());
        for change in all {
            match classify(change) {
                Kind::Node(id) => {
                    // The import may be the build plan, not the current tree: allocating
                    // what is already allocated is fine; refunding what is not, is not.
                    if change.allocate {
                        nodes.insert(id);
                    } else {
                        diverged |= !nodes.remove(&id);
                    }
                }
                Kind::Unknown => unresolved += 1,
                Kind::Atlas => continue,
            }
            changes.push(change);
        }
        diverged |= self.saved.gap || character.is_some_and(|c| self.saved.overflowed.contains(c));
        LiveView {
            character: character.map(str::to_owned),
            nodes: nodes.into_iter().collect(),
            changes: changes.len(),
            recent: changes
                .iter()
                .rev()
                .take(RECENT)
                .map(|c| Recent {
                    allocate: c.allocate,
                    name: c.name.clone(),
                })
                .collect(),
            diverged,
            unresolved,
            pending: self.pending.len(),
            dropped: self.dropped,
        }
    }

    /// A backfill with lines after the saved position and none at or before it does not
    /// connect to what was read: some lines may be missing. Returns whether it flagged one.
    fn detect_gap(&mut self, signals: &[Signal]) -> bool {
        let Some(mark) = &self.saved.mark else {
            return false;
        };
        let times = signals.iter().filter_map(|s| match s {
            Signal::Passive(c) if !c.at.is_empty() => Some(c.at.as_str()),
            _ => None,
        });
        let (mut newer, mut connected) = (false, false);
        for at in times {
            if at > mark.at.as_str() {
                newer = true;
            } else {
                connected = true;
            }
        }
        let gap = newer && !connected && !self.saved.gap;
        self.saved.gap |= gap;
        gap
    }

    fn end_session(&mut self) -> bool {
        let lost = u32::try_from(self.pending.len()).unwrap_or(u32::MAX);
        self.dropped = self.dropped.saturating_add(lost);
        self.pending.clear();
        let had = self.current.take().is_some();
        lost > 0 || had
    }

    fn push(&mut self, character: &str, change: Change) {
        if !self.saved.characters.contains_key(character)
            && self.saved.characters.len() >= MAX_CHARACTERS
        {
            return;
        }
        let list = self
            .saved
            .characters
            .entry(character.to_owned())
            .or_default();
        list.push(change);
        if list.len() > MAX_CHANGES {
            list.remove(0);
            self.saved.overflowed.insert(character.to_owned());
        }
    }

    /// Whether the line at `at` was already read (before this run of the app, or before
    /// the last import), by position in the log. Counts the lines with the same second.
    fn is_history(&mut self, at: &str) -> bool {
        if at.is_empty() {
            return false;
        }
        let n = match &mut self.stream {
            Some(s) if s.at == at => {
                s.seen += 1;
                s.seen
            }
            other => {
                *other = Some(Mark {
                    at: at.to_owned(),
                    seen: 1,
                });
                1
            }
        };
        match &self.saved.mark {
            Some(m) => at < m.at.as_str() || (at == m.at && n <= m.seen),
            None => false,
        }
    }

    fn advance(&mut self, at: &str) {
        if at.is_empty() {
            return;
        }
        match &mut self.saved.mark {
            Some(m) if m.at == at => m.seen += 1,
            mark => {
                *mark = Some(Mark {
                    at: at.to_owned(),
                    seen: 1,
                });
            }
        }
    }
}

fn valid_character(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control)
}

fn valid_change(change: &Change) -> bool {
    !change.id.is_empty()
        && change.id.len() <= 64
        && change
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !change.name.is_empty()
        && change.name.chars().count() <= 80
        && !change.name.chars().any(char::is_control)
        && change.at.len() <= 32
}

impl Build {
    /// The build with the active tree spec's allocated nodes replaced (the live tree).
    /// Unchanged when the build has no tree spec.
    pub fn with_tree_nodes(&self, nodes: &[u32]) -> Build {
        let mut build = self.clone();
        let index = match build.tree.active_spec {
            Some(i) => i.checked_sub(1),
            None => Some(0),
        };
        if let Some(spec) = index.and_then(|i| build.tree.specs.get_mut(i)) {
            spec.nodes = nodes.to_vec();
        }
        build
    }

    /// The allocated nodes of the active tree spec: the PoB import.
    pub fn tree_nodes(&self) -> &[u32] {
        self.tree.active_spec().map_or(&[], |s| s.nodes.as_slice())
    }
}

/// [`LiveTrees`] with its file: state under a lock, saved atomically (a temp file with a
/// name of its own, then a rename) and one save at a time.
#[derive(Debug)]
pub struct LiveStore {
    file: PathBuf,
    state: Mutex<LiveTrees>,
    saving: Mutex<()>,
    counter: AtomicU64,
}

impl LiveStore {
    /// Reads `file`; a missing or unusable one is an empty state. The `Option` is a short
    /// note for the log when the file was unusable (never its content).
    pub fn load(file: &Path) -> (Self, Option<String>) {
        let (state, note) = match std::fs::read_to_string(file) {
            Ok(text) => match LiveTrees::from_json(&text) {
                Ok(state) => (state, None),
                Err(e) => (
                    LiveTrees::default(),
                    Some(format!(
                        "live tree file is invalid (line {}, column {}), ignoring it",
                        e.line(),
                        e.column()
                    )),
                ),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => (LiveTrees::default(), None),
            Err(e) => (
                LiveTrees::default(),
                Some(format!("live tree file unreadable, ignoring it: {e}")),
            ),
        };
        (
            Self {
                file: file.to_owned(),
                state: Mutex::new(state),
                saving: Mutex::new(()),
                counter: AtomicU64::new(0),
            },
            note,
        )
    }

    pub fn lock(&self) -> MutexGuard<'_, LiveTrees> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the current state. Saves run one at a time and each writes the state as it
    /// is when its turn comes, so the file ends with the newest one.
    pub fn save(&self) -> io::Result<()> {
        let _turn = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let json = self.lock().to_json();
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let name = self
            .file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let tmp = self
            .file
            .with_file_name(format!("{name}.{}.{n}.tmp", std::process::id()));
        let result = std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, &self.file));
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(allocate: bool, id: &str, at: &str) -> Change {
        Change {
            allocate,
            id: id.into(),
            name: format!("Name of {id}"),
            at: at.into(),
        }
    }

    fn passive(allocate: bool, id: &str, at: &str) -> Signal {
        Signal::Passive(change(allocate, id, at))
    }

    /// `a1` → node 1 ... ; `Atlas*` → atlas; `x*` → unknown.
    fn classify(c: &Change) -> Kind {
        if c.id.starts_with("Atlas") {
            Kind::Atlas
        } else if let Some(n) = c.id.strip_prefix('a').and_then(|n| n.parse().ok()) {
            Kind::Node(n)
        } else {
            Kind::Unknown
        }
    }

    fn live() -> LiveTrees {
        let mut t = LiveTrees::default();
        t.ingest(&[Signal::Character("Hero".into())], false, &classify);
        t
    }

    #[test]
    fn changes_apply_in_order_on_the_import() {
        let mut t = live();
        t.ingest(
            &[
                passive(true, "a5", "2026/01/01 10:00:00"),
                passive(false, "a1", "2026/01/01 10:00:01"),
                passive(true, "a1", "2026/01/01 10:00:02"),
                passive(true, "a7", "2026/01/01 10:00:03"),
            ],
            false,
            &classify,
        );
        let v = t.view(Some("Hero"), &[1, 2, 3], &classify);
        assert_eq!(v.nodes, vec![1, 2, 3, 5, 7]);
        assert_eq!(v.changes, 4);
        assert!(!v.diverged);
        assert_eq!(
            v.recent.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["Name of a7", "Name of a1", "Name of a1", "Name of a5"]
        );
        assert_eq!(t.view(None, &[1, 2, 3], &classify).nodes, vec![1, 2, 3]);
        assert_eq!(t.view(Some("Other"), &[1], &classify).changes, 0);
    }

    #[test]
    fn atlas_passives_are_ignored_and_unknown_ones_kept() {
        let mut t = live();
        t.ingest(
            &[
                passive(true, "AtlasBiomeForestNotable4_", "2026/01/01 10:00:00"),
                passive(true, "xmystery", "2026/01/01 10:00:01"),
            ],
            false,
            &classify,
        );
        let v = t.view(Some("Hero"), &[1], &classify);
        assert_eq!((v.changes, v.unresolved, v.diverged), (1, 1, false));
        assert_eq!(v.nodes, vec![1]);
        assert_eq!(t.changes_of("Hero")[0].id, "xmystery");
    }

    #[test]
    fn a_change_that_does_not_fit_marks_the_tree_as_diverged() {
        let mut t = live();
        t.ingest(
            &[passive(false, "a9", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        assert!(t.view(Some("Hero"), &[1], &classify).diverged);
        let mut t = live();
        t.ingest(
            &[passive(true, "a1", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        // The import may be the plan: allocating what is already allocated is fine.
        assert!(!t.view(Some("Hero"), &[1], &classify).diverged);
    }

    #[test]
    fn changes_before_the_character_is_known_wait_for_it() {
        let mut t = LiveTrees::default();
        t.ingest(
            &[passive(true, "a5", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        assert_eq!(t.view(None, &[1], &classify).pending, 1);
        t.ingest(&[Signal::Character("Hero".into())], false, &classify);
        let v = t.view(Some("Hero"), &[1], &classify);
        assert_eq!((v.pending, v.changes, v.dropped), (0, 1, 0));
        assert_eq!(v.nodes, vec![1, 5]);
    }

    #[test]
    fn changes_still_unattributed_when_the_session_ends_are_dropped_and_counted() {
        let mut t = LiveTrees::default();
        t.ingest(
            &[
                passive(true, "a5", "2026/01/01 10:00:00"),
                passive(true, "a6", "2026/01/01 10:00:01"),
                Signal::CharacterSelect,
                Signal::Character("Hero".into()),
            ],
            false,
            &classify,
        );
        let v = t.view(Some("Hero"), &[], &classify);
        assert_eq!((v.changes, v.pending, v.dropped), (0, 0, 2));
        t.ingest(
            &[passive(true, "a7", "2026/01/01 10:00:02")],
            false,
            &classify,
        );
        t.start_session();
        t.ingest(
            &[passive(true, "a8", "2026/01/01 10:00:03")],
            false,
            &classify,
        );
        t.start_session();
        assert_eq!(t.view(None, &[], &classify).dropped, 3);
    }

    #[test]
    fn a_character_select_forgets_who_is_playing() {
        let mut t = live();
        t.ingest(&[Signal::CharacterSelect], false, &classify);
        assert_eq!(t.current(), None);
        t.ingest(
            &[passive(true, "a5", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        assert_eq!(t.changes_of("Hero").len(), 0);
    }

    #[test]
    fn history_without_a_baseline_is_not_applied_but_live_lines_are() {
        let mut t = live();
        t.ingest(
            &[passive(true, "a5", "2026/01/01 10:00:00")],
            true,
            &classify,
        );
        assert_eq!(t.changes_of("Hero").len(), 0);
        t.ingest(
            &[passive(true, "a6", "2026/01/01 10:00:05")],
            false,
            &classify,
        );
        assert_eq!(t.changes_of("Hero").len(), 1);
    }

    #[test]
    fn a_restart_does_not_apply_the_same_lines_twice() {
        let lines = [
            passive(true, "a5", "2026/01/01 10:00:00"),
            passive(true, "a6", "2026/01/01 10:00:00"),
            passive(true, "a7", "2026/01/01 10:00:01"),
        ];
        let mut t = live();
        t.ingest(&lines, false, &classify);
        let json = t.to_json();
        let mut again = LiveTrees::from_json(&json).unwrap();
        again.start_session();
        let more = [
            passive(true, "a8", "2026/01/01 10:00:01"),
            passive(true, "a9", "2026/01/01 10:00:02"),
        ];
        let mut backfill = lines.to_vec();
        backfill.push(Signal::Character("Hero".into()));
        backfill.extend(more);
        again.ingest(&backfill, true, &classify);
        let ids: Vec<_> = again
            .changes_of("Hero")
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(ids, ["a5", "a6", "a7", "a8", "a9"]);
    }

    #[test]
    fn a_reimport_clears_the_changes_and_keeps_the_log_position() {
        let mut t = live();
        t.ingest(
            &[passive(true, "a5", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        t.reset_after_import();
        assert_eq!(t.view(Some("Hero"), &[1], &classify).changes, 0);
        t.start_session();
        t.ingest(
            &[
                Signal::Character("Hero".into()),
                passive(true, "a5", "2026/01/01 10:00:00"),
            ],
            true,
            &classify,
        );
        assert_eq!(t.changes_of("Hero").len(), 0);
    }

    #[test]
    fn the_saved_file_is_sanitized() {
        let t = LiveTrees::from_json(
            r#"{"version":1,"characters":{"Hero":[{"allocate":true,"id":"bad id","name":"X","at":""},{"allocate":true,"id":"a1","name":"X","at":""}],"":[]}}"#,
        )
        .unwrap();
        assert_eq!(t.changes_of("Hero").len(), 1);
        assert!(!t.saved.characters.contains_key(""));
        let other = LiveTrees::from_json(r#"{"version":9,"characters":{"Hero":[]}}"#).unwrap();
        assert!(other.saved.characters.is_empty());
        assert!(LiveTrees::from_json("not json").is_err());
    }

    #[test]
    fn with_tree_nodes_replaces_the_active_spec_nodes_only() {
        let build =
            crate::parse_xml(include_str!("../tests/fixtures/synthetic_witch.xml")).unwrap();
        let before = build.tree_nodes().to_vec();
        assert!(!before.is_empty());
        let live = build.with_tree_nodes(&[2, 3]);
        assert_eq!(live.tree_nodes(), [2, 3]);
        assert_eq!(build.tree_nodes(), before);
        assert_eq!(live.items, build.items);
    }

    #[test]
    fn a_first_backfill_with_many_lines_applies_none_of_them() {
        let mut t = live();
        t.ingest(
            &[
                passive(true, "a1", "2026/01/01 10:00:00"),
                passive(true, "a2", "2026/01/01 10:00:01"),
                passive(true, "a3", "2026/01/01 10:00:02"),
            ],
            true,
            &classify,
        );
        assert_eq!(t.changes_of("Hero").len(), 0);
        t.ingest(
            &[passive(true, "a4", "2026/01/01 10:00:03")],
            false,
            &classify,
        );
        assert_eq!(t.changes_of("Hero").len(), 1);
    }

    #[test]
    fn overflow_and_a_gap_mark_the_tree_as_possibly_out_of_date() {
        let mut t = live();
        for i in 0..=MAX_CHANGES {
            let at = format!(
                "2026/01/{:02} 10:{:02}:{:02}",
                1 + i / 3600,
                i / 60 % 60,
                i % 60
            );
            t.ingest(&[passive(true, "a1", &at)], false, &classify);
        }
        assert!(t.view(Some("Hero"), &[], &classify).diverged);
        t.reset_after_import();
        assert!(!t.view(Some("Hero"), &[], &classify).diverged);

        let mut t = live();
        t.ingest(
            &[passive(true, "a1", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        t.start_session();
        // The read starts after the saved position and nothing connects to it.
        t.ingest(
            &[
                Signal::Character("Hero".into()),
                passive(true, "a2", "2026/01/02 10:00:00"),
            ],
            true,
            &classify,
        );
        assert!(t.view(Some("Hero"), &[], &classify).diverged);
        // A read that includes the saved position is connected.
        let mut ok = live();
        ok.ingest(
            &[passive(true, "a1", "2026/01/01 10:00:00")],
            false,
            &classify,
        );
        ok.start_session();
        ok.ingest(
            &[
                Signal::Character("Hero".into()),
                passive(true, "a1", "2026/01/01 10:00:00"),
                passive(true, "a2", "2026/01/02 10:00:00"),
            ],
            true,
            &classify,
        );
        assert!(!ok.view(Some("Hero"), &[], &classify).diverged);
    }
}
