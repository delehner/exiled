//! Which character is the player's own, from the log alone (changes `character-from-log`
//! and `character-profiles`).
//!
//! The log never says which character was picked on the character select screen, and it
//! writes the level-ups of party members with the same wording as the player's own. So the
//! character is worked out from the lines of the current login only (everything resets on
//! [`Event::CharacterSelect`] and [`Event::ClientOpened`], which leave the app in the
//! neutral "which character?" state, [`Identity::unsure`]):
//!
//! 1. A level-up of a character the player already has in this league (the `roster`, the
//!    app's profiles) is the player's own when its class fits (same base class: a Monk can
//!    become an Invoker), and it switches to it at once, even when another one was proven
//!    in this login (a known name is the player's: names are unique on the realm).
//! 2. A level-up of any other name is never taken on trust: a party member may already have
//!    been in the town at the login (no `has joined the area` line) or level up in another
//!    area. The overlay asks once ("Is X you?"); until the answer the name is only held in
//!    memory, never saved, and never changes what counts as the player's. A "no" is kept
//!    (as a one-way tag, in memory) until the next login.
//! 3. Players seen joining or leaving the area are someone else: their level-ups are not
//!    asked about.
//! 4. Once the player's own character is proven, a level-up of another UNKNOWN name in the
//!    same login is a party member.
//! 5. Right after a login, the first zone entered is matched against the zone each known
//!    character was last seen in (change `auto-reconfirm-character`). When the character
//!    played before the login is the ONLY match, it is re-confirmed ([`Source::Zone`]): a
//!    provisional proof that a known character's level-up or death overrides, and under
//!    which an unknown name's level-up is still asked about. Otherwise (no previous
//!    character, another zone, several characters last seen there, a fresh start) nobody
//!    is active, the match is only a [`suggestion`](Identity::suggestion) for the picker,
//!    and the app asks in game ([`Identity::asking`]).
//! 6. A death line (`<name> has been slain.`) of a known character names it too.
//! 7. The login's first area at area level 1 is the first zone of a new character: a
//!    [`Hint::FreshStart`] for the picker.
//!
//! So every character shown here is one the player already has or confirmed: the app may
//! save it (its record) without ever saving another player's name.
//!
//! Privacy: other players' names are never kept. `OtherPlayer` lines only carry a tag
//! ([`player_tag`]), and a party member's level-up only leaves its tag behind. The one
//! name held that may not be the player's is the pending question's, in memory, until
//! the player answers or logs out.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::parse::Event;
use crate::watch::Progress;

/// One-way tag of a player name (FNV-1a over the lower-cased name), so "this player was
/// seen" can be remembered without keeping the name. In memory only.
pub fn player_tag(name: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for c in name.chars().flat_map(char::to_lowercase) {
        let mut buf = [0u8; 4];
        for b in c.encode_utf8(&mut buf).bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// A character of the player's that the app already knows (its saved record).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownCharacter {
    pub name: String,
    pub class: String,
    pub level: Option<u32>,
    /// The zone the character was last seen in, and its area level.
    pub last_area: Option<String>,
    pub last_area_level: Option<u32>,
}

/// How the current character was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A level-up line of this login, of a character the player already has (or of the one
    /// already proven in this login).
    LevelUp,
    /// A death line of a known character.
    Death,
    /// The player picked or typed it in the overlay.
    Picked,
    /// The player answered "yes" to "Is X you?".
    Confirmed,
    /// The login's first zone was the last zone of the character played before the login,
    /// and of no other known one (change `auto-reconfirm-character`). Provisional: another
    /// known character's level-up or death switches, and an unknown name is asked about.
    Zone,
}

impl Source {
    /// A pick or a zone match: not a line of the log naming the character, so an unknown
    /// name's level-up is still asked about instead of taken for a party member's.
    fn weak(self) -> bool {
        matches!(self, Source::Picked | Source::Zone)
    }
}

