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

use crate::inventory::{EquipSlot, PressPlace};
use crate::slot;

/// Slots the guided flow walks, in order. Flasks and charms come last and are optional
/// (the player skips what the character does not wear).
pub const CAPTURE_SLOTS: &[&str] = &[
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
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
pub const MAX_CHARACTERS: usize = 64;

/// Seconds without a press, a click or a command after which a running capture is
/// cancelled (the player walked away, or forgot it).
pub const IDLE_SECS: u64 = 300;

/// Seconds without a sign of life from the capture panel after which F2 stops being routed
/// to the capture: the panel is what tells the player a capture is running, so a capture whose
/// panel is not on screen (another view, the overlay hidden, the page gone) must never take
/// the key. The panel beats every second or so.
pub const ALIVE_SECS: u64 = 4;

/// Whether the capture panel's last beat at `beat` still counts at `now`.
pub fn panel_alive(beat: u64, now: u64) -> bool {
    now.saturating_sub(beat) <= ALIVE_SECS
}

/// Biggest `gear.json` read; a bigger file is ignored.
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// Whether a capture last touched at `last` (seconds) is idle at `now`.
pub fn idle_expired(last: u64, now: u64) -> bool {
    now.saturating_sub(last) >= IDLE_SECS
}

/// Classes held in both hands: only the main-hand slots take them.
const TWO_HANDED: &[&str] = &[
    "Bows",
    "Crossbows",
    "Quarterstaves",
    "Staves",
    "Two Hand Maces",
    "Two Hand Swords",
    "Two Hand Axes",
    "Talismans",
];

/// Classes that only fit the off-hand slot.
const OFFHAND_ONLY: &[&str] = &[
    "Shields",
    "Tower Shields",
    "Crest Shields",
    "Targes",
    "Bucklers",
    "Foci",
    "Quivers",
];

/// Whether an item of `item_class` can go in `slot` (the check the flow runs on every
/// press). The main hand refuses off-hand-only classes; the off-hand takes a weapon too
/// (dual wield).
pub fn slot_fits(slot: &str, item_class: Option<&str>) -> bool {
    let Some(class) = item_class else {
        return false;
    };
    // The weapon swap set (I/II in the game) takes what the main sets take.
    let base = slot.trim_end_matches(" Swap");
    if base == "Weapon 1" && OFFHAND_ONLY.contains(&class) {
        return false;
    }
    if base == "Weapon 2" && TWO_HANDED.contains(&class) {
        return false;
    }
    slot::slots_for_item_class(class).contains(&base)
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
    /// What this very item is worth (Wealth's gear value): the trusted recommended price of
    /// the last price run of the captured gear that priced it, or the F2 price check's price
    /// when the player put it in the slot with "Use as my current item". Kept per slot and
    /// item: a new item in the slot starts without one. A capture press never prices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<crate::Price>,
    /// The F2 result of the press that saved this item, kept so its inventory icon, price tag
    /// and details come back after a restart (R-INV-013). Trimmed ([`SavedResult`]); old files
    /// without it load as `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<SavedResult>,
}

/// Most `skipped_mods` lines and characters per line a [`SavedResult`] keeps.
pub const SAVED_MODS_MAX: usize = 8;
pub const SAVED_TEXT_MAX: usize = 160;

/// What of an F2 result is kept on disk with the gear: the price and what the details view
/// needs, without the editable search filters, the listings or the item text again (the item
/// is the captured one). No clipboard text and no player or account names: only the quote's
/// numbers, its source and the mod lines of the item left out of the search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedResult {
    /// Unix time the result was saved.
    pub at: u64,
    /// The price, when the press found one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<SavedQuote>,
    /// Why there was no price (the result's own reason, never clipboard text).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_price: Option<String>,
}

/// A trimmed price answer (`pricing::Quote` without filters and samples).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedQuote {
    pub source: String,
    #[serde(default)]
    pub source_url: Option<String>,
    pub league: String,
    pub value: f64,
    pub unit: String,
    #[serde(default)]
    pub low: Option<f64>,
    #[serde(default)]
    pub high: Option<f64>,
    #[serde(default)]
    pub volume: Option<u32>,
    #[serde(default)]
    pub skipped_mods: Vec<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub fetched_at: Option<u64>,
    #[serde(default)]
    pub ninja_unreachable: bool,
    #[serde(default)]
    pub ninja_pair: Option<String>,
}

impl SavedResult {
    /// Cuts the result down to what is kept: at most [`SAVED_MODS_MAX`] mod lines and
    /// [`SAVED_TEXT_MAX`] characters per text.
    pub fn trimmed(mut self) -> Self {
        let cut = |t: &mut String| {
            if t.chars().count() > SAVED_TEXT_MAX {
                *t = t.chars().take(SAVED_TEXT_MAX).collect();
            }
        };
        if let Some(q) = &mut self.quote {
            q.skipped_mods.truncate(SAVED_MODS_MAX);
            q.skipped_mods.iter_mut().for_each(cut);
            cut(&mut q.source);
            cut(&mut q.league);
            cut(&mut q.unit);
        }
        if let Some(r) = &mut self.no_price {
            cut(r);
        }
        self
    }
}

/// The gear captured for one character.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub class: String,
    pub level: Option<u32>,
    /// Captured items by canonical slot name.
    pub slots: BTreeMap<String, CapturedItem>,
    /// Slots the player said hold nothing (the explicit "empty slot" choice): the Build
    /// view shows them empty even when an imported build has an item there. A slot that
    /// was only skipped is in neither list and keeps what the imported build has.
    #[serde(default)]
    pub empty: BTreeSet<String>,
    /// When the player last finished or changed a capture (or, for a record the game log
    /// created, when the log first named the character).
    pub updated_at: u64,
    /// The zone the game log last saw this character in, and its area level: right after a
    /// login, entering that zone again points at this character (change
    /// `character-from-log`). Local only, like the rest of the record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_area_level: Option<u32>,
    /// The league the character plays in (change `character-profiles`): the app's league
    /// when the profile was made. `None`: unknown (a profile migrated from before profiles),
    /// adopted by the current league only when the player picks it or the log names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub league: Option<String>,
    /// The character's own Path of Building build. A new profile has none: never another
    /// character's (only the explicit "copy a build" action puts one here).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<ProfileBuild>,
}

/// A profile's build: the export code (never logged) and a short label for lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileBuild {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Seconds since the Unix epoch when it was imported (or copied).
    #[serde(default)]
    pub saved_at: u64,
}

/// A build kept from before profiles whose owner is not known (or has no profile): on disk,
/// never shown on its own, reachable only through "copy a build from another character".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedBuild {
    pub id: u32,
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub saved_at: u64,
    /// The name it was linked to, when it was linked to a character with no record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

/// Which profile: the character's name and its league (`None`: unknown).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProfileKey {
    pub name: String,
    pub league: Option<String>,
}

impl Profile {
    pub fn key(&self) -> ProfileKey {
        ProfileKey {
            name: self.name.clone(),
            league: self.league.clone(),
        }
    }

    /// Nothing of the player's is on it (no gear, no empty marks, no build): a record the log
    /// made, which may make room for another.
    fn is_bare(&self) -> bool {
        self.slots.is_empty() && self.empty.is_empty() && self.build.is_none()
    }

    fn new(name: &str, class: &str, level: Option<u32>, league: Option<String>, now: u64) -> Self {
        Self {
            name: name.to_owned(),
            class: class.to_owned(),
            level,
            slots: BTreeMap::new(),
            empty: BTreeSet::new(),
            updated_at: now,
            last_area: None,
            last_area_level: None,
            league,
            build: None,
        }
    }
}

impl Profile {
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

/// What `profiles.json` holds (change `character-profiles`): every character profile of the
/// player (its build and gear), the active one and the archive of builds without an owner.
/// The one source of truth of "whose data is shown"; there is no global build or gear.
///
/// Lookups by name only see the profiles of [`league`](Self::league), the app's current
/// league (set by the app with [`set_league`](Self::set_league)); `active` is a profile of
/// that league or none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileStore {
    /// Format version (1).
    #[serde(default)]
    pub version: u32,
    /// The league the lookups and `active` refer to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub league: Option<String>,
    /// Name of the active profile in `league` (the one whose build and gear are shown).
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub characters: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub archive: Vec<ArchivedBuild>,
    /// The time stamp of the log's last login when `active` was chosen or proven (`None`:
    /// unknown, e.g. picked with the log off). A login read again later (the backfill after
    /// a restart) that is not newer does not undo the choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_login: Option<String>,
    /// The last profile of `league` that was active, kept when the log's doubt (a new login
    /// not yet proven) leaves none active: an F2 on an equipped item still saves to it
    /// (Denilson's rule, change `f2-equipped-always-saves`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_active: Option<String>,
}

/// The format of `profiles.json` written by this version.
pub const PROFILES_VERSION: u32 = 1;
/// Most archived builds kept.
pub const MAX_ARCHIVE: usize = 32;

