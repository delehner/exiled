//! Guided gear capture: the character's equipment as the player showed it, one item at a
//! time, with the price-check hotkey.
//!
//! The game offers no way to read the equipped items, and the app never reads game memory
//! or the screen. So the flow asks the player to hover each slot of the character panel
//! and press the hotkey; every press is the normal, single Ctrl+C of the price check
//! (ADR 0007), and while a [`CaptureSession`] is active the parsed item goes to the slot
//! asked for instead of opening the item view ([`route_press`]). Nothing here detects that
//! the panel was opened or changed: what was captured is only as fresh as its
//! `captured_at`.
//!
//! Pure data and rules: the session state machine, the slot/class check, and the store of
//! captured gear per character (saved by the shell, `src-tauri/src/gear.rs`).

use std::collections::{BTreeMap, BTreeSet};

use item_parser::Item;
use serde::{Deserialize, Serialize};

use crate::slot;

/// Slots the guided flow walks, in order. Flasks and charms come last and are optional
/// (the player skips what the character does not wear).
pub const CAPTURE_SLOTS: &[&str] = &[
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Belt",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Flask 1",
    "Flask 2",
    "Charm 1",
    "Charm 2",
    "Charm 3",
];

/// Most characters kept; the oldest capture is dropped past this.
pub const MAX_CHARACTERS: usize = 24;

/// Classes that only fit the off-hand slot.
const OFFHAND_ONLY: &[&str] = &["Shields", "Bucklers", "Foci", "Quivers"];

/// Whether an item of `item_class` can go in `slot` (the check the flow runs on every
/// press). The main hand refuses off-hand-only classes; the off-hand takes a weapon too
/// (dual wield).
pub fn slot_fits(slot: &str, item_class: Option<&str>) -> bool {
    let Some(class) = item_class else {
        return false;
    };
    if slot == "Weapon 1" && OFFHAND_ONLY.contains(&class) {
        return false;
    }
    slot::slots_for_item_class(class).contains(&slot)
}

/// Who the capture belongs to: the name and class the game log gave (or the player typed
/// when the log does not know them). Never leaves the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterId {
    pub name: String,
    pub class: String,
}

impl CharacterId {
    /// A name and class as the log writes them, trimmed; `None` when either is empty or
    /// not plain words (so a typed value cannot smuggle odd text into the file).
    pub fn new(name: &str, class: &str) -> Option<Self> {
        let name = name.trim();
        let class = class.trim();
        let name_ok = !name.is_empty()
            && name.chars().count() <= 40
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '\'' || c == ' ');
        let class_ok = !class.is_empty()
            && class.chars().count() <= 40
            && class
                .split(' ')
                .all(|w| !w.is_empty() && w.chars().all(char::is_alphabetic));
        (name_ok && class_ok).then(|| Self {
            name: name.to_string(),
            class: class.to_string(),
        })
    }
}

/// One captured item and when it was captured (seconds since the Unix epoch).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapturedItem {
    pub item: Item,
    pub captured_at: u64,
}

/// The gear captured for one character.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterGear {
    pub name: String,
    pub class: String,
    pub level: Option<u32>,
    /// Captured items by canonical slot name.
    pub slots: BTreeMap<String, CapturedItem>,
    /// Slots the player said hold nothing (skipped in the walk): the Build view shows them
    /// empty even when an imported build has an item there.
    #[serde(default)]
    pub empty: BTreeSet<String>,
    /// When the player last finished or changed a capture.
    pub updated_at: u64,
}

impl CharacterGear {
    pub fn id(&self) -> CharacterId {
        CharacterId {
            name: self.name.clone(),
            class: self.class.clone(),
        }
    }

    /// Whole days since `slot` was captured; `None` for a slot with no capture.
    pub fn age_days(&self, slot: &str, now: u64) -> Option<u64> {
        let at = self.slots.get(slot)?.captured_at;
        Some(now.saturating_sub(at) / 86_400)
    }