/// The player's own character, as far as this login tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnCharacter {
    pub name: String,
    pub class: String,
    pub level: Option<u32>,
    pub source: Source,
}

/// A level-up that may be the player's or a party member's: the overlay asks once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Candidate {
    pub name: String,
    pub class: String,
    pub level: u32,
}

/// What a line meant for the player's own character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// About the player's own character.
    Own,
    /// About another player (a party member's level-up or death).
    Other,
    /// Maybe the player's: waits for the player's answer.
    Unsure,
    /// Not a line about a character.
    Neutral,
}

/// A hint for the picker about who logged in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hint {
    /// The login's first area is at area level 1: the first zone of a new character.
    FreshStart,
}

/// Most level-ups held while the player has not answered "Is X you?".
pub const HELD_MAX: usize = 16;

/// The detection state of the current login.
#[derive(Debug, Clone, Default)]
pub struct Identity {
    own: Option<OwnCharacter>,
    confirm: Option<Candidate>,
    /// The pending candidate's level-ups (class, level; no name), oldest first, at most
    /// [`HELD_MAX`]: replayed on a "yes", dropped on a "no", another candidate or a login.
    held: Vec<(String, u32)>,
    /// Tags of other players seen in this login.
    others: BTreeSet<u64>,
    /// Tags the player said are not theirs.
    rejected: BTreeSet<u64>,
    /// A login was seen and no zone entered since.
    just_logged_in: bool,
    /// The area level of the instance being entered (`Generating level N area`).
    area_level: Option<u32>,
    /// A login (or client start) was seen: until a character is proven or picked, nobody
    /// is known to be playing.
    logged_in: bool,
    /// The known character the login's first zone points at (picker suggestion only).
    suggestion: Option<String>,
    hint: Option<Hint>,
    /// The character proven or picked before the last login (the zone re-confirmation, and
    /// the suggestion's tie).
    previous: Option<String>,
    /// The login's first zone recognized nobody: the app asks in game which character plays
    /// (until a proof, a pick, a "nobody" or the next login).
    asking: bool,
}

impl Identity {
    /// A fresh detection that knows `previous` as the character played before (the active
    /// profile when the log watcher starts), for the zone re-confirmation of the first login
    /// it reads.
    pub fn with_previous(previous: Option<String>) -> Self {
        Identity {
            previous,
            ..Identity::default()
        }
    }

    /// The login's first zone recognized nobody and nobody was proven or picked since: the
    /// app asks in game (change `auto-reconfirm-character`).
    pub fn asking(&self) -> bool {
        self.asking && self.own.is_none()
    }

    pub fn current(&self) -> Option<&OwnCharacter> {
        self.own.as_ref()
    }

    pub fn pending(&self) -> Option<&Candidate> {
        self.confirm.as_ref()
    }

    /// The log showed a login (or the client starting) and no character was proven or
    /// picked since: the app must not show anyone's data as the current character's.
    pub fn unsure(&self) -> bool {
        self.logged_in && self.own.is_none()
    }

    /// The known character the login's first zone points at: shown first in the picker,
    /// never made active on its own.
    pub fn suggestion(&self) -> Option<&str> {
        self.suggestion.as_deref()
    }

    pub fn hint(&self) -> Option<Hint> {
        self.hint
    }