impl ProfileStore {
    /// A store read from disk made safe: names and classes as `CharacterId::new` accepts,
    /// only slots of the walk, no duplicate (name, league), build codes within
    /// [`crate::build_link::MAX_CODE_BYTES`], at most [`MAX_CHARACTERS`] records (the least
    /// recently updated go first) and [`MAX_ARCHIVE`] archived builds; the active name must
    /// be a profile of the store's league.
    pub fn sanitized(mut self) -> Self {
        let mut seen = BTreeSet::new();
        self.characters.retain_mut(|c| {
            let Some(id) = CharacterId::new(&c.name, &c.class) else {
                return false;
            };
            c.name = id.name;
            c.class = id.class;
            c.slots
                .retain(|slot, _| CAPTURE_SLOTS.contains(&slot.as_str()));
            c.empty
                .retain(|slot| CAPTURE_SLOTS.contains(&slot.as_str()));
            c.league = c.league.take().filter(|l| valid_league(l));
            if c.build.as_ref().is_some_and(|b| !valid_code(&b.code)) {
                c.build = None;
            }
            seen.insert((c.name.clone(), c.league.clone()))
        });
        // Past the cap, profiles with a build go last, then those with gear (newest first).
        self.characters
            .sort_by_key(|c| std::cmp::Reverse((c.build.is_some(), !c.is_bare(), c.updated_at)));
        self.characters.truncate(MAX_CHARACTERS);
        self.league = self.league.take().filter(|l| valid_league(l));
        if self.active.as_ref().is_some_and(|a| self.pos(a).is_none()) {
            self.active = None;
        }
        if self.active.is_some() {
            self.last_active.clone_from(&self.active);
        }
        if self
            .last_active
            .as_ref()
            .is_some_and(|a| self.pos(a).is_none())
        {
            self.last_active = None;
        }
        self.archive.retain(|b| valid_code(&b.code));
        self.archive.truncate(MAX_ARCHIVE);
        self.version = PROFILES_VERSION;
        self
    }