    /// The items to put on the build: captured slots with their item, in slot order.
    pub fn items(&self) -> Vec<(String, Item)> {
        let mut out: Vec<(String, Item)> = self
            .slots
            .iter()
            .map(|(slot, c)| (slot.clone(), c.item.clone()))
            .collect();
        out.sort_by_key(|(slot, _)| slot::slot_rank(slot));
        out
    }
}

/// What `gear.json` holds: every character's capture and the one the Build, Upgrades and
/// Craft views use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GearStore {
    /// Name of the active character (the one whose gear is on the build).
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub characters: Vec<CharacterGear>,
}

impl GearStore {
    /// A store read from disk made safe: at most [`MAX_CHARACTERS`] characters and an
    /// active name that has a capture.
    pub fn sanitized(mut self) -> Self {
        self.characters.truncate(MAX_CHARACTERS);
        if self
            .active
            .as_ref()
            .is_some_and(|a| !self.characters.iter().any(|c| &c.name == a))
        {
            self.active = None;
        }
        self
    }

    pub fn character(&self, name: &str) -> Option<&CharacterGear> {
        self.characters.iter().find(|c| c.name == name)
    }

    pub fn active_gear(&self) -> Option<&CharacterGear> {
        self.character(self.active.as_deref()?)
    }

    /// The saved character the game log's name and class point at: the exact pair, else
    /// the same name with another class (the character ascended, so the log now writes the
    /// ascendancy).
    pub fn for_log(&self, name: &str, class: &str) -> Option<&CharacterGear> {
        self.characters
            .iter()
            .find(|c| c.name == name && c.class == class)
            .or_else(|| self.characters.iter().find(|c| c.name == name))
    }

    /// Makes `name` the active character; `false` when it has no capture.
    pub fn activate(&mut self, name: Option<&str>) -> bool {
        match name {
            None => {
                self.active = None;
                true
            }
            Some(n) if self.character(n).is_some() => {
                self.active = Some(n.to_string());
                true
            }
            Some(_) => false,
        }
    }

    pub fn forget(&mut self, name: &str) {
        self.characters.retain(|c| c.name != name);
        if self.active.as_deref() == Some(name) {
            self.active = None;
        }
    }

    /// Applies a finished session: the captured slots replace the character's, the skipped
    /// ones become empty (a full walk), and the character becomes the active one. A single
    /// slot recapture leaves the other slots as they were.
    pub fn apply(&mut self, done: &SessionResult, level: Option<u32>, now: u64) {
        let existing = self
            .characters
            .iter()
            .position(|c| c.name == done.character.name);
        let mut gear = existing
            .map(|i| self.characters.remove(i))
            .unwrap_or_else(|| CharacterGear {
                name: done.character.name.clone(),
                class: done.character.class.clone(),
                level,
                slots: BTreeMap::new(),
                empty: BTreeSet::new(),
                updated_at: now,
            });
        gear.class.clone_from(&done.character.class);
        if level.is_some() {
            gear.level = level;
        }
        for (slot, item) in &done.captured {
            gear.slots.insert(
                slot.clone(),
                CapturedItem {
                    item: item.clone(),
                    captured_at: now,
                },
            );
            gear.empty.remove(slot);
        }
        for slot in &done.skipped {
            if !done.captured.contains_key(slot) {
                gear.slots.remove(slot);
                gear.empty.insert(slot.clone());
            }
        }
        gear.updated_at = now;
        self.active = Some(gear.name.clone());
        self.characters.push(gear);
        while self.characters.len() > MAX_CHARACTERS {
            // The least recently updated one that is not the active character.
            let victim = self
                .characters
                .iter()
                .enumerate()
                .filter(|(_, c)| Some(&c.name) != self.active.as_ref())
                .min_by_key(|(_, c)| c.updated_at)
                .map(|(i, _)| i);
            match victim {
                Some(i) => {
                    self.characters.remove(i);
                }
                None => break,
            }
        }
    }
}

/// What a finished session hands to [`GearStore::apply`].
#[derive(Debug, Clone, PartialEq)]
pub struct SessionResult {
    pub character: CharacterId,
    pub captured: BTreeMap<String, Item>,
    pub skipped: BTreeSet<String>,
}

/// Where one slot stands in a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Pending,
    Current,
    Captured,
    Skipped,
}