    /// Takes one event, in log order. `roster`: the player's known characters.
    pub fn observe(&mut self, event: &Event, roster: &[KnownCharacter]) -> Verdict {
        match event {
            Event::CharacterSelect | Event::ClientOpened => {
                let previous = self
                    .own
                    .as_ref()
                    .map(|o| o.name.clone())
                    .or_else(|| self.previous.take());
                *self = Identity {
                    just_logged_in: true,
                    logged_in: true,
                    previous,
                    ..Identity::default()
                };
                Verdict::Neutral
            }
            Event::OtherPlayer { tag } => {
                let mine = self
                    .own
                    .as_ref()
                    .is_some_and(|o| player_tag(&o.name) == *tag);
                if !mine {
                    self.others.insert(*tag);
                    if self
                        .confirm
                        .as_ref()
                        .is_some_and(|c| player_tag(&c.name) == *tag)
                    {
                        // The one we were about to ask about is in the area: not the player.
                        self.confirm = None;
                        self.held.clear();
                    }
                }
                Verdict::Neutral
            }
            Event::AreaGenerated { area_level, .. } => {
                if self.just_logged_in && self.area_level.is_none() && *area_level == 1 {
                    self.hint = Some(Hint::FreshStart);
                }
                self.area_level = Some(*area_level);
                Verdict::Neutral
            }
            Event::ZoneEntered { area } => {
                // Only a real instance (its `Generating level` line came first): loading
                // screens and placeholders do not count as the login's first zone.
                if self.just_logged_in && self.area_level.is_some() {
                    self.just_logged_in = false;
                    if self.own.is_none() {
                        match self.recognize(area, roster) {
                            Some(known) => {
                                self.own = Some(OwnCharacter {
                                    name: known.name.clone(),
                                    class: known.class.clone(),
                                    level: known.level,
                                    source: Source::Zone,
                                });
                                self.suggestion = None;
                                self.asking = false;
                            }
                            None => {
                                self.suggestion = self.suggest_from_zone(area, roster);
                                self.asking = true;
                            }
                        }
                    }
                }
                Verdict::Neutral
            }
            Event::LevelUp {
                character,
                class,
                level,
            } => self.level_up(character, class, *level, roster),
            Event::Death { character } => self.death(character, roster),
            Event::PassiveAllocated { .. }
            | Event::PassiveUnallocated { .. }
            | Event::NpcLine { .. }
            | Event::SystemLine { .. } => Verdict::Neutral,
        }
    }

    /// The player's answer to "Is X you?". On a "yes", the candidate's level-ups held while
    /// waiting come back (in log order, as level-up events of the confirmed character) for
    /// the app to pass on as if they had just been read; on a "no" they are dropped.
    pub fn answer(&mut self, yes: bool) -> Vec<Event> {
        let held = std::mem::take(&mut self.held);
        let Some(c) = self.confirm.take() else {
            return Vec::new();
        };
        if yes {
            self.others.remove(&player_tag(&c.name));
            let replay = held
                .into_iter()
                .map(|(class, level)| Event::LevelUp {
                    character: c.name.clone(),
                    class,
                    level,
                })
                .collect();
            self.own = Some(OwnCharacter {
                name: c.name,
                class: c.class,
                level: Some(c.level),
                source: Source::Confirmed,
            });
            self.suggestion = None;
            self.asking = false;
            replay
        } else {
            let tag = player_tag(&c.name);
            self.rejected.insert(tag);
            self.others.insert(tag);
            Vec::new()
        }
    }

    /// The player picked (or typed) the character in the overlay.
    pub fn pick(&mut self, name: &str, class: &str, level: Option<u32>) {
        self.others.remove(&player_tag(name));
        self.confirm = None;
        self.held.clear();
        self.just_logged_in = false;
        self.suggestion = None;
        self.asking = false;
        self.own = Some(OwnCharacter {
            name: name.to_owned(),
            class: class.to_owned(),
            level,
            source: Source::Picked,
        });
    }

    /// The player chose "no character" (or the neutral state) by hand: nobody is playing
    /// as far as the app knows, until the next pick or proof.
    pub fn clear(&mut self) {
        if let Some(own) = self.own.take() {
            self.previous = Some(own.name);
        }
        self.logged_in = true;
        self.asking = false;
        // Chosen before the login's first zone: that zone re-confirms nobody.
        self.just_logged_in = false;
    }