    /// Index of `name`'s profile in the store's league.
    fn pos(&self, name: &str) -> Option<usize> {
        self.characters
            .iter()
            .position(|c| c.name == name && c.league == self.league)
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Profile> {
        let i = self.pos(name)?;
        self.characters.get_mut(i)
    }

    /// The app's league changed (or became known): lookups follow it, and an active profile
    /// of another league is no longer active (a new league means new characters).
    /// Returns whether the active profile went.
    pub fn set_league(&mut self, league: Option<&str>) -> bool {
        let league = league.map(str::to_owned).filter(|l| valid_league(l));
        if self.league == league {
            return false;
        }
        self.league = league;
        let gone = self.active.as_ref().is_some_and(|a| self.pos(a).is_none());
        if gone {
            self.active = None;
        }
        if self
            .last_active
            .as_ref()
            .is_some_and(|a| self.pos(a).is_none())
        {
            self.last_active = None;
        }
        gone
    }

    /// The profiles of the current league (what the picker and the log's detection know).
    pub fn roster(&self) -> impl Iterator<Item = &Profile> {
        self.characters.iter().filter(|c| c.league == self.league)
    }

    /// The names the log's detection knows as the player's: the league's profiles and the
    /// league-less ones (a level-up of one of those names adopts it).
    pub fn known(&self) -> impl Iterator<Item = &Profile> {
        self.roster().chain(self.unplaced())
    }

    /// Profiles without a league (migrated from before profiles) while the league is known:
    /// the picker lists them apart; picking one adopts it.
    pub fn unplaced(&self) -> impl Iterator<Item = &Profile> {
        let known = self.league.is_some();
        self.characters
            .iter()
            .filter(move |c| known && c.league.is_none())
    }

    /// Brings the league-less profile named `name` into the current league, when the current
    /// league has none of that name. The name is the character's on the realm, so it is the
    /// same character; a profile of a known league is never moved. `true` when adopted.
    pub fn adopt(&mut self, name: &str) -> bool {
        if self.league.is_none() || self.pos(name).is_some() {
            return false;
        }
        let league = self.league.clone();
        match self
            .characters
            .iter_mut()
            .find(|c| c.name == name && c.league.is_none())
        {
            Some(c) => {
                c.league = league;
                true
            }
            None => false,
        }
    }

    /// Takes `slot` back to what the imported build has: the capture (or the "empty"
    /// mark) is dropped.
    pub fn restore(&mut self, name: &str, slot: &str) {
        if let Some(c) = self.get_mut(name) {
            c.slots.remove(slot);
            c.empty.remove(slot);
        }
    }

    /// `name`'s profile in the current league.
    pub fn character(&self, name: &str) -> Option<&Profile> {
        self.characters.get(self.pos(name)?)
    }

    pub fn active_gear(&self) -> Option<&Profile> {
        self.character(self.active.as_deref()?)
    }

    /// The key of the active profile.
    pub fn active_key(&self) -> Option<ProfileKey> {
        self.active_gear().map(Profile::key)
    }

    /// The saved character the game log's name and class point at, in the current league:
    /// the exact pair, else the same name with another class (the character ascended, so the
    /// log now writes the ascendancy).
    pub fn for_log(&self, name: &str, class: &str) -> Option<&Profile> {
        self.roster()
            .find(|c| c.name == name && c.class == class)
            .or_else(|| self.roster().find(|c| c.name == name))
    }

    /// Makes `name` the active profile (`None`: none, the neutral state); `false` when the
    /// current league has no profile of that name.
    pub fn activate(&mut self, name: Option<&str>) -> bool {
        match name {
            None => {
                self.active = None;
                self.active_login = None;
                true
            }
            Some(n) if self.pos(n).is_some() => {
                self.active = Some(n.to_string());
                self.last_active = Some(n.to_string());
                true
            }
            Some(_) => false,
        }
    }

    /// The player's own character `id` was named (by the log's confirmation or the player's
    /// pick): its profile in the current league is created EMPTY when there is none (or a
    /// league-less one of that name is adopted), and its class, level and last zone kept
    /// current. A profile created here never pushes out one with gear or a build: at
    /// [`MAX_CHARACTERS`] the oldest bare one makes room, else nothing is created. `true`
    /// when something changed (the caller saves).
    pub fn remember(
        &mut self,
        id: &CharacterId,
        level: Option<u32>,
        area: Option<&str>,
        area_level: Option<u32>,
        now: u64,
    ) -> bool {
        let adopted = self.adopt(&id.name);
        if let Some(c) = self.get_mut(&id.name) {
            let mut changed = adopted;
            if c.class != id.class {
                c.class.clone_from(&id.class);
                changed = true;
            }
            if level.is_some() && c.level != level {
                c.level = level;
                changed = true;
            }
            if let Some(area) = area
                && (c.last_area.as_deref() != Some(area) || c.last_area_level != area_level)
            {
                c.last_area = Some(area.to_owned());
                c.last_area_level = area_level;
                changed = true;
            }
            return changed;
        }
        if !self.make_room() {
            return false;
        }
        let mut profile = Profile::new(&id.name, &id.class, level, self.league.clone(), now);
        profile.last_area = area.map(str::to_owned);
        profile.last_area_level = area.and(area_level);
        self.characters.push(profile);
        true
    }

    /// What the game log says about who plays, applied to the active profile (the one
    /// decider of `gear.rs::follow_log`, change `character-profiles`). `true` when the store
    /// changed (the caller saves).
    ///
    /// - [`LogSeen::Proven`]: the log proved the player's own character (a known name's
    ///   level-up or death, the player's "yes" or pick): its profile is remembered (EMPTY
    ///   when new) and made active; with no room for it, none is active.
    /// - [`LogSeen::Unsure`]: a login (or client start) with no proof since: none is active,
    ///   never the previous character, unless the login is not newer than the one the active
    ///   profile was chosen after (the same login read again after a restart).
    /// - [`LogSeen::Nothing`]: the player's own pick stays.
    pub fn follow_log(&mut self, seen: LogSeen<'_>, now: u64) -> bool {
        match seen {
            LogSeen::Proven {
                id,
                level,
                area,
                area_level,
                login_at,
            } => {
                let mut changed = self.remember(id, level, area, area_level, now);
                if self.active_login.as_deref() != login_at {
                    self.active_login = login_at.map(str::to_owned);
                    changed = true;
                }
                if self.active.as_deref() != Some(id.name.as_str()) {
                    if !self.activate(Some(&id.name)) {
                        self.active = None;
                    }
                    changed = true;
                }
                changed
            }
            LogSeen::Unsure { login_at } => {
                let older = matches!(
                    (login_at, self.active_login.as_deref()),
                    (Some(login), Some(chosen)) if login <= chosen
                );
                if older {
                    return false;
                }
                self.active_login = None;
                self.active.take().is_some()
            }
            LogSeen::Nothing => false,
        }
    }

    /// Frees a place for a new profile when the store is full: the oldest bare one that is
    /// not active goes. `false` when none can go.
    fn make_room(&mut self) -> bool {
        if self.characters.len() < MAX_CHARACTERS {
            return true;
        }
        let active = self.active_key();
        let victim = self
            .characters
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_bare() && Some(c.key()) != active)
            .min_by_key(|(_, c)| c.updated_at)
            .map(|(i, _)| i);
        match victim {
            Some(i) => {
                self.characters.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn forget(&mut self, name: &str) {
        if let Some(i) = self.pos(name) {
            self.characters.remove(i);
        }
        if self.active.as_deref() == Some(name) {
            self.active = None;
        }
        if self.last_active.as_deref() == Some(name) {
            self.last_active = None;
        }
    }

    /// The active profile's build (`None`: no active profile, or it has none).
    pub fn active_build(&self) -> Option<&ProfileBuild> {
        self.active_gear()?.build.as_ref()
    }

    /// Sets (or, with `None`, removes) the ACTIVE profile's build. `false` without an
    /// active profile or with a code that is not acceptable: never another profile's.
    pub fn set_active_build(&mut self, build: Option<ProfileBuild>) -> bool {
        if build.as_ref().is_some_and(|b| !valid_code(&b.code)) {
            return false;
        }
        let Some(name) = self.active.clone() else {
            return false;
        };
        match self.get_mut(&name) {
            Some(c) => {
                c.build = build;
                true
            }
            None => false,
        }
    }

    /// [`set_active_build`](Self::set_active_build) only while `name` is still the active
    /// profile (the one the player acted on): `false` when another one became active.
    pub fn set_build_of(&mut self, name: &str, build: Option<ProfileBuild>) -> bool {
        self.active.as_deref() == Some(name) && self.set_active_build(build)
    }

    /// Sets the label of `key`'s build (decoded later than it was saved).
    pub fn set_build_label(&mut self, key: &ProfileKey, label: String) {
        if let Some(b) = self
            .characters
            .iter_mut()
            .find(|c| c.key() == *key)
            .and_then(|c| c.build.as_mut())
        {
            b.label = Some(label);
        }
    }

    /// Sets the label of the build behind a [`copy_sources`](Self::copy_sources) id (or the
    /// same id shape for the active profile), decoded later than it was saved.
    pub fn set_source_label(&mut self, id: &str, label: String) {
        match BuildSourceId::decode(id) {
            Some(BuildSourceId::Profile(key)) => self.set_build_label(&key, label),
            Some(BuildSourceId::Archive(n)) => {
                if let Some(b) = self.archive.iter_mut().find(|b| b.id == n) {
                    b.label = Some(label);
                }
            }
            None => {}
        }
    }

    /// The builds "Copy a build from another character" lists: every other profile's (any
    /// league), then the archived ones, newest first. Only on the player's click.
    pub fn copy_sources(&self) -> Vec<BuildSource> {
        let active = self.active_key();
        let mut out: Vec<BuildSource> = self
            .characters
            .iter()
            .filter(|c| Some(c.key()) != active)
            .filter_map(|c| {
                let b = c.build.as_ref()?;
                Some(BuildSource {
                    id: BuildSourceId::Profile(c.key()).encode(),
                    owner: Some(c.name.clone()),
                    league: c.league.clone(),
                    label: b.label.clone(),
                    saved_at: b.saved_at,
                    archived: false,
                })
            })
            .collect();
        out.sort_by_key(|s| std::cmp::Reverse(s.saved_at));
        let mut archived: Vec<BuildSource> = self
            .archive
            .iter()
            .map(|b| BuildSource {
                id: BuildSourceId::Archive(b.id).encode(),
                owner: b.owner.clone(),
                league: None,
                label: b.label.clone(),
                saved_at: b.saved_at,
                archived: true,
            })
            .collect();
        archived.sort_by_key(|s| std::cmp::Reverse(s.saved_at));
        out.extend(archived);
        out
    }

    /// The code and label of a [`copy_sources`](Self::copy_sources) entry.
    pub fn source_build(&self, id: &str) -> Option<ProfileBuild> {
        match BuildSourceId::decode(id)? {
            BuildSourceId::Profile(key) => self
                .characters
                .iter()
                .find(|c| c.key() == key)?
                .build
                .clone(),
            BuildSourceId::Archive(n) => {
                self.archive
                    .iter()
                    .find(|b| b.id == n)
                    .map(|b| ProfileBuild {
                        code: b.code.clone(),
                        label: b.label.clone(),
                        saved_at: b.saved_at,
                    })
            }
        }
    }

    /// The player's explicit "copy this build to my character": the source's build becomes
    /// a copy on the ACTIVE profile (dated now). `false` without an active profile or source.
    pub fn copy_build(&mut self, id: &str, now: u64) -> bool {
        let Some(name) = self.active.clone() else {
            return false;
        };
        self.copy_build_to(&name, id, now)
    }

    /// [`copy_build`](Self::copy_build) only while `name` is still the active profile.
    pub fn copy_build_to(&mut self, name: &str, id: &str, now: u64) -> bool {
        let Some(mut build) = self.source_build(id) else {
            return false;
        };
        build.saved_at = now;
        self.set_build_of(name, Some(build))
    }

    /// Applies a finished session: the captured slots replace the character's, the ones
    /// marked empty become empty, and the character becomes the active one. Skipped
    /// slots and a single slot recapture leave everything else as it was.
    pub fn apply(&mut self, done: &SessionResult, level: Option<u32>, now: u64) {
        self.adopt(&done.character.name);
        let mut gear = self
            .pos(&done.character.name)
            .map(|i| self.characters.remove(i))
            .unwrap_or_else(|| {
                Profile::new(
                    &done.character.name,
                    &done.character.class,
                    level,
                    self.league.clone(),
                    now,
                )
            });
        gear.class.clone_from(&done.character.class);
        if level.is_some() {
            gear.level = level;
        }
        for (slot, item) in &done.captured {
            // The same item captured again (same name, rarity and mods) keeps its price.
            let price = gear
                .slots
                .get(slot)
                .filter(|old| old.item == *item)
                .and_then(|old| old.price.clone());
            let result = gear
                .slots
                .get(slot)
                .filter(|old| old.item == *item)
                .and_then(|old| old.result.clone());
            gear.slots.insert(
                slot.clone(),
                CapturedItem {
                    item: item.clone(),
                    captured_at: now,
                    price,
                    result,
                },
            );
            gear.empty.remove(slot);
        }
        for slot in &done.empty {
            gear.slots.remove(slot);
            gear.empty.insert(slot.clone());
        }
        gear.updated_at = now;
        self.active = Some(gear.name.clone());
        self.last_active = Some(gear.name.clone());
        self.characters.push(gear);
        while self.characters.len() > MAX_CHARACTERS {
            // The least recently updated bare one that is not the active character, else the
            // oldest without a build; one with a build is never dropped (the store may then
            // hold more).
            let active = self.active_key();
            let bare = self
                .characters
                .iter()
                .enumerate()
                .filter(|(_, c)| Some(c.key()) != active && c.build.is_none())
                .min_by_key(|(_, c)| (!c.is_bare(), c.updated_at))
                .map(|(i, _)| i);
            match bare {
                Some(i) => {
                    self.characters.remove(i);
                }
                None => break,
            }
        }
    }

    /// The characters a [`CharacterSource`] lists (a future GGG account API): each one's
    /// profile is created (empty) or has its class and level brought up to date, in the
    /// character's own league. Builds and captured gear are never touched. Returns how many
    /// profiles changed.
    pub fn sync_from_source(&mut self, listed: &[SourceCharacter], now: u64) -> usize {
        let mut changed = 0;
        for s in listed {
            let Some(id) = CharacterId::new(&s.name, &s.class) else {
                continue;
            };
            let league = s.league.clone().filter(|l| valid_league(l));
            if let Some(c) = self
                .characters
                .iter_mut()
                .find(|c| c.name == id.name && c.league == league)
            {
                if c.class != id.class || (s.level.is_some() && c.level != s.level) {
                    c.class.clone_from(&id.class);
                    if s.level.is_some() {
                        c.level = s.level;
                    }
                    changed += 1;
                }
                continue;
            }
            if !self.make_room() {
                break;
            }
            self.characters
                .push(Profile::new(&id.name, &id.class, s.level, league, now));
            changed += 1;
        }
        changed
    }

    /// The one-time move from the files of before profiles (change `character-profiles`):
    /// `gear` is the old `gear.json` (its records become league-less profiles), `lib` the
    /// old `builds.json` and `legacy` the code of the older `build.json`. A build linked to
    /// a character with a record goes on that profile; the unlinked build, a build linked to
    /// a name with no record and the old `build.json` go to the archive (kept, never shown
    /// on their own). No profile is active afterwards: the player or the log says who plays.
    pub fn migrate(
        gear: Option<ProfileStore>,
        lib: Option<&crate::build_link::BuildLibrary>,
        legacy: Option<String>,
        now: u64,
    ) -> Self {
        let mut store = gear.unwrap_or_default();
        // The old file had no leagues: every record is league-less.
        store.league = None;
        store.active = None;
        for c in &mut store.characters {
            c.league = None;
            c.build = None;
        }
        store.archive.clear();
        let mut store = store.sanitized();
        let mut archive =
            |code: String, label: Option<String>, saved_at: u64, owner: Option<String>| {
                if !valid_code(&code)
                    || store.archive.iter().any(|b| b.code == code)
                    || store.archive.len() >= MAX_ARCHIVE
                {
                    return;
                }
                let id = store.archive.len() as u32;
                store.archive.push(ArchivedBuild {
                    id,
                    code,
                    label,
                    saved_at,
                    owner,
                });
            };
        let mut linked_ids = BTreeSet::new();
        if let Some(lib) = lib {
            for (name, id) in &lib.links {
                let Some(b) = lib.builds.iter().find(|b| b.id == *id) else {
                    continue;
                };
                linked_ids.insert(*id);
                let build = ProfileBuild {
                    code: b.code.clone(),
                    label: b.label.clone(),
                    saved_at: b.saved_at,
                };
                match store.characters.iter_mut().find(|c| c.name == *name) {
                    Some(c) if valid_code(&build.code) => c.build = Some(build),
                    Some(_) => {}
                    None => archive(build.code, build.label, build.saved_at, Some(name.clone())),
                }
            }
            for b in &lib.builds {
                if !linked_ids.contains(&b.id) {
                    archive(b.code.clone(), b.label.clone(), b.saved_at, None);
                }
            }
        }
        if let Some(code) = legacy {
            archive(code, None, now, None);
        }
        store.version = PROFILES_VERSION;
        store
    }
}

/// What the game log says about who plays ([`ProfileStore::follow_log`]).
#[derive(Debug, Clone, Copy)]
pub enum LogSeen<'a> {
    Proven {
        id: &'a CharacterId,
        level: Option<u32>,
        area: Option<&'a str>,
        area_level: Option<u32>,
        /// The log's last login time stamp (`Progress::login_at`).
        login_at: Option<&'a str>,
    },
    /// A login with no proof since, at `login_at` (the log's time stamp).
    Unsure {
        login_at: Option<&'a str>,
    },
    Nothing,
}

/// One entry of "Copy a build from another character": who it belongs to (or archived),
/// the league, the label and when it was saved. `id` is opaque to the overlay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildSource {
    pub id: String,
    pub owner: Option<String>,
    pub league: Option<String>,
    pub label: Option<String>,
    pub saved_at: u64,
    pub archived: bool,
}

enum BuildSourceId {
    Profile(ProfileKey),
    Archive(u32),
}

impl BuildSourceId {
    /// `p:<league>:<name>` (names have no `:`) or `a:<id>`.
    fn encode(&self) -> String {
        match self {
            Self::Profile(k) => format!("p:{}:{}", k.league.as_deref().unwrap_or(""), k.name),
            Self::Archive(n) => format!("a:{n}"),
        }
    }