/// One slot of the walk, as the overlay shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepView {
    pub slot: String,
    pub state: StepState,
    /// Name of the item captured in this session, for the slot grid.
    pub item: Option<String>,
    pub rarity: Option<item_parser::Rarity>,
}

/// An item whose class does not fit the slot asked for, waiting for the player to confirm
/// it or capture again.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MismatchView {
    pub slot: String,
    pub item: String,
    pub item_class: Option<String>,
}

/// What the overlay shows of a session.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionView {
    pub character: CharacterId,
    pub steps: Vec<StepView>,
    pub current: Option<String>,
    pub mismatch: Option<MismatchView>,
    pub done: bool,
    /// A recapture of one slot (finishes by itself).
    pub single: bool,
}

/// The result of offering a parsed item to the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Kept in `slot`; the walk moved on.
    Stored { slot: String },
    /// The class does not fit `slot`: confirm, or press again.
    Mismatch { slot: String },
    /// The press produced no item (not an item, or an unsupported client): same slot.
    NotAnItem,
    /// The session was already finished or cancelled.
    Inactive,
}

/// A walk over some slots, collecting one item per slot.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureSession {
    character: CharacterId,
    order: Vec<String>,
    pos: usize,
    captured: BTreeMap<String, Item>,
    skipped: BTreeSet<String>,
    mismatch: Option<(String, Item)>,
    single: bool,
}

impl CaptureSession {
    /// The full walk ([`CAPTURE_SLOTS`]).
    pub fn full(character: CharacterId) -> Self {
        Self::over(
            character,
            CAPTURE_SLOTS.iter().map(|s| (*s).to_string()).collect(),
            false,
        )
    }

    /// A recapture of one slot, finishing as soon as it is captured or skipped.
    pub fn single(character: CharacterId, slot: &str) -> Self {
        Self::over(character, vec![slot.to_string()], true)
    }

    fn over(character: CharacterId, order: Vec<String>, single: bool) -> Self {
        Self {
            character,
            order,
            pos: 0,
            captured: BTreeMap::new(),
            skipped: BTreeSet::new(),
            mismatch: None,
            single,
        }
    }

    pub fn character(&self) -> &CharacterId {
        &self.character
    }

    pub fn is_done(&self) -> bool {
        self.pos >= self.order.len()
    }

    /// The slot waiting for a press.
    pub fn current(&self) -> Option<&str> {
        self.order.get(self.pos).map(String::as_str)
    }

    /// Offers the item the press produced to the current slot. The only way an item
    /// enters a session; a fitting one is stored and the walk advances, a misfit waits
    /// for [`Self::confirm_mismatch`] (or the next press, which replaces it).
    pub fn offer(&mut self, item: Item) -> Offer {
        let Some(slot) = self.current().map(str::to_string) else {
            return Offer::Inactive;
        };
        if slot_fits(&slot, item.item_class.as_deref()) {
            self.mismatch = None;
            self.store(&slot, item);
            Offer::Stored { slot }
        } else {
            self.mismatch = Some((slot.clone(), item));
            Offer::Mismatch { slot }
        }
    }

    fn store(&mut self, slot: &str, item: Item) {
        self.skipped.remove(slot);
        self.captured.insert(slot.to_string(), item);
        self.pos += 1;
    }

    /// The player accepts the item that did not fit.
    pub fn confirm_mismatch(&mut self) -> bool {
        match self.mismatch.take() {
            Some((slot, item)) => {
                self.store(&slot, item);
                true
            }
            None => false,
        }
    }

    /// The player throws the misfit away and waits for another press on the same slot.
    pub fn reject_mismatch(&mut self) -> bool {
        self.mismatch.take().is_some()
    }

    /// Leaves the current slot empty and moves on.
    pub fn skip(&mut self) {
        self.mismatch = None;
        if let Some(slot) = self.current().map(str::to_string) {
            self.captured.remove(&slot);
            self.skipped.insert(slot);
            self.pos += 1;
        }
    }