    /// `progress` with the character, class and level of this login's own character (or
    /// none), and the pending question. What the overlay's status line shows.
    pub fn apply_to(&self, progress: &mut Progress) {
        progress.character = self.own.as_ref().map(|o| o.name.clone());
        progress.class = self.own.as_ref().map(|o| o.class.clone());
        progress.level = self.own.as_ref().and_then(|o| o.level);
        progress.source = self.own.as_ref().map(|o| o.source);
        progress.confirm = self.confirm.clone();
        progress.unsure = self.unsure();
        progress.suggestion = self.suggestion.clone().filter(|_| self.own.is_none());
        progress.hint = self.hint.filter(|_| self.own.is_none());
        progress.ask = self.asking();
    }

    /// The character played before the login, when the login's first zone (`area`, at the
    /// area level read just before) is its last zone and no other known character's: the
    /// zone re-confirmation. `None` with no previous character, on a fresh start (area
    /// level 1: a new character), or when the zone matches nobody, someone else or several.
    fn recognize<'r>(
        &self,
        area: &str,
        roster: &'r [KnownCharacter],
    ) -> Option<&'r KnownCharacter> {
        if self.hint == Some(Hint::FreshStart) {
            return None;
        }
        let previous = self.previous.as_deref()?;
        match self.matching(area, roster).as_slice() {
            [one] if one.name == previous => Some(one),
            _ => None,
        }
    }

    /// The known characters last seen in `area`, at the area level read now when both are
    /// known. A record without the area level (older) needs an area level its character
    /// could be in (at most 10 above its level).
    fn matching<'r>(&self, area: &str, roster: &'r [KnownCharacter]) -> Vec<&'r KnownCharacter> {
        let level = self.area_level;
        roster
            .iter()
            .filter(|k| {
                k.last_area.as_deref() == Some(area)
                    && match (k.last_area_level, level) {
                        (Some(last), Some(now)) => last == now,
                        (None, Some(now)) => k.level.is_none_or(|l| now <= l.saturating_add(10)),
                        _ => true,
                    }
            })
            .collect()
    }

    /// The known character whose last zone (and its area level) is the login's first one:
    /// the only match, or the character played before the login among several.
    fn suggest_from_zone(&self, area: &str, roster: &[KnownCharacter]) -> Option<String> {
        match self.matching(area, roster).as_slice() {
            [one] => Some(one.name.clone()),
            many => many
                .iter()
                .find(|k| Some(&k.name) == self.previous.as_ref())
                .map(|k| k.name.clone()),
        }
    }

    fn level_up(
        &mut self,
        name: &str,
        class: &str,
        level: u32,
        roster: &[KnownCharacter],
    ) -> Verdict {
        let tag = player_tag(name);
        let set_own = |this: &mut Self, source| {
            this.own = Some(OwnCharacter {
                name: name.to_owned(),
                class: class.to_owned(),
                level: Some(level),
                source,
            });
            this.confirm = None;
            this.held.clear();
            this.others.remove(&tag);
            this.suggestion = None;
            this.asking = false;
            Verdict::Own
        };
        if let Some(own) = &mut self.own
            && own.name == name
        {
            own.class = class.to_owned();
            own.level = Some(level);
            if own.source.weak() {
                own.source = Source::LevelUp;
            }
            return Verdict::Own;
        }
        // A known name of a known base class: the player's own, switched to at once (names
        // are unique on the realm, so no party member has it). An unknown class (a class
        // newer than this build) proves nothing, so it is asked like an unknown name.
        if !self.rejected.contains(&tag)
            && let Some(known) = roster.iter().find(|k| k.name == name)
            && surely_same_base_class(&known.class, class)
        {
            return set_own(self, Source::LevelUp);
        }
        if self.own.as_ref().is_some_and(|o| !o.source.weak()) {
            // Proven in this login: another unknown name is someone else.
            self.others.insert(tag);
            return Verdict::Other;
        }
        if self.rejected.contains(&tag) || self.others.contains(&tag) {
            return Verdict::Other;
        }
        // An unknown name: no proof it is the player's. Ask; the latest one waits, with its
        // level-ups held for a "yes".
        if self.confirm.as_ref().is_none_or(|c| c.name != name) {
            self.held.clear();
        }
        if self.held.len() == HELD_MAX {
            self.held.remove(0);
        }
        self.held.push((class.to_owned(), level));
        self.confirm = Some(Candidate {
            name: name.to_owned(),
            class: class.to_owned(),
            level,
        });
        Verdict::Unsure
    }

    fn death(&mut self, name: &str, roster: &[KnownCharacter]) -> Verdict {
        if let Some(own) = &mut self.own
            && own.name == name
        {
            if own.source == Source::Zone {
                own.source = Source::Death;
            }
            return Verdict::Own;
        }
        let Some(known) = roster.iter().find(|k| k.name == name) else {
            if self.own.as_ref().is_some_and(|o| !o.source.weak()) {
                self.others.insert(player_tag(name));
                return Verdict::Other;
            }
            return Verdict::Neutral;
        };
        self.own = Some(OwnCharacter {
            name: known.name.clone(),
            class: known.class.clone(),
            level: known.level,
            source: Source::Death,
        });
        self.confirm = None;
        self.held.clear();
        self.suggestion = None;
        self.asking = false;
        Verdict::Own
    }
}

