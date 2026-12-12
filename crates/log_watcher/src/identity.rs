//! Which character is the player's own, from the log alone (change `character-from-log`).
//!
//! The log never says which character was picked on the character select screen, and it
//! writes the level-ups of party members with the same wording as the player's own. So the
//! character is worked out from the lines of the current login only (everything resets on
//! [`Event::CharacterSelect`]):
//!
//! 1. A level-up of a character the player already has (the `roster`, kept by the app) is
//!    the player's own, when its class fits (same base class: a Monk can become an Invoker).
//! 2. A level-up of any other name is never taken on trust: a party member may already have
//!    been in the town at the login (no `has joined the area` line) or level up in another
//!    area. The overlay asks once ("Is X you?"); until the answer the name is only held in
//!    memory, never saved, and never changes what counts as the player's. A "no" is kept
//!    (as a one-way tag, in memory) until the next login.
//! 3. Players seen joining or leaving the area are someone else: their level-ups are not
//!    asked about.
//! 4. Once the player's own character is proven (a known name's level-up or death, or the
//!    player's "yes"), a level-up of another name in the same login is a party member: you
//!    cannot change character without a new login.
//! 5. Right after a login, the first zone entered is matched against the zone each known
//!    character was last seen in: a single match is a guess (`Source::LastZone`) shown at
//!    once, which the next level-up confirms or replaces.
//! 6. A death line (`<name> has been slain.`) of a known character names it too.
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
    /// A guess: the login's first zone is the one this character was last seen in.
    LastZone,
    /// The player picked or typed it in the overlay.
    Picked,
    /// The player answered "yes" to "Is X you?".
    Confirmed,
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
}

impl Identity {
    pub fn current(&self) -> Option<&OwnCharacter> {
        self.own.as_ref()
    }

    pub fn pending(&self) -> Option<&Candidate> {
        self.confirm.as_ref()
    }

    /// Takes one event, in log order. `roster`: the player's known characters.
    pub fn observe(&mut self, event: &Event, roster: &[KnownCharacter]) -> Verdict {
        match event {
            Event::CharacterSelect => {
                *self = Identity {
                    just_logged_in: true,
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
                self.area_level = Some(*area_level);
                Verdict::Neutral
            }
            Event::ZoneEntered { area } => {
                // Only a real instance (its `Generating level` line came first): loading
                // screens and placeholders do not count as the login's first zone.
                if self.just_logged_in && self.area_level.is_some() {
                    self.just_logged_in = false;
                    if self.own.is_none() {
                        self.guess_from_zone(area, roster);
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
        self.own = Some(OwnCharacter {
            name: name.to_owned(),
            class: class.to_owned(),
            level,
            source: Source::Picked,
        });
    }

    /// `progress` with the character, class and level of this login's own character (or
    /// none), and the pending question. What the overlay's status line shows.
    pub fn apply_to(&self, progress: &mut Progress) {
        progress.character = self.own.as_ref().map(|o| o.name.clone());
        progress.class = self.own.as_ref().map(|o| o.class.clone());
        progress.level = self.own.as_ref().and_then(|o| o.level);
        progress.source = self.own.as_ref().map(|o| o.source);
        progress.confirm = self.confirm.clone();
    }

    fn guess_from_zone(&mut self, area: &str, roster: &[KnownCharacter]) {
        let level = self.area_level;
        let mut matches = roster.iter().filter(|k| {
            k.last_area.as_deref() == Some(area)
                && (k.last_area_level.is_none() || level.is_none() || k.last_area_level == level)
        });
        if let (Some(k), None) = (matches.next(), matches.next()) {
            self.own = Some(OwnCharacter {
                name: k.name.clone(),
                class: k.class.clone(),
                level: k.level,
                source: Source::LastZone,
            });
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
            Verdict::Own
        };
        if let Some(own) = &mut self.own {
            if own.name == name {
                own.class = class.to_owned();
                own.level = Some(level);
                if own.source == Source::LastZone {
                    own.source = Source::LevelUp;
                }
                return Verdict::Own;
            }
            if matches!(
                own.source,
                Source::LevelUp | Source::Death | Source::Confirmed
            ) {
                // One character per login: another name is someone else.
                self.others.insert(tag);
                return Verdict::Other;
            }
        }
        if self.rejected.contains(&tag) || self.others.contains(&tag) {
            return Verdict::Other;
        }
        // A known name of a known base class only: an unknown class (a class newer than
        // this build) proves nothing, so it is asked like an unknown name.
        if let Some(known) = roster.iter().find(|k| k.name == name)
            && surely_same_base_class(&known.class, class)
        {
            return set_own(self, Source::LevelUp);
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
        if let Some(own) = &self.own {
            if own.name == name {
                return Verdict::Own;
            }
            if own.source != Source::LastZone && own.source != Source::Picked {
                self.others.insert(player_tag(name));
                return Verdict::Other;
            }
        }
        let Some(known) = roster.iter().find(|k| k.name == name) else {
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