    /// Goes back one slot (to redo it); what was captured there is dropped.
    pub fn back(&mut self) {
        self.mismatch = None;
        if self.pos > 0 {
            self.pos -= 1;
            let slot = self.order[self.pos].clone();
            self.captured.remove(&slot);
            self.skipped.remove(&slot);
        }
    }

    /// Jumps to `slot` to redo it; what was captured there is dropped. `false` for a slot
    /// that is not in the walk.
    pub fn redo(&mut self, slot: &str) -> bool {
        let Some(i) = self.order.iter().position(|s| s == slot) else {
            return false;
        };
        self.mismatch = None;
        self.pos = i;
        self.captured.remove(slot);
        self.skipped.remove(slot);
        true
    }

    /// What to save when the walk ends; `None` while slots are left. Cancel simply drops
    /// the session.
    pub fn result(&self) -> Option<SessionResult> {
        self.is_done().then(|| SessionResult {
            character: self.character.clone(),
            captured: self.captured.clone(),
            skipped: self.skipped.clone(),
        })
    }

    /// The same, before the end: a walk the player finishes early keeps what it has
    /// (slots not reached are left as they were).
    pub fn partial_result(&self) -> SessionResult {
        SessionResult {
            character: self.character.clone(),
            captured: self.captured.clone(),
            skipped: self.skipped.clone(),
        }
    }

    pub fn view(&self) -> SessionView {
        let steps = self
            .order
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let item = self.captured.get(slot);
                let state = if self.skipped.contains(slot) {
                    StepState::Skipped
                } else if item.is_some() {
                    StepState::Captured
                } else if i == self.pos {
                    StepState::Current
                } else {
                    StepState::Pending
                };
                StepView {
                    slot: slot.clone(),
                    state,
                    item: item.map(item_name),
                    rarity: item.map(|it| it.rarity),
                }
            })
            .collect();
        SessionView {
            character: self.character.clone(),
            steps,
            current: self.current().map(str::to_string),
            mismatch: self.mismatch.as_ref().map(|(slot, item)| MismatchView {
                slot: slot.clone(),
                item: item_name(item),
                item_class: item.item_class.clone(),
            }),
            done: self.is_done(),
            single: self.single,
        }
    }
}

fn item_name(item: &Item) -> String {
    item.name.clone().unwrap_or_else(|| item.base_type.clone())
}

/// Where a hotkey press went.
#[derive(Debug, PartialEq)]
pub enum Routed<T, E> {
    /// No capture is active: the item (or the parse error) goes to the item view.
    Hub(Result<T, E>),
    /// A capture is active: the press fed the session.
    Capture(Offer),
}