/// The base class of a class or ascendancy as the log writes it; `None` when unknown.
/// Case, hyphens and repeated spaces are ignored ("Master-at-Arms" is "Master at Arms").
pub fn base_class(class: &str) -> Option<&'static str> {
    const TABLE: &[(&str, &[&str])] = &[
        ("Warrior", &["Titan", "Warbringer", "Smith of Kitava"]),
        ("Ranger", &["Deadeye", "Pathfinder"]),
        ("Huntress", &["Amazon", "Ritualist", "Spirit Walker"]),
        (
            "Witch",
            &["Infernalist", "Blood Mage", "Lich", "Abyssal Lich"],
        ),
        (
            "Sorceress",
            &["Stormweaver", "Chronomancer", "Disciple of Varashta"],
        ),
        (
            "Mercenary",
            &[
                "Tactician",
                "Witchhunter",
                "Witch Hunter",
                "Gemling Legionnaire",
            ],
        ),
        ("Monk", &["Invoker", "Acolyte of Chayula", "Martial Artist"]),
        ("Druid", &["Oracle", "Shaman"]),
        // PoE 2 1.0 (2026-12-11).
        ("Duelist", &["Knight", "Master at Arms"]),
        ("Shadow", &["Assassin", "Infiltrator"]),
    ];
    let key = class_key(class);
    TABLE.iter().find_map(|(base, ascendancies)| {
        (class_key(base) == key || ascendancies.iter().any(|a| class_key(a) == key))
            .then_some(*base)
    })
}

/// A class name as compared: lowercase, hyphens as spaces, single spaces.
fn class_key(class: &str) -> String {
    class
        .replace('-', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The class a pick saves (`pick_log_character`): the one given, else the saved record's;
/// a saved character keeps its base class (an ascendancy of it is fine).
pub fn pick_class(saved: Option<&str>, given: Option<&str>) -> Result<String, &'static str> {
    let given = given.map(str::trim).filter(|c| !c.is_empty());
    let class = given.or(saved).ok_or("invalid class")?;
    if let Some(saved) = saved
        && !same_base_class(saved, class)
    {
        return Err("class does not match the saved character");
    }
    Ok(class.to_owned())
}

/// Both classes are known and share their base class (the identity check's proof).
pub fn surely_same_base_class(a: &str, b: &str) -> bool {
    matches!((base_class(a), base_class(b)), (Some(x), Some(y)) if x == y)
}

/// Two classes can be the same character: same base class, or one of them unknown.
pub fn same_base_class(a: &str, b: &str) -> bool {
    match (base_class(a), base_class(b)) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}