    fn decode(id: &str) -> Option<Self> {
        if let Some(n) = id.strip_prefix("a:") {
            return n.parse().ok().map(Self::Archive);
        }
        let (league, name) = id.strip_prefix("p:")?.rsplit_once(':')?;
        Some(Self::Profile(ProfileKey {
            name: name.to_owned(),
            league: (!league.is_empty()).then(|| league.to_owned()),
        }))
    }
}

/// A character as a source lists it (the shape of GGG's `GET /character/poe2` entries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceCharacter {
    pub name: String,
    pub class: String,
    pub level: Option<u32>,
    pub league: Option<String>,
}

/// Where the player's characters can come from besides the game log and the player's own
/// pick: GGG's account API (`GET /character/poe2` for the list, the per-character endpoint
/// for equipment, skills and passives), behind the player's OAuth consent, once GGG opens
/// app registration again. Not implemented yet; the profile store takes its list through
/// [`ProfileStore::sync_from_source`].
pub trait CharacterSource {
    type Error;
    /// The account's characters with their league, class and level.
    fn characters(&self) -> Result<Vec<SourceCharacter>, Self::Error>;
    /// One character's equipped items by Path of Building slot name.
    fn equipment(&self, name: &str) -> Result<Vec<(String, Item)>, Self::Error>;
}

/// A league name as the app keeps it: non-empty, at most 64 chars, no control characters.
fn valid_league(league: &str) -> bool {
    !league.trim().is_empty()
        && league.chars().count() <= 64
        && !league.chars().any(char::is_control)
}

fn valid_code(code: &str) -> bool {
    !code.trim().is_empty() && code.len() <= crate::build_link::MAX_CODE_BYTES
}

/// Why a press does not count as an item equipped in a slot (change `gear-equipped-only`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotEquipped {
    /// exiled cannot tell where the cursor was: no calibration for this client size, or
    /// the game was not in front.
    Unknown,
    /// The press was on the bag, off the inventory, or on another equipment slot.
    Elsewhere,
}

/// The capture slot an item pressed on equipment slot `slot` goes to: its Path of Building
/// name. The weapons shown are the active set (I or II: exiled cannot see which), saved as
/// the main set.
pub fn capture_slot(slot: EquipSlot) -> &'static str {
    slot.pob_name()
}

/// Whether a press at `at` was on capture slot `slot` of the equipment. A weapon swap slot
/// ("Weapon 1 Swap") takes a press on its weapon's place, which shows the active set.
pub fn equipped_in(at: PressPlace, slot: &str) -> Result<(), NotEquipped> {
    match at {
        PressPlace::Unknown => Err(NotEquipped::Unknown),
        PressPlace::Equipped { slot: pressed }
            if pressed.pob_name() == slot.trim_end_matches(" Swap") =>
        {
            Ok(())
        }
        _ => Err(NotEquipped::Elsewhere),
    }
}

/// Why a price-check press did not save its item as gear (change `gear-equipped-only`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSkip {
    /// Not pressed on an equipment slot, or exiled cannot tell: nothing said.
    NotEquipped,
    /// No active character: the overlay says to pick one.
    NoCharacter,
    /// The item's class does not go in the slot it was pressed on.
    Misfit,
}

/// Why an item could not be put in a slot of the current gear or as a build target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseError {
    /// No character has captured gear: capture first.
    NoCharacter,
    /// The item's class does not go in the slot.
    Misfit,
}

impl ProfileStore {
    /// "Use as my current item": puts `item` in `slot` of the active character's gear,
    /// as a one-slot capture does (same record, same date rule). Reads nothing: the item
    /// is the one the last F2 press already copied.
    pub fn use_item(&mut self, slot: &str, item: Item, now: u64) -> Result<(), UseError> {
        let id = self
            .active_gear()
            .map(Profile::id)
            .ok_or(UseError::NoCharacter)?;
        self.use_item_for(&id, slot, item, now)
    }

    /// Whose gear an F2 on an equipped item goes to (change `f2-equipped-always-saves`):
    /// the active profile; with none active (the log's doubt after a new login), the last
    /// one that was active; with none, the league's only profile. `None` only when that is
    /// truly ambiguous (several profiles, none ever active) or there is no profile.
    pub fn save_target(&self) -> Option<&Profile> {
        if let Some(active) = self.active_gear() {
            return Some(active);
        }
        if let Some(last) = self.last_active.as_deref().and_then(|n| self.character(n)) {
            return Some(last);
        }
        let mut roster = self.roster();
        match (roster.next(), roster.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }

    /// A price-check press on an equipment slot (change `gear-equipped-only`): the item
    /// replaces that slot's item in the gear of [`ProfileStore::save_target`] (the active
    /// character, else the last active one, else the only one), with no click. Returns the
    /// character's name and the slot. Never creates a character, and never saves an item
    /// pressed on the bag, off the inventory, or where exiled cannot tell (the game not in
    /// front).
    pub fn save_pressed(
        &mut self,
        at: PressPlace,
        item: &Item,
        now: u64,
    ) -> Result<(String, &'static str), SaveSkip> {
        let slot = capture_slot(at.equipped().ok_or(SaveSkip::NotEquipped)?);
        let id = self
            .save_target()
            .map(Profile::id)
            .ok_or(SaveSkip::NoCharacter)?;
        // Saving into the last active (or only) profile does not make it active: the log's
        // doubt stands until it proves who plays or the player answers.
        let (active, active_login) = (self.active.clone(), self.active_login.clone());
        self.use_item_for(&id, slot, item.clone(), now)
            .map_err(|_| SaveSkip::Misfit)?;
        self.active = active;
        self.active_login = active_login;
        Ok((id.name, slot))
    }

    /// The price of a press that [`ProfileStore::save_pressed`] saved: goes on `slot` of
    /// `name`'s gear only while that slot still holds `item`. `true` when it was set.
    pub fn set_price_of(
        &mut self,
        name: &str,
        slot: &str,
        item: &Item,
        price: crate::Price,
    ) -> bool {
        match self.get_mut(name).and_then(|g| g.slots.get_mut(slot)) {
            Some(c) if c.item == *item => {
                c.price = Some(price);
                true
            }
            _ => false,
        }
    }

    /// Records the F2 result of the item pressed on a slot of `name`'s gear, while the slot
    /// still holds that item (R-INV-013). `false` when it does not.
    pub fn set_result_of(
        &mut self,
        name: &str,
        slot: &str,
        item: &Item,
        result: SavedResult,
    ) -> bool {
        match self.get_mut(name).and_then(|g| g.slots.get_mut(slot)) {
            Some(c) if c.item == *item => {
                c.result = Some(result.trimmed());
                true
            }
            _ => false,
        }
    }

    /// Records the F2 price of the item now in `slot` of `name`'s gear (after
    /// [`ProfileStore::use_item_for`] put it there); nothing when the slot is empty.
    pub fn set_price(&mut self, name: &str, slot: &str, price: Option<crate::Price>) {
        if let Some(c) = self.get_mut(name).and_then(|g| g.slots.get_mut(slot)) {
            c.price = price;
        }
    }

    /// Records the prices of a price run of the active character's gear: each `(slot,
    /// item name, rarity, price)` goes on the captured item of that slot only when it is
    /// still the item the run priced (same name, else base type, and rarity), so a slot
    /// changed since, or one item put in later, never takes or drops another slot's price.
    /// `character` is the one the run priced (not whoever is active when it ends);
    /// `only_missing` leaves items that already have a price alone (the one-time copy of a
    /// run saved before prices were kept on the items). Returns how many slots took a price.
    pub fn set_run_prices(
        &mut self,
        character: &str,
        prices: &[(String, String, item_parser::Rarity, crate::Price)],
        only_missing: bool,
    ) -> usize {
        let Some(gear) = self.get_mut(character) else {
            return 0;
        };
        let mut n = 0;
        for (slot, item_name, rarity, price) in prices {
            if let Some(c) = gear.slots.get_mut(slot) {
                let shown = c.item.name.as_deref().unwrap_or(&c.item.base_type);
                if shown == item_name
                    && c.item.rarity == *rarity
                    && !(only_missing && c.price.is_some())
                {
                    c.price = Some(price.clone());
                    n += 1;
                }
            }
        }
        n
    }

    /// The same for `id`, creating the character's record (and making it the active one)
    /// when it has none yet: F2 can build the gear item by item with no prior capture.
    pub fn use_item_for(
        &mut self,
        id: &CharacterId,
        slot: &str,
        item: Item,
        now: u64,
    ) -> Result<(), UseError> {
        let id = id.clone();
        if !slot_fits(slot, item.item_class.as_deref()) {
            return Err(UseError::Misfit);
        }
        let mut one = CaptureSession::single(id, slot);
        one.offer(item);
        let done = one.result().ok_or(UseError::Misfit)?;
        self.apply(&done, None, now);
        Ok(())
    }
}

/// The player's own wanted items for slots of the build, over the imported build's: set
/// from an item the player price-checked, local to this machine, undone per slot with
/// `restore` ("restaurar PoB").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildTargets {
    #[serde(default)]
    pub items: BTreeMap<String, Item>,
}

impl BuildTargets {
    /// Makes `item` the build's wanted item for `slot`.
    pub fn set(&mut self, slot: &str, item: Item) -> Result<(), UseError> {
        if !slot_fits(slot, item.item_class.as_deref()) {
            return Err(UseError::Misfit);
        }
        self.items.insert(slot.to_string(), item);
        Ok(())
    }

    /// Back to the imported build's item for `slot`.
    pub fn restore(&mut self, slot: &str) -> bool {
        self.items.remove(slot).is_some()
    }

    /// The overrides in slot order, as the build takes them.
    pub fn as_items(&self) -> Vec<(String, Item)> {
        let mut out: Vec<(String, Item)> = self
            .items
            .iter()
            .map(|(s, i)| (s.clone(), i.clone()))
            .collect();
        out.sort_by_key(|(slot, _)| slot::slot_rank(slot));
        out
    }