/// Routes one press of the price-check hotkey. `read` is the whole capture of the press
/// (the single Ctrl+C, the clipboard read, the parse) and is called exactly once, whether
/// or not a capture is active: the flow never sends or reads anything extra.
pub fn route_press<E>(
    session: Option<&mut CaptureSession>,
    read: impl FnOnce() -> Result<Item, E>,
) -> Routed<Item, E> {
    let parsed = read();
    match session {
        None => Routed::Hub(parsed),
        Some(session) => Routed::Capture(match parsed {
            Ok(item) => session.offer(item),
            Err(_) => {
                if session.is_done() {
                    Offer::Inactive
                } else {
                    Offer::NotAnItem
                }
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn item(class: &str, name: &str) -> Item {
        let text = format!(
            "Item Class: {class}\nRarity: Rare\n{name}\nSome Base\n--------\nItem Level: 80\n"
        );
        item_parser::parse(&text).expect("fixture parses")
    }

    fn me() -> CharacterId {
        CharacterId::new("Testchar", "Witch Hunter").unwrap()
    }

    #[test]
    fn class_must_fit_the_slot() {
        assert!(slot_fits("Helmet", Some("Helmets")));
        assert!(!slot_fits("Helmet", Some("Boots")));
        assert!(slot_fits("Ring 2", Some("Rings")));
        assert!(slot_fits("Weapon 1", Some("Crossbows")));
        assert!(slot_fits("Weapon 2", Some("Shields")));
        assert!(slot_fits("Weapon 2", Some("Daggers")));
        assert!(!slot_fits("Weapon 1", Some("Shields")));
        assert!(!slot_fits("Weapon 1", Some("Foci")));
        assert!(slot_fits("Flask 1", Some("Life Flasks")));
        assert!(slot_fits("Charm 3", Some("Charms")));
        assert!(!slot_fits("Belt", None));
        assert!(!slot_fits("Belt", Some("Stackable Currency")));
    }

    #[test]
    fn the_walk_goes_in_order_and_ends() {
        let mut s = CaptureSession::full(me());
        assert_eq!(s.current(), Some("Weapon 1"));
        assert_eq!(
            s.offer(item("Crossbows", "A")),
            Offer::Stored {
                slot: "Weapon 1".into()
            }
        );
        assert_eq!(s.current(), Some("Weapon 2"));
        s.skip();
        assert_eq!(
            s.offer(item("Helmets", "H")),
            Offer::Stored {
                slot: "Helmet".into()
            }
        );
        assert!(!s.is_done());
        assert!(s.result().is_none());
    }

    #[test]
    fn a_misfit_waits_for_confirmation_or_a_new_press() {
        let mut s = CaptureSession::full(me());
        s.skip();
        s.skip();
        assert_eq!(s.current(), Some("Helmet"));
        assert_eq!(
            s.offer(item("Boots", "B")),
            Offer::Mismatch {
                slot: "Helmet".into()
            }
        );
        assert_eq!(s.current(), Some("Helmet"));
        assert!(s.view().mismatch.is_some());
        assert!(s.reject_mismatch());
        assert!(s.view().mismatch.is_none());
        s.offer(item("Boots", "B"));
        assert!(s.confirm_mismatch());
        assert_eq!(s.current(), Some("Body Armour"));
        assert!(!s.confirm_mismatch());
    }

    #[test]
    fn back_and_redo_drop_what_was_captured_there() {
        let mut s = CaptureSession::full(me());
        s.offer(item("Crossbows", "A"));
        s.skip();
        s.back();
        assert_eq!(s.current(), Some("Weapon 2"));
        s.back();
        assert_eq!(s.current(), Some("Weapon 1"));
        assert!(s.view().steps[0].item.is_none());
        s.offer(item("Crossbows", "A"));
        s.skip();
        assert!(s.redo("Weapon 1"));
        assert_eq!(s.current(), Some("Weapon 1"));
        assert!(!s.redo("Nope"));
        s.back();
        assert_eq!(s.current(), Some("Weapon 1"));
    }

    #[test]
    fn single_slot_recapture_finishes_by_itself() {
        let mut s = CaptureSession::single(me(), "Helmet");
        assert_eq!(s.current(), Some("Helmet"));
        s.offer(item("Helmets", "H"));
        assert!(s.is_done());
        let r = s.result().unwrap();
        assert_eq!(r.captured.len(), 1);
        assert!(r.skipped.is_empty());
        assert_eq!(s.offer(item("Helmets", "H2")), Offer::Inactive);
    }

    #[test]
    fn a_press_reads_exactly_once_and_goes_to_the_slot_during_capture() {
        let reads = Cell::new(0);
        let mut s = CaptureSession::full(me());
        let routed = route_press(Some(&mut s), || {
            reads.set(reads.get() + 1);
            Ok::<_, ()>(item("Crossbows", "A"))
        });
        assert_eq!(reads.get(), 1);
        assert_eq!(
            routed,
            Routed::Capture(Offer::Stored {
                slot: "Weapon 1".into()
            })
        );

        let routed = route_press::<()>(None, || {
            reads.set(reads.get() + 1);
            Ok(item("Crossbows", "A"))
        });
        assert_eq!(reads.get(), 2);
        assert!(matches!(routed, Routed::Hub(Ok(_))));
    }

    #[test]
    fn a_press_without_an_item_keeps_the_slot() {
        let mut s = CaptureSession::full(me());
        let routed = route_press(Some(&mut s), || Err::<Item, _>("not an item"));
        assert_eq!(routed, Routed::Capture(Offer::NotAnItem));
        assert_eq!(s.current(), Some("Weapon 1"));
        let routed = route_press(None, || Err::<Item, _>("not an item"));
        assert_eq!(routed, Routed::Hub(Err("not an item")));
    }

    fn walk(character: CharacterId) -> CaptureSession {
        let mut s = CaptureSession::full(character);
        s.offer(item("Crossbows", "Bow"));
        s.skip();
        s.offer(item("Helmets", "Hat"));
        while !s.is_done() {
            s.skip();
        }
        s
    }

    #[test]
    fn a_finished_walk_is_saved_per_character() {
        let mut store = GearStore::default();
        store.apply(&walk(me()).result().unwrap(), Some(96), 1_000_000);
        let other = CharacterId::new("Other", "Monk").unwrap();
        store.apply(&walk(other).result().unwrap(), Some(10), 2_000_000);
        assert_eq!(store.characters.len(), 2);
        assert_eq!(store.active.as_deref(), Some("Other"));
        let g = store.character("Testchar").unwrap();
        assert_eq!(g.level, Some(96));
        assert_eq!(g.slots.len(), 2);
        assert!(g.empty.contains("Weapon 2"));
        assert!(g.empty.contains("Charm 3"));
        assert!(store.activate(Some("Testchar")));
        assert!(!store.activate(Some("Nobody")));
        assert_eq!(store.active_gear().unwrap().name, "Testchar");
    }

    #[test]
    fn recapturing_one_slot_keeps_the_others() {
        let mut store = GearStore::default();
        store.apply(&walk(me()).result().unwrap(), Some(96), 1_000_000);
        let mut one = CaptureSession::single(me(), "Helmet");
        one.offer(item("Helmets", "New Hat"));
        store.apply(&one.result().unwrap(), None, 1_000_000 + 3 * 86_400);
        let g = store.character("Testchar").unwrap();
        assert_eq!(g.slots.len(), 2);
        assert_eq!(g.level, Some(96));
        assert_eq!(g.age_days("Helmet", 1_000_000 + 3 * 86_400), Some(0));
        assert_eq!(g.age_days("Weapon 1", 1_000_000 + 3 * 86_400), Some(3));
        assert_eq!(g.age_days("Boots", 5), None);
    }

    #[test]
    fn the_log_finds_the_character_even_after_it_ascends() {
        let mut store = GearStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        assert!(store.for_log("Testchar", "Witch Hunter").is_some());
        assert!(store.for_log("Testchar", "Mercenary").is_some());
        assert!(store.for_log("Stranger", "Witch Hunter").is_none());
    }

    #[test]
    fn the_store_round_trips_and_a_stale_active_name_is_dropped() {
        let mut store = GearStore::default();
        store.apply(&walk(me()).result().unwrap(), Some(5), 7);
        let back: GearStore =
            serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
        assert_eq!(back, store);
        let empty: GearStore = serde_json::from_str("{}").unwrap();
        assert!(empty.characters.is_empty());
        let ghost: GearStore =
            serde_json::from_str(r#"{"active":"Ghost","characters":[]}"#).unwrap();
        assert_eq!(ghost.sanitized().active, None);
    }

    #[test]
    fn a_record_without_the_newer_fields_still_loads() {
        let old = r#"{"characters":[{"name":"Old","class":"Monk","level":null,
            "slots":{},"updated_at":1}]}"#;
        let store: GearStore = serde_json::from_str(old).unwrap();
        assert_eq!(store.characters.len(), 1);
        assert!(store.characters[0].empty.is_empty());
        assert_eq!(store.active, None);
    }

    #[test]
    fn identity_must_be_plain_words() {
        assert!(CharacterId::new("Test_char-1", "Witch Hunter").is_some());
        assert!(CharacterId::new("", "Monk").is_none());
        assert!(CharacterId::new("Name", "").is_none());
        assert!(CharacterId::new("Name", "Mo<nk>").is_none());
        assert!(CharacterId::new("Na\nme", "Monk").is_none());
    }

    #[test]
    fn forgetting_the_active_character_clears_it() {
        let mut store = GearStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        store.forget("Testchar");
        assert!(store.characters.is_empty());
        assert_eq!(store.active, None);
    }
}