    /// A store read from disk made safe: only slots of the walk.
    pub fn sanitized(mut self) -> Self {
        self.items
            .retain(|s, _| CAPTURE_SLOTS.contains(&s.as_str()));
        self
    }
}

/// What a finished session hands to [`ProfileStore::apply`].
#[derive(Debug, Clone, PartialEq)]
pub struct SessionResult {
    pub character: CharacterId,
    pub captured: BTreeMap<String, Item>,
    /// Slots the player marked empty.
    pub empty: BTreeSet<String>,
}

/// Where one slot stands in a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Pending,
    Current,
    Captured,
    /// Left as it is (an imported build's item stays).
    Skipped,
    /// Marked empty.
    Empty,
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
    /// The item was not pressed on `slot` of the equipment (the bag, elsewhere, another
    /// slot), or exiled cannot tell (`uncalibrated`, a historic name: the game was not in
    /// front at the press; a calibration is no longer needed, change `f2-equipped-always-saves`): nothing stored, same slot (change
    /// `gear-equipped-only`).
    NotEquipped { slot: String, uncalibrated: bool },
    /// The session was already finished or cancelled.
    Inactive,
    /// The press failed in a way that says nothing to the player (no text copied at all):
    /// same as outside a capture, silent.
    Ignored,
}

/// A walk over some slots, collecting one item per slot.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureSession {
    character: CharacterId,
    order: Vec<String>,
    pos: usize,
    captured: BTreeMap<String, Item>,
    /// Left as they are: shown as skipped, never applied.
    skipped: BTreeSet<String>,
    empty: BTreeSet<String>,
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
            empty: BTreeSet::new(),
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

    fn clear(&mut self, slot: &str) {
        self.captured.remove(slot);
        self.skipped.remove(slot);
        self.empty.remove(slot);
    }

    fn store(&mut self, slot: &str, item: Item) {
        self.clear(slot);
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

    /// Leaves the current slot as it is (an imported build's item stays) and moves on.
    pub fn skip(&mut self) {
        self.mismatch = None;
        if let Some(slot) = self.current().map(str::to_string) {
            self.clear(&slot);
            self.skipped.insert(slot);
            self.pos += 1;
        }
    }

    /// Says the current slot holds nothing and moves on.
    pub fn mark_empty(&mut self) {
        self.mismatch = None;
        if let Some(slot) = self.current().map(str::to_string) {
            self.clear(&slot);
            self.empty.insert(slot);
            self.pos += 1;
        }
    }

    /// Goes back one slot (to redo it); what was captured there is dropped.
    pub fn back(&mut self) {
        self.mismatch = None;
        if self.pos > 0 {
            self.pos -= 1;
            let slot = self.order[self.pos].clone();
            self.clear(&slot);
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
        self.clear(slot);
        true
    }

    /// What to save when the walk ends; `None` while slots are left. Cancel simply drops
    /// the session.
    pub fn result(&self) -> Option<SessionResult> {
        self.is_done().then(|| SessionResult {
            character: self.character.clone(),
            captured: self.captured.clone(),
            empty: self.empty.clone(),
        })
    }

    /// The same, before the end: a walk the player finishes early keeps what it has
    /// (slots not reached are left as they were).
    pub fn partial_result(&self) -> SessionResult {
        SessionResult {
            character: self.character.clone(),
            captured: self.captured.clone(),
            empty: self.empty.clone(),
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
                } else if self.empty.contains(slot) {
                    StepState::Empty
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

/// Why a press gave no item, from what the app can tell without reading anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyCause {
    /// The game was not the foreground window, so no Ctrl+C was sent (the player clicked the
    /// overlay or another window): "click the game and press the hotkey again".
    GameNotInFront,
    /// The copy was allowed and the game in front, but nothing item-like came back: nothing
    /// under the cursor.
    NoItem,
}

/// Tells the two empty-press causes apart. With "Copy the item for me" on, the Ctrl+C is
/// sent only when the game is in front; when it was not, an empty clipboard says nothing
/// about the item under the cursor.
pub fn why_empty(copy_item: bool, game_in_front: bool) -> EmptyCause {
    if copy_item && !game_in_front {
        EmptyCause::GameNotInFront
    } else {
        EmptyCause::NoItem
    }
}

/// Whether a press may use the clipboard text it read (R-INV-001). With "Copy the item for
/// me" on, only the text this press's own Ctrl+C put there (`copied`) says what is under the
/// cursor: text left over from an earlier copy (an empty slot, the game ignoring the copy,
/// the copy's timeout, or the game not in front) would be priced, saved as gear and drawn
/// at the cursor as if it were there, so the press is empty instead ([`why_empty`]). With it
/// off (the two-key flow) the player's own Ctrl+C made the text: it is used as it is.
pub fn press_text(copy_item: bool, copied: bool, game_in_front: bool) -> Result<(), EmptyCause> {
    if !copy_item || copied {
        Ok(())
    } else {
        Err(why_empty(copy_item, game_in_front))
    }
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
/// or not a capture is active: the flow never sends or reads anything extra. During a
/// capture, a read error for which `silent` is true (nothing was copied at all) changes
/// nothing and says nothing, as outside a capture.
///
/// `at` is where the cursor was at the press: a session stores only an item pressed on the
/// equipment slot it waits for ([`equipped_in`], change `gear-equipped-only`).
pub fn route_press<E>(
    session: Option<&mut CaptureSession>,
    at: PressPlace,
    read: impl FnOnce() -> Result<Item, E>,
    silent: impl Fn(&E) -> bool,
) -> Routed<Item, E> {
    let parsed = read();
    match session {
        None => Routed::Hub(parsed),
        Some(session) => Routed::Capture(match parsed {
            Ok(item) => match session.current().map(str::to_string) {
                Some(slot) => match equipped_in(at, &slot) {
                    Ok(()) => session.offer(item),
                    Err(e) => Offer::NotEquipped {
                        slot,
                        uncalibrated: e == NotEquipped::Unknown,
                    },
                },
                None => Offer::Inactive,
            },
            Err(e) if silent(&e) => Offer::Ignored,
            Err(_) if session.is_done() => Offer::Inactive,
            Err(_) => Offer::NotAnItem,
        }),
    }
}

/// Keeps the session a press worked on (`working`) only when nobody changed it meanwhile
/// (`current` still equals `before`, the copy the press started from): a click on Skip
/// during the clipboard wait wins, and the press is dropped. Returns whether it was kept.
pub fn commit_press(
    current: &mut Option<CaptureSession>,
    before: &Option<CaptureSession>,
    working: Option<CaptureSession>,
) -> bool {
    if current == before {
        *current = working;
        true
    } else {
        false
    }
}

/// How long a press on an equipped item waits for the player to name the character (change
/// `f2-equipped-always-saves`): past that, the equipment may have changed.
pub const WAIT_FOR: u64 = 10 * 60;

/// Most presses that wait at once (one per slot).
const WAITING_KEPT: usize = 32;

/// A press on an equipped item that had no character to go to (several profiles, none ever
/// active), with the price that arrived meanwhile.
#[derive(Debug, Clone, PartialEq)]
pub struct WaitingPress {
    pub check_id: u64,
    pub at: PressPlace,
    pub item: Item,
    pub price: Option<crate::Price>,
    /// Seconds of the press.
    pub pressed_at: u64,
}

/// The presses waiting for the character (change `f2-equipped-always-saves`). They are saved
/// the moment a profile becomes active (the player's pick, the log's proof, a finished
/// capture) and dropped when that slot is saved again meanwhile or after [`WAIT_FOR`], so a
/// press never lands on a character long after, or over a newer item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waiting(Vec<WaitingPress>);

impl Waiting {
    /// Keeps `press`; an older one of the same slot goes.
    pub fn push(&mut self, press: WaitingPress) {
        self.0.retain(|p| p.at != press.at);
        self.0.push(press);
        let extra = self.0.len().saturating_sub(WAITING_KEPT);
        self.0.drain(..extra);
    }

    /// The slot at `at` was saved by a newer press: what waited for it goes.
    pub fn saved(&mut self, at: PressPlace) {
        self.0.retain(|p| p.at != at);
    }

    /// The price of press `check_id` arrived while it waits. `true` when it waits.
    pub fn set_price(&mut self, check_id: u64, price: crate::Price) -> bool {
        match self.0.iter_mut().find(|p| p.check_id == check_id) {
            Some(p) => {
                p.price = Some(price);
                true
            }
            None => false,
        }
    }

    /// A press shown again under a new check id.
    pub fn repoint(&mut self, old: u64, new: u64) {
        if let Some(p) = self.0.iter_mut().find(|p| p.check_id == old) {
            p.check_id = new;
        }
    }

    /// A profile became active at `now`: every press still fresh, oldest first; the queue is
    /// empty afterwards.
    pub fn take_fresh(&mut self, now: u64) -> Vec<WaitingPress> {
        std::mem::take(&mut self.0)
            .into_iter()
            .filter(|p| now.saturating_sub(p.pressed_at) <= WAIT_FOR)
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::inventory::{EquipSlot, PressPlace};

    const WEAPON1: PressPlace = PressPlace::Equipped {
        slot: EquipSlot::Weapon1,
    };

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
        for split in ["Tower Shields", "Crest Shields", "Targes"] {
            assert!(slot_fits("Weapon 2", Some(split)), "{split}");
            assert!(!slot_fits("Weapon 1", Some(split)), "{split}");
        }
        assert!(slot_fits("Weapon 2", Some("Daggers")));
        assert!(!slot_fits("Weapon 2", Some("Crossbows")));
        assert!(!slot_fits("Weapon 2 Swap", Some("Two Hand Maces")));
        assert!(slot_fits("Weapon 1", Some("Two Hand Maces")));
        assert!(!slot_fits("Weapon 1", Some("Shields")));
        assert!(!slot_fits("Weapon 1", Some("Foci")));
        assert!(slot_fits("Weapon 1 Swap", Some("Crossbows")));
        assert!(slot_fits("Weapon 2 Swap", Some("Shields")));
        assert!(!slot_fits("Weapon 1 Swap", Some("Shields")));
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
        s.skip();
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
        for _ in 0..4 {
            s.skip();
        }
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
        assert!(r.empty.is_empty());
        assert_eq!(s.offer(item("Helmets", "H2")), Offer::Inactive);
    }

    #[test]
    fn a_press_reads_exactly_once_and_goes_to_the_slot_during_capture() {
        let reads = Cell::new(0);
        let mut s = CaptureSession::full(me());
        let routed = route_press(
            Some(&mut s),
            WEAPON1,
            || {
                reads.set(reads.get() + 1);
                Ok::<_, ()>(item("Crossbows", "A"))
            },
            |_| false,
        );
        assert_eq!(reads.get(), 1);
        assert_eq!(
            routed,
            Routed::Capture(Offer::Stored {
                slot: "Weapon 1".into()
            })
        );

        let routed = route_press::<()>(
            None,
            PressPlace::Unknown,
            || {
                reads.set(reads.get() + 1);
                Ok(item("Crossbows", "A"))
            },
            |_| false,
        );
        assert_eq!(reads.get(), 2);
        assert!(matches!(routed, Routed::Hub(Ok(_))));
    }

    #[test]
    fn a_press_without_an_item_keeps_the_slot() {
        let mut s = CaptureSession::full(me());
        let routed = route_press(
            Some(&mut s),
            WEAPON1,
            || Err::<Item, _>("not an item"),
            |_| false,
        );
        assert_eq!(routed, Routed::Capture(Offer::NotAnItem));
        let routed = route_press(
            Some(&mut s),
            WEAPON1,
            || Err::<Item, _>("no text"),
            |e| *e == "no text",
        );
        assert_eq!(routed, Routed::Capture(Offer::Ignored));
        assert_eq!(s.current(), Some("Weapon 1"));
        let routed = route_press(
            None,
            PressPlace::Unknown,
            || Err::<Item, _>("not an item"),
            |_| false,
        );
        assert_eq!(routed, Routed::Hub(Err("not an item")));
    }

    fn walk(character: CharacterId) -> CaptureSession {
        let mut s = CaptureSession::full(character);
        s.offer(item("Crossbows", "Bow"));
        for _ in 0..3 {
            s.skip();
        }
        s.offer(item("Helmets", "Hat"));
        s.mark_empty();
        while !s.is_done() {
            s.skip();
        }
        s
    }

    #[test]
    fn a_finished_walk_is_saved_per_character() {
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), Some(96), 1_000_000);
        let other = CharacterId::new("Other", "Monk").unwrap();
        store.apply(&walk(other).result().unwrap(), Some(10), 2_000_000);
        assert_eq!(store.characters.len(), 2);
        assert_eq!(store.active.as_deref(), Some("Other"));
        let g = store.character("Testchar").unwrap();
        assert_eq!(g.level, Some(96));
        assert_eq!(g.slots.len(), 2);
        assert!(
            !g.empty.contains("Weapon 2"),
            "skip keeps the imported item"
        );
        assert!(g.empty.contains("Body Armour"), "explicit empty is kept");
        assert!(!g.empty.contains("Charm 3"));
        assert!(store.activate(Some("Testchar")));
        assert!(!store.activate(Some("Nobody")));
        assert_eq!(store.active_gear().unwrap().name, "Testchar");
    }

    #[test]
    fn recapturing_one_slot_keeps_the_others() {
        let mut store = ProfileStore::default();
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
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        assert!(store.for_log("Testchar", "Witch Hunter").is_some());
        assert!(store.for_log("Testchar", "Mercenary").is_some());
        assert!(store.for_log("Stranger", "Witch Hunter").is_none());
    }

    #[test]
    fn the_store_round_trips_and_a_stale_active_name_is_dropped() {
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), Some(5), 7);
        let back: ProfileStore =
            serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
        assert_eq!(back, store);
        let empty: ProfileStore = serde_json::from_str("{}").unwrap();
        assert!(empty.characters.is_empty());
        let ghost: ProfileStore =
            serde_json::from_str(r#"{"active":"Ghost","characters":[]}"#).unwrap();
        assert_eq!(ghost.sanitized().active, None);
    }

    #[test]
    fn a_record_without_the_newer_fields_still_loads() {
        let old = r#"{"characters":[{"name":"Old","class":"Monk","level":null,
            "slots":{},"updated_at":1}]}"#;
        let store: ProfileStore = serde_json::from_str(old).unwrap();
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
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        store.forget("Testchar");
        assert!(store.characters.is_empty());
        assert_eq!(store.active, None);
    }

    #[test]
    fn rule_the_f2_result_is_saved_with_the_gear_and_old_files_load() {
        // R-INV-013: the F2 result of an equipped item is kept in profiles.json, so its price
        // tag and details come back after a restart; a file without it still loads.
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        let (slot, captured) = {
            let (k, v) = store.characters[0].slots.iter().next().unwrap();
            (k.clone(), v.clone())
        };
        assert!(captured.result.is_none(), "a capture press never prices");
        let saved = SavedResult {
            at: 42,
            quote: Some(SavedQuote {
                source: "trade".into(),
                source_url: None,
                league: "Standard".into(),
                value: 12.5,
                unit: "Exalted Orb".into(),
                low: Some(10.0),
                high: Some(20.0),
                volume: Some(7),
                skipped_mods: (0..50)
                    .map(|i| format!("mod {i} {}", "x".repeat(400)))
                    .collect(),
                icon: None,
                fetched_at: Some(40),
                ninja_unreachable: false,
                ninja_pair: None,
            }),
            no_price: None,
        };
        assert!(store.set_result_of("Testchar", &slot, &captured.item, saved));
        // Another item in the slot never takes it.
        assert!(!store.set_result_of(
            "Testchar",
            &slot,
            &item("Rings", "Other"),
            SavedResult {
                at: 1,
                quote: None,
                no_price: Some("no listings".into()),
            }
        ));
        // Saved and loaded again (a restart): the price and the details data are there, trimmed.
        let text = serde_json::to_string(&store).unwrap();
        let back: ProfileStore = serde_json::from_str(&text).unwrap();
        let kept = back.characters[0].slots[&slot].result.clone().unwrap();
        let quote = kept.quote.unwrap();
        assert_eq!((kept.at, quote.value, quote.volume), (42, 12.5, Some(7)));
        assert_eq!(quote.skipped_mods.len(), SAVED_MODS_MAX);
        assert!(quote.skipped_mods[0].chars().count() <= SAVED_TEXT_MAX);
        assert!(text.len() < 20_000, "the file stays small: {}", text.len());
        // An old file without the field loads, with no result.
        let mut value: serde_json::Value = serde_json::to_value(&back).unwrap();
        for c in value["characters"].as_array_mut().unwrap() {
            for (_, s) in c["slots"].as_object_mut().unwrap() {
                s.as_object_mut().unwrap().remove("result");
            }
        }
        let old: ProfileStore = serde_json::from_value(value).unwrap();
        assert!(old.characters[0].slots.values().all(|c| c.result.is_none()));
    }

    #[test]
    fn skipping_leaves_the_slot_as_it_is_and_empty_is_explicit() {
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        // A second walk that only skips changes nothing.
        let mut s = CaptureSession::full(me());
        while !s.is_done() {
            s.skip();
        }
        let before = store.clone();
        let mut after = store.clone();
        after.apply(&s.result().unwrap(), None, 2);
        assert_eq!(after.characters[0].slots, before.characters[0].slots);
        assert_eq!(after.characters[0].empty, before.characters[0].empty);
        let v = s.view();
        assert!(v.steps.iter().all(|x| x.state == StepState::Skipped));
        // Capturing a slot that was marked empty clears the mark; restore drops both.
        let mut one = CaptureSession::single(me(), "Body Armour");
        one.offer(item("Body Armours", "Coat"));
        store.apply(&one.result().unwrap(), None, 3);
        assert!(
            !store
                .character("Testchar")
                .unwrap()
                .empty
                .contains("Body Armour")
        );
        store.restore("Testchar", "Body Armour");
        store.restore("Testchar", "Helmet");
        let g = store.character("Testchar").unwrap();
        assert!(!g.slots.contains_key("Body Armour") && !g.slots.contains_key("Helmet"));
        assert!(g.slots.contains_key("Weapon 1"));
    }

    #[test]
    fn idle_captures_expire() {
        assert!(!idle_expired(1000, 1000 + IDLE_SECS - 1));
        assert!(idle_expired(1000, 1000 + IDLE_SECS));
        assert!(!idle_expired(2000, 1000));
    }

    #[test]
    fn a_press_is_dropped_when_the_session_changed_meanwhile() {
        let mut current = Some(CaptureSession::full(me()));
        let before = current.clone();
        let mut working = before.clone();
        working.as_mut().unwrap().offer(item("Crossbows", "A"));
        // The player clicked Skip while the press waited for the clipboard.
        current.as_mut().unwrap().skip();
        let skipped = current.clone();
        assert!(!commit_press(&mut current, &before, working.clone()));
        assert_eq!(current, skipped);
        let mut untouched = before.clone();
        assert!(commit_press(&mut untouched, &before, working.clone()));
        assert_eq!(untouched, working);
    }

    #[test]
    fn corrupt_files_are_cleaned_when_loaded() {
        let text = r#"{"active":"Good","characters":[
            {"name":"Good","class":"Monk","level":5,"slots":{},"empty":["Helmet","Bogus Slot"],"updated_at":5},
            {"name":"Bad<name>","class":"Monk","level":5,"slots":{},"updated_at":9},
            {"name":"Good","class":"Witch","slots":{},"updated_at":1},
            {"name":"Noclass","class":"","slots":{},"updated_at":1}]}"#;
        let store: ProfileStore = serde_json::from_str(text).unwrap();
        let store = store.sanitized();
        assert_eq!(store.characters.len(), 1);
        assert_eq!(store.characters[0].empty.len(), 1);
        assert_eq!(store.active.as_deref(), Some("Good"));
    }

    #[test]
    fn too_many_records_drop_the_oldest_first() {
        let mut store = ProfileStore::default();
        for i in 0..(MAX_CHARACTERS as u64 + 5) {
            let id = CharacterId::new(&format!("Char{i}"), "Monk").unwrap();
            let mut s = CaptureSession::single(id, "Helmet");
            s.offer(item("Helmets", "H"));
            store.apply(&s.result().unwrap(), None, 100 + i);
        }
        assert_eq!(store.characters.len(), MAX_CHARACTERS);
        assert!(store.character("Char0").is_none());
        assert!(store.character("Char4").is_none());
        assert!(store.character("Char5").is_some());
        assert!(store.for_log("Char0", "Monk").is_none());
        let shuffled = ProfileStore {
            characters: store
                .characters
                .iter()
                .rev()
                .cloned()
                .chain(store.characters.iter().cloned().map(|mut c| {
                    c.name.push('x');
                    c.updated_at = 1;
                    c
                }))
                .collect(),
            ..ProfileStore::default()
        };
        let clean = shuffled.sanitized();
        assert_eq!(clean.characters.len(), MAX_CHARACTERS);
        assert!(clean.characters.iter().all(|c| !c.name.ends_with('x')));
    }

    #[test]
    fn using_an_item_writes_the_active_character_and_slot_without_reading() {
        let reads = Cell::new(0);
        let mut store = ProfileStore::default();
        let other = CharacterId::new("Other", "Monk").unwrap();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        store.apply(&walk(other).result().unwrap(), None, 2);
        assert!(store.activate(Some("Testchar")));
        // One F2 press: exactly one read. Using the item afterwards reads nothing more.
        let mut none = None;
        let routed = route_press(
            none.as_mut(),
            PressPlace::Unknown,
            || {
                reads.set(reads.get() + 1);
                Ok::<_, ()>(item("Rings", "Doom Loop"))
            },
            |_| false,
        );
        let Routed::Hub(Ok(ring)) = routed else {
            panic!("hub")
        };
        store.use_item("Ring 2", ring.clone(), 50).unwrap();
        assert_eq!(reads.get(), 1);
        let mine = store.character("Testchar").unwrap();
        assert!(mine.slots.contains_key("Ring 2") && !mine.slots.contains_key("Ring 1"));
        assert_eq!(mine.slots["Ring 2"].captured_at, 50);
        assert!(
            !store
                .character("Other")
                .unwrap()
                .slots
                .contains_key("Ring 2")
        );
        // The class must fit the slot; without a character there is nowhere to write.
        assert_eq!(
            store.use_item("Helmet", ring.clone(), 51),
            Err(UseError::Misfit)
        );
        assert_eq!(
            ProfileStore::default().use_item("Ring 1", ring.clone(), 1),
            Err(UseError::NoCharacter)
        );
        // With no capture at all, naming the character creates its record.
        let mut fresh = ProfileStore::default();
        fresh.use_item_for(&me(), "Ring 1", ring, 9).unwrap();
        assert_eq!(fresh.active.as_deref(), Some("Testchar"));
        assert!(
            fresh
                .character("Testchar")
                .unwrap()
                .slots
                .contains_key("Ring 1")
        );
    }

    #[test]
    fn a_build_target_overrides_one_slot_and_restores() {
        let mut t = BuildTargets::default();
        assert_eq!(t.set("Helmet", item("Boots", "B")), Err(UseError::Misfit));
        t.set("Helmet", item("Helmets", "H")).unwrap();
        t.set("Ring 1", item("Rings", "R")).unwrap();
        let slots: Vec<_> = t.as_items().into_iter().map(|(s, _)| s).collect();
        assert_eq!(slots, ["Helmet", "Ring 1"]);
        let back: BuildTargets = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back, t);
        assert!(t.restore("Helmet"));
        assert!(!t.restore("Helmet"));
        assert_eq!(t.as_items().len(), 1);
        let junk: BuildTargets = serde_json::from_str(r#"{"items":{}}"#).unwrap();
        assert!(junk.sanitized().items.is_empty());
    }

    #[test]
    fn an_empty_press_outside_the_game_asks_to_click_the_game() {
        assert_eq!(why_empty(true, false), EmptyCause::GameNotInFront);
        assert_eq!(why_empty(true, true), EmptyCause::NoItem);
        // Copy off: the player copies by hand, so the foreground window tells nothing.
        assert_eq!(why_empty(false, false), EmptyCause::NoItem);
    }

    #[test]
    fn a_press_never_reuses_an_older_clipboard_item() {
        // "Copy the item for me" on: only this press's own copy is read.
        assert_eq!(press_text(true, true, true), Ok(()));
        // The copy changed nothing (an empty slot, ignored, timed out): nothing is there, so
        // the item copied before is neither priced, saved as gear nor drawn at the cursor.
        assert_eq!(press_text(true, false, true), Err(EmptyCause::NoItem));
        // The game was not in front: no copy was sent.
        assert_eq!(
            press_text(true, false, false),
            Err(EmptyCause::GameNotInFront)
        );
        // The two-key flow: the player's own Ctrl+C made the text.
        assert_eq!(press_text(false, false, true), Ok(()));
        assert_eq!(press_text(false, false, false), Ok(()));
    }

    #[test]
    fn a_capture_without_its_panel_does_not_take_the_key() {
        assert!(panel_alive(100, 100));
        assert!(panel_alive(100, 100 + ALIVE_SECS));
        assert!(!panel_alive(100, 100 + ALIVE_SECS + 1));
    }

    #[test]
    fn run_prices_are_kept_per_slot_and_item() {
        let price = |v: f64| crate::Price {
            origin: crate::PriceOrigin::Trade,
            league: Some("Standard".into()),
            value: v,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            base_value: Some(v),
            listings: None,
            url: None,
        };
        let mut store = ProfileStore::default();
        store
            .use_item_for(&me(), "Ring 1", item("Rings", "Storm Loop"), 1)
            .unwrap();
        store
            .use_item_for(&me(), "Helmet", item("Helmets", "Corpse Visor"), 1)
            .unwrap();
        let rare = item_parser::Rarity::Rare;
        let run = vec![
            (
                "Ring 1".to_string(),
                "Storm Loop".to_string(),
                rare,
                price(10.0),
            ),
            (
                "Helmet".to_string(),
                "Corpse Visor".to_string(),
                rare,
                price(20.0),
            ),
            // An item the run priced that is no longer there: ignored.
            (
                "Boots".to_string(),
                "Old Boots".to_string(),
                rare,
                price(99.0),
            ),
        ];
        assert_eq!(store.set_run_prices("Testchar", &run, false), 2);
        // One "Use as my current item" on the ring: only the ring loses the run's price.
        store
            .use_item_for(&me(), "Ring 1", item("Rings", "Grim Coil"), 2)
            .unwrap();
        let gear = store.character("Testchar").unwrap();
        assert_eq!(gear.slots["Ring 1"].price, None);
        assert_eq!(gear.slots["Helmet"].price, Some(price(20.0)));
        // The old run again: it priced another ring, so the new one takes nothing.
        assert_eq!(store.set_run_prices("Testchar", &run, false), 1);
        let gear = store.character("Testchar").unwrap();
        assert_eq!(gear.slots["Ring 1"].price, None);
    }

    #[test]
    fn the_same_item_captured_again_keeps_its_price_and_old_runs_fill_only_gaps() {
        let price = |v: f64| crate::Price {
            origin: crate::PriceOrigin::Trade,
            league: Some("Standard".into()),
            value: v,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            base_value: Some(v),
            listings: None,
            url: None,
        };
        let mut store = ProfileStore::default();
        store
            .use_item_for(&me(), "Helmet", item("Helmets", "Corpse Visor"), 1)
            .unwrap();
        store
            .use_item_for(&me(), "Ring 1", item("Rings", "Storm Loop"), 1)
            .unwrap();
        let rare = item_parser::Rarity::Rare;
        let run = |v: f64| {
            vec![
                (
                    "Helmet".to_string(),
                    "Corpse Visor".to_string(),
                    rare,
                    price(v),
                ),
                (
                    "Ring 1".to_string(),
                    "Storm Loop".to_string(),
                    rare,
                    price(v),
                ),
            ]
        };
        assert_eq!(store.set_run_prices("Testchar", &run(20.0), false), 2);
        // Captured again, the same helmet: its price stays; a new ring starts without.
        store
            .use_item_for(&me(), "Helmet", item("Helmets", "Corpse Visor"), 5)
            .unwrap();
        store
            .use_item_for(&me(), "Ring 1", item("Rings", "Grim Coil"), 5)
            .unwrap();
        let gear = store.character("Testchar").unwrap();
        assert_eq!(gear.slots["Helmet"].price, Some(price(20.0)));
        assert_eq!(gear.slots["Ring 1"].price, None);
        // A run saved before (another value) fills only the slots without a price.
        let mut old = run(7.0);
        old[1].1 = "Grim Coil".into();
        assert_eq!(store.set_run_prices("Testchar", &old, true), 1);
        let gear = store.character("Testchar").unwrap();
        assert_eq!(gear.slots["Helmet"].price, Some(price(20.0)));
        assert_eq!(gear.slots["Ring 1"].price, Some(price(7.0)));
        // Another character's run never lands here.
        assert_eq!(store.set_run_prices("Someone", &run(1.0), false), 0);
    }

    #[test]
    fn a_capture_press_stores_only_an_item_on_the_slot_it_waits_for() {
        let mut s = CaptureSession::full(me());
        let read = || Ok::<_, ()>(item("Crossbows", "A"));
        // On the bag: not stored, the walk waits on the same slot.
        let routed = route_press(Some(&mut s), PressPlace::Bag, read, |_| false);
        assert_eq!(
            routed,
            Routed::Capture(Offer::NotEquipped {
                slot: "Weapon 1".into(),
                uncalibrated: false
            })
        );
        // On another slot, or off the inventory: the same.
        let helmet = PressPlace::Equipped {
            slot: EquipSlot::Helmet,
        };
        for at in [helmet, PressPlace::Elsewhere] {
            let routed = route_press(Some(&mut s), at, read, |_| false);
            assert!(matches!(
                routed,
                Routed::Capture(Offer::NotEquipped {
                    uncalibrated: false,
                    ..
                })
            ));
        }
        // No calibration (or the game not in front): not stored, and said so.
        let routed = route_press(Some(&mut s), PressPlace::Unknown, read, |_| false);
        assert!(matches!(
            routed,
            Routed::Capture(Offer::NotEquipped {
                uncalibrated: true,
                ..
            })
        ));
        assert_eq!(s.current(), Some("Weapon 1"));
        assert!(s.partial_result().captured.is_empty());
        // On its slot: stored.
        let routed = route_press(Some(&mut s), WEAPON1, read, |_| false);
        assert!(matches!(routed, Routed::Capture(Offer::Stored { .. })));
    }

    #[test]
    fn a_swap_slot_takes_a_press_on_its_weapon() {
        assert_eq!(equipped_in(WEAPON1, "Weapon 1 Swap"), Ok(()));
        assert_eq!(
            equipped_in(WEAPON1, "Weapon 2"),
            Err(NotEquipped::Elsewhere)
        );
        assert_eq!(
            equipped_in(PressPlace::Unknown, "Weapon 1"),
            Err(NotEquipped::Unknown)
        );
    }

    #[test]
    fn a_press_on_an_equipment_slot_saves_to_the_active_character() {
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        let ring = item("Rings", "Doom Loop");
        let at = PressPlace::Equipped {
            slot: EquipSlot::Ring2,
        };
        assert_eq!(
            store.save_pressed(at, &ring, 9),
            Ok(("Testchar".to_string(), "Ring 2"))
        );
        let gear = store.active_gear().unwrap();
        assert_eq!(gear.slots["Ring 2"].item, ring);
        assert_eq!(gear.slots["Ring 2"].captured_at, 9);
        // Its price arrives later and goes on that item only.
        let price = crate::Price {
            origin: crate::PriceOrigin::Trade,
            league: Some("Standard".into()),
            value: 12.0,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            base_value: Some(12.0),
            listings: None,
            url: None,
        };
        assert!(store.set_price_of("Testchar", "Ring 2", &ring, price.clone()));
        assert_eq!(
            store.active_gear().unwrap().slots["Ring 2"].price,
            Some(price.clone())
        );
        let other = item("Rings", "Grim Coil");
        assert!(!store.set_price_of("Testchar", "Ring 2", &other, price));
    }

    #[test]
    fn a_bag_press_or_an_unknown_place_never_saves() {
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        let before = store.clone();
        let ring = item("Rings", "Doom Loop");
        for at in [PressPlace::Bag, PressPlace::Elsewhere, PressPlace::Unknown] {
            assert_eq!(store.save_pressed(at, &ring, 9), Err(SaveSkip::NotEquipped));
        }
        assert_eq!(store, before);
    }

    #[test]
    fn an_equipped_press_without_an_active_character_saves_nothing() {
        let mut store = ProfileStore::default();
        let at = PressPlace::Equipped {
            slot: EquipSlot::Helmet,
        };
        assert_eq!(
            store.save_pressed(at, &item("Helmets", "Visor"), 9),
            Err(SaveSkip::NoCharacter)
        );
        assert!(store.characters.is_empty());
        // A misfit (a ring pressed on the helmet's place) is not saved either.
        store.apply(&walk(me()).result().unwrap(), None, 1);
        let before = store.clone();
        assert_eq!(
            store.save_pressed(at, &item("Rings", "Doom Loop"), 9),
            Err(SaveSkip::Misfit)
        );
        assert_eq!(store, before);
    }

    #[test]
    fn an_equipped_press_while_the_log_is_unsure_saves_to_the_last_active_character() {
        // Two characters, Testchar played last; a new login not yet proven leaves none active.
        let mut store = ProfileStore::default();
        store.apply(
            &walk(CharacterId::new("Other", "Monk").unwrap())
                .result()
                .unwrap(),
            None,
            1,
        );
        store.apply(&walk(me()).result().unwrap(), None, 2);
        assert!(store.follow_log(
            LogSeen::Unsure {
                login_at: Some("2026/12/13 21:12:24")
            },
            3
        ));
        assert_eq!(store.active, None);
        let at = PressPlace::Equipped {
            slot: EquipSlot::Helmet,
        };
        let visor = item("Helmets", "Visor");
        assert_eq!(
            store.save_pressed(at, &visor, 9),
            Ok(("Testchar".to_string(), "Helmet"))
        );
        assert_eq!(
            store.character("Testchar").unwrap().slots["Helmet"].item,
            visor
        );
        // The doubt stands: saving does not make anyone active.
        assert_eq!(store.active, None);
        // Kept across a write and a read of profiles.json.
        let text = serde_json::to_string(&store).unwrap();
        let back: ProfileStore = serde_json::from_str::<ProfileStore>(&text)
            .unwrap()
            .sanitized();
        assert_eq!(back.last_active.as_deref(), Some("Testchar"));
    }

    #[test]
    fn a_waiting_press_keeps_its_price_and_goes_once_or_never_when_stale() {
        let helmet = PressPlace::Equipped {
            slot: EquipSlot::Helmet,
        };
        let boots = PressPlace::Equipped {
            slot: EquipSlot::Boots,
        };
        let press = |check_id, at, pressed_at| WaitingPress {
            check_id,
            at,
            item: item("Helmets", "Visor"),
            price: None,
            pressed_at,
        };
        let price = crate::Price {
            origin: crate::PriceOrigin::Trade,
            league: Some("Standard".into()),
            value: 3.0,
            unit: "Exalted Orb".into(),
            low: None,
            high: None,
            base_value: Some(3.0),
            listings: None,
            url: None,
        };
        let mut w = Waiting::default();
        w.push(press(1, helmet, 100));
        w.push(press(2, boots, 100));
        // The helmet pressed again: only the newer one waits.
        w.push(press(3, helmet, 110));
        // Its price arrives before the pick, under the id it was shown again with.
        w.repoint(3, 30);
        assert!(w.set_price(30, price.clone()));
        assert!(!w.set_price(3, price.clone()));
        // The boots were saved by a newer press meanwhile (someone became active).
        w.saved(boots);
        let taken = w.take_fresh(200);
        assert_eq!(taken.len(), 1);
        assert_eq!(
            (taken[0].check_id, taken[0].price.clone()),
            (30, Some(price))
        );
        assert!(w.is_empty(), "taken once");
        // A press older than the wait is dropped, never saved on a later pick.
        w.push(press(4, helmet, 100));
        assert!(w.take_fresh(100 + WAIT_FOR + 1).is_empty());
        assert!(w.is_empty());
    }

    #[test]
    fn an_equipped_press_saves_to_the_only_profile_and_asks_only_when_ambiguous() {
        let at = PressPlace::Equipped {
            slot: EquipSlot::Helmet,
        };
        // A file from before `last_active`: one profile, none active.
        let mut one: ProfileStore = serde_json::from_str(
            r#"{"version":1,"active":null,"characters":[{"name":"Testchar","class":"Witch Hunter","slots":{},"empty":[],"updated_at":1}]}"#,
        )
        .unwrap();
        one = one.sanitized();
        assert_eq!(
            one.save_pressed(at, &item("Helmets", "Visor"), 9),
            Ok(("Testchar".to_string(), "Helmet"))
        );
        // Two profiles, none ever active: truly ambiguous, nothing saved (the question asks).
        let mut two: ProfileStore = serde_json::from_str(
            r#"{"version":1,"characters":[{"name":"Testchar","class":"Witch Hunter","slots":{},"empty":[],"updated_at":1},{"name":"Other","class":"Monk","slots":{},"empty":[],"updated_at":2}]}"#,
        )
        .unwrap();
        two = two.sanitized();
        assert_eq!(
            two.save_pressed(at, &item("Helmets", "Visor"), 9),
            Err(SaveSkip::NoCharacter)
        );
        // Forgetting the last active one drops it as a target.
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        store.apply(
            &walk(CharacterId::new("Other", "Monk").unwrap())
                .result()
                .unwrap(),
            None,
            2,
        );
        store.forget("Other");
        store.activate(None);
        assert_eq!(store.last_active, None);
        assert_eq!(
            store.save_target().map(|p| p.name.as_str()),
            Some("Testchar")
        );
    }

    /// RULES.md R-INV-010: the domain half of "F2 on an equipped item adds it". The 1.0.2
    /// regression is not reproduced here (this passes); its pending test is in
    /// `scripts/rules-pending.test.mjs`.
    #[test]
    fn rule_f2_on_an_equipped_item_adds_it_to_the_equipped_items() {
        let mut store = ProfileStore::default();
        store.apply(&walk(me()).result().unwrap(), None, 1);
        for (slot, class, base) in [
            (EquipSlot::Helmet, "Helmets", "Visor"),
            (EquipSlot::Ring1, "Rings", "Doom Loop"),
            (EquipSlot::Boots, "Boots", "Stride"),
        ] {
            let item = item(class, base);
            let at = PressPlace::Equipped { slot };
            let (name, saved) = store
                .save_pressed(at, &item, 9)
                .expect("an equipped press saves");
            assert_eq!(name, "Testchar");
            assert_eq!(
                store.active_gear().unwrap().slots[saved].item,
                item,
                "{slot:?}"
            );
        }
    }
}
