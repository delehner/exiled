//! The active guide's data (change `active-guide`): the campaign route
//! (`data/campaign.json`) and the endgame map notes (`data/maps.json`), both written by us
//! and compiled in.
//!
//! Zone and map names are the ones the game log writes (`: You have entered <area>.`), so
//! they can be matched; everything else (objectives, layouts, tips) is our own short words.
//! No game art, no game text beyond names. A name that is not in the data matches nothing,
//! and the guide stays quiet there.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const CAMPAIGN: &str = include_str!("../../data/campaign.json");
const MAPS: &str = include_str!("../../data/maps.json");

/// What a quest gives, for the "return to town" reminders. The overlay words each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gift {
    SkillGem,
    SupportGem,
    SpiritGem,
    PassivePoints,
    WeaponSetPoints,
    Spirit,
    Life,
    Mana,
    Resistance,
    Attributes,
    Charm,
    Flask,
    Item,
}

/// What a highlight is about; the pill draws a small glyph per kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightKind {
    /// A boss (and how it fights).
    Boss,
    /// A quest objective (talk, find, deliver, use).
    Quest,
    /// A quest item to pick up.
    Item,
    /// A permanent reward (passive or weapon set points, spirit, resistances, life, mana,
    /// attributes, charm slot, flask) or a crafting bench unlocked.
    Reward,
    /// An ascendancy trial.
    Trial,
    /// The zone's waypoint.
    Waypoint,
    /// Where the route goes from here.
    Exit,
    /// An optional zone that starts here.
    Side,
    /// A merchant or an NPC event.
    Npc,
    /// Valuable loot (a chest, a guaranteed drop).
    Loot,
    /// A mechanic of the area or its boss.
    Mechanic,
    /// A danger to watch (boss move, map modifier).
    Danger,
    /// A layout tip.
    Layout,
    /// League content present (breach, ritual, expedition, delirium, abyss, strongbox,
    /// essence...).
    Content,
}

/// One thing worth knowing in a zone or map. `id` is unique across the data (marks are kept
/// by id); `priority` 1 is the most important, 5 the least; `text` per overlay language
/// (`en` and `pt-BR` always, the others when translated, else the overlay shows `en`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Highlight {
    pub id: String,
    pub kind: HighlightKind,
    pub priority: u8,
    pub text: BTreeMap<String, String>,
    /// The area this highlight leads to (an exit, a side zone): done once entered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Not checked against a second source yet: to verify on launch day.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub verify: bool,
    /// Game log lines that show it done while the player is in the place (change
    /// `guide-window`): any one of them is enough.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done_when: Vec<DoneWhen>,
}

/// One game log line that completes a highlight (change `guide-window`): exactly one of
/// `npc` + `says` (an NPC or boss line, its speaker exactly, containing `says`, case
/// ignored: the boss's defeat or death line, never any line of it, so an opening line
/// never ticks the boss before the fight), `system` (a system message containing that text,
/// case ignored, such as a quest reward), `level` (the character reached that level) or
/// `entered` (a live entry into that area, see the field). Only NPC, boss and system lines, never chat
/// (`log_watcher::Event::NpcLine`, `SystemLine`). `verify`: the exact 1.0 wording is not
/// confirmed yet (listed in `docs/launch-day.md`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DoneWhen {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// The player entered `entered` live, by whatever way: for an act's last boss, whose
    /// kill alone opens the next act (`entered` is that act's first zone, checked by the
    /// data test), when the boss writes nothing to the log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entered: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub verify: bool,
}

/// A log line [`DoneWhen`] is checked against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLine<'a> {
    Npc {
        speaker: &'a str,
        text: &'a str,
    },
    System(&'a str),
    Level(u32),
    /// The player entered this area live (wherever from).
    Entered(&'a str),
}

impl DoneWhen {
    /// Exactly one kind of line, with usable text.
    pub fn is_valid(&self) -> bool {
        let filled = |o: &Option<String>| o.as_deref().is_some_and(|t| !t.trim().is_empty());
        let kinds = usize::from(self.npc.is_some())
            + usize::from(self.system.is_some())
            + usize::from(self.level.is_some())
            + usize::from(self.entered.is_some());
        kinds == 1
            && (self.npc.is_none() || filled(&self.npc))
            && (self.system.is_none() || filled(&self.system))
            && (self.says.is_none() || self.npc.is_some())
            && (self.npc.is_none() || filled(&self.says))
            && self.level.is_none_or(|l| (1..=100).contains(&l))
            && (self.entered.is_none() || filled(&self.entered))
    }

    /// Whether `line` completes it.
    pub fn matches(&self, line: LogLine<'_>) -> bool {
        let has = |text: &str, part: &str| text.to_lowercase().contains(&part.to_lowercase());
        match line {
            LogLine::Npc { speaker, text } => self.npc.as_deref().is_some_and(|npc| {
                normalize(npc) == normalize(speaker)
                    && self
                        .says
                        .as_deref()
                        .is_some_and(|s| !s.trim().is_empty() && has(text, s))
            }),
            LogLine::System(text) => self.system.as_deref().is_some_and(|s| has(text, s)),
            LogLine::Level(level) => self.level.is_some_and(|l| level >= l),
            LogLine::Entered(area) => self
                .entered
                .as_deref()
                .is_some_and(|e| normalize(e) == normalize(area)),
        }
    }
}

/// One objective in a zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Task {
    /// Defeat a boss.
    Boss { name: String },
    /// Talk to someone in the zone.
    Talk { npc: String },
    /// Pick up a quest item.
    Item { name: String },
    /// Go back to town and talk to `npc` for the reward (what it is, when the data says).
    Reward {
        npc: String,
        #[serde(default)]
        gift: Option<Gift>,
    },
}

/// A campaign zone, in route order within its act.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    /// The name the log writes.
    pub area: String,
    pub act: u8,
    #[serde(default)]
    pub town: bool,
    #[serde(default)]
    pub waypoint: bool,
    /// An optional detour (not on the main route).
    #[serde(default)]
    pub side: bool,
    /// The player comes back through here later: worth a waypoint reminder.
    #[serde(default)]
    pub hub: bool,
    #[serde(default)]
    pub tasks: Vec<Task>,
    /// Where the main route goes from here.
    #[serde(default)]
    pub next: Option<String>,
    /// Optional detours that start here (by area).
    #[serde(default)]
    pub sides: Vec<String>,
    /// Everything worth knowing here, for the pill and the Guide tab.
    #[serde(default)]
    pub highlights: Vec<Highlight>,
    /// A zone of the Early Access interludes, which PoE 2 1.0 replaced with Acts 5 and 6:
    /// kept in the file, never loaded (see [`Campaign::parse`]).
    #[serde(default)]
    pub legacy: bool,
}

/// An ascendancy trial and the zone after which it can be done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    pub area: String,
    pub act: u8,
    /// Available once the player went past this zone (entered a later route zone).
    pub after: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Campaign {
    /// Acts whose zones can be done in any order (a zone is done once left forward).
    #[serde(default)]
    pub free_acts: Vec<u8>,
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub trials: Vec<Trial>,
    #[serde(skip)]
    index: HashMap<String, usize>,
}

/// How a map is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Linear,
    Open,
    Maze,
    Circular,
    Corridors,
    Islands,
}

/// An endgame mechanic or content area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mechanic {
    Breach,
    Delirium,
    Expedition,
    Ritual,
    Abyss,
    Sekhemas,
    Chaos,
    Citadel,
    Pinnacle,
    Tower,
    UniqueMap,
}

/// Notes on one map: what the guide says when the player enters it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapNote {
    pub area: String,
    #[serde(default)]
    pub layout: Option<Layout>,
    #[serde(default)]
    pub boss: Option<String>,
    /// The campaign boss this map boss fights like (same moves).
    #[serde(default)]
    pub like: Option<String>,
    /// A short tip per overlay language (`en` and `pt-BR` always; the others
    /// machine-assisted).
    #[serde(default)]
    pub tip: BTreeMap<String, String>,
    #[serde(default)]
    pub highlights: Vec<Highlight>,
}

/// A content area (league mechanic, trial, pinnacle arena).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub area: String,
    pub mechanic: Mechanic,
    #[serde(default)]
    pub highlights: Vec<Highlight>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Maps {
    pub maps: Vec<MapNote>,
    #[serde(default)]
    pub content: Vec<Content>,
    #[serde(skip)]
    map_index: HashMap<String, usize>,
    #[serde(skip)]
    content_index: HashMap<String, usize>,
}

/// An area name as the guide compares it: lowercase, single spaces, no trailing dot, no
/// leading "the ". "  The  Grelwood " and "grelwood" are the same area.
pub fn normalize(area: &str) -> String {
    let words: Vec<&str> = area.split_whitespace().collect();
    let joined = words.join(" ").to_lowercase();
    let joined = joined.trim_end_matches('.').trim_end().to_string();
    match joined.strip_prefix("the ") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => joined,
    }
}

impl Campaign {
    fn parse(text: &str) -> Result<Self, serde_json::Error> {
        let mut c: Campaign = serde_json::from_str(text)?;
        // The interludes are gone in 1.0: a 1.0 character never sees them, and an Act 5/6
        // zone the data does not have yet shows nothing (an unknown area).
        c.zones.retain(|z| !z.legacy);
        c.free_acts
            .retain(|act| c.zones.iter().any(|z| z.act == *act));
        for (i, z) in c.zones.iter().enumerate() {
            // The first zone of a name wins (a few names repeat with other layouts).
            c.index.entry(normalize(&z.area)).or_insert(i);
        }
        Ok(c)
    }

    pub fn find(&self, area: &str) -> Option<usize> {
        self.index.get(&normalize(area)).copied()
    }

    pub fn zone(&self, i: usize) -> &Zone {
        &self.zones[i]
    }
}

impl Maps {
    fn parse(text: &str) -> Result<Self, serde_json::Error> {
        let mut m: Maps = serde_json::from_str(text)?;
        for (i, n) in m.maps.iter().enumerate() {
            m.map_index.entry(normalize(&n.area)).or_insert(i);
        }
        for (i, c) in m.content.iter().enumerate() {
            m.content_index.entry(normalize(&c.area)).or_insert(i);
        }
        Ok(m)
    }

    pub fn map(&self, area: &str) -> Option<&MapNote> {
        self.map_index.get(&normalize(area)).map(|&i| &self.maps[i])
    }

    pub fn content(&self, area: &str) -> Option<&Content> {
        self.content_index
            .get(&normalize(area))
            .map(|&i| &self.content[i])
    }
}

/// The compiled-in campaign route. An unreadable file (a broken edit; a test catches it)
/// gives an empty route, so the guide stays quiet instead of failing.
pub fn campaign() -> &'static Campaign {
    static DATA: OnceLock<Campaign> = OnceLock::new();
    DATA.get_or_init(|| Campaign::parse(CAMPAIGN).unwrap_or_default())
}

/// The compiled-in map notes (empty when unreadable, as [`campaign`]).
pub fn maps() -> &'static Maps {
    static DATA: OnceLock<Maps> = OnceLock::new();
    DATA.get_or_init(|| Maps::parse(MAPS).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_files_parse() {
        let c = Campaign::parse(CAMPAIGN).expect("campaign.json");
        assert!(c.zones.len() > 40, "{}", c.zones.len());
        let m = Maps::parse(MAPS).expect("maps.json");
        assert!(m.maps.len() > 30, "{}", m.maps.len());
        assert!(!m.content.is_empty());
    }

    #[test]
    fn campaign_links_point_to_zones_of_the_data() {
        let c = campaign();
        for z in &c.zones {
            for to in z.next.iter().chain(&z.sides) {
                assert!(c.find(to).is_some(), "{} → {to}", z.area);
            }
            for s in &z.sides {
                assert!(c.zone(c.find(s).unwrap()).side, "{s} is not a side zone");
            }
            assert!(!z.town || z.tasks.is_empty(), "{}", z.area);
        }
        for t in &c.trials {
            assert!(c.find(&t.after).is_some(), "{}", t.after);
        }
    }

    #[test]
    fn every_map_tip_has_english_and_portuguese_and_stays_short() {
        for n in &maps().maps {
            if n.tip.is_empty() {
                continue;
            }
            assert!(
                n.tip.contains_key("en") && n.tip.contains_key("pt-BR"),
                "{}",
                n.area
            );
            for (lang, text) in &n.tip {
                assert!(
                    ["en", "pt-BR", "es", "ru", "zh-CN", "ja", "ko"].contains(&lang.as_str()),
                    "{lang}"
                );
                assert!(text.chars().count() <= 90, "{} {lang}: {text}", n.area);
            }
        }
    }

    /// The guide lines (zone notes, reminders, map notes) are in every overlay language
    /// (R-UI-003, B13 of the 1.0.2 QA: es, ru, zh-CN, ja and ko showed them in English).
    #[test]
    fn every_guide_highlight_is_in_all_seven_languages() {
        const LANGS: [&str; 7] = ["en", "pt-BR", "es", "ru", "zh-CN", "ja", "ko"];
        let c = Campaign::parse(CAMPAIGN).expect("campaign.json");
        let m = Maps::parse(MAPS).expect("maps.json");
        let places = c.zones.iter().map(|z| &z.highlights);
        let places = places
            .chain(m.maps.iter().map(|n| &n.highlights))
            .chain(m.content.iter().map(|x| &x.highlights));
        for list in places {
            for h in list {
                for lang in LANGS {
                    assert!(h.text.contains_key(lang), "{}: no {lang}", h.id);
                }
            }
        }
    }

    /// Every zone of the route, every map and every content area has highlights; texts are
    /// not empty, short, in en and pt-BR; ids are unique; kinds are known (an unknown kind
    /// fails the parse above); an exit or side highlight points to a zone of the data.
    #[test]
    fn every_place_has_valid_highlights() {
        const LANGS: [&str; 7] = ["en", "pt-BR", "es", "ru", "zh-CN", "ja", "ko"];
        let c = Campaign::parse(CAMPAIGN).expect("campaign.json");
        let m = Maps::parse(MAPS).expect("maps.json");
        let mut ids = std::collections::HashSet::new();
        let mut check = |area: &str, list: &[Highlight]| {
            assert!(!list.is_empty(), "{area} has no highlights");
            for h in list {
                assert!(!h.id.trim().is_empty(), "{area}: empty id");
                assert!(ids.insert(h.id.clone()), "duplicate highlight id {}", h.id);
                assert!((1..=5).contains(&h.priority), "{}: priority", h.id);
                assert!(
                    h.text.contains_key("en") && h.text.contains_key("pt-BR"),
                    "{}: en and pt-BR",
                    h.id
                );
                for (lang, text) in &h.text {
                    assert!(LANGS.contains(&lang.as_str()), "{}: {lang}", h.id);
                    assert!(!text.trim().is_empty(), "{} {lang}: empty text", h.id);
                    assert!(text.chars().count() <= 90, "{} {lang}: {text}", h.id);
                }
                if let Some(to) = &h.to {
                    assert!(c.find(to).is_some(), "{}: {to} is not a zone", h.id);
                }
                for d in &h.done_when {
                    assert!(d.is_valid(), "{}: done_when {d:?}", h.id);
                }
            }
        };
        for z in &c.zones {
            check(&z.area, &z.highlights);
            // `entered` (change `guide-window`): only an act's last boss, and the area is the
            // next act's first zone, the zone's `next`.
            for h in &z.highlights {
                for e in h.done_when.iter().filter_map(|d| d.entered.as_deref()) {
                    let to = c
                        .find(e)
                        .unwrap_or_else(|| panic!("{}: {e} is not a zone", h.id));
                    assert_eq!(h.kind, HighlightKind::Boss, "{}: `entered` on a boss", h.id);
                    assert_eq!(
                        z.next.as_deref().and_then(|n| c.find(n)),
                        Some(to),
                        "{}: {e} is not the zone's next",
                        h.id
                    );
                    assert_eq!(
                        c.zone(to).act,
                        z.act + 1,
                        "{}: {e} is not the next act",
                        h.id
                    );
                }
            }
            // The route's facts are in the highlights too.
            let has = |k: HighlightKind| z.highlights.iter().any(|h| h.kind == k);
            if z.next.is_some() {
                assert!(has(HighlightKind::Exit), "{}: no exit", z.area);
            }
            if z.waypoint && !z.town {
                assert!(has(HighlightKind::Waypoint), "{}: no waypoint", z.area);
            }
            for side in &z.sides {
                assert!(
                    z.highlights
                        .iter()
                        .any(|h| h.kind == HighlightKind::Side && h.to.as_deref() == Some(side)),
                    "{}: no side {side}",
                    z.area
                );
            }
        }
        for n in &m.maps {
            check(&n.area, &n.highlights);
            assert!(
                n.highlights
                    .iter()
                    .all(|h| h.done_when.iter().all(|d| d.entered.is_none()))
            );
        }
        for x in &m.content {
            check(&x.area, &x.highlights);
            assert!(
                x.highlights
                    .iter()
                    .all(|h| h.done_when.iter().all(|d| d.entered.is_none()))
            );
        }
        assert!(c.zones.len() >= 63 && m.maps.len() >= 71 && m.content.len() >= 43);
    }

    /// The pill draws each highlight on one line, at most 90ch wide (`GuidePill.svelte`):
    /// a text wider than that (wide CJK characters count twice) would be cut with "…".
    /// Lists every such text.
    #[test]
    fn pill_rows_fit_on_one_line() {
        const PILL_CH: usize = 90;
        let wide = |c: char| matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6);
        let width = |t: &str| {
            t.chars()
                .map(|c| if wide(c) { 2 } else { 1 })
                .sum::<usize>()
        };
        let c = Campaign::parse(CAMPAIGN).expect("campaign.json");
        let m = Maps::parse(MAPS).expect("maps.json");
        let all = c
            .zones
            .iter()
            .flat_map(|z| &z.highlights)
            .chain(m.maps.iter().flat_map(|n| &n.highlights))
            .chain(m.content.iter().flat_map(|x| &x.highlights));
        let cut: Vec<String> = all
            .flat_map(|h| {
                h.text
                    .iter()
                    .filter(|(_, t)| width(t) > PILL_CH)
                    .map(|(lang, t)| format!("{} {lang} ({}): {t}", h.id, width(t)))
            })
            .collect();
        assert!(cut.is_empty(), "cut in the pill:\n{}", cut.join("\n"));
    }

    /// PoE 2 1.0 (change `poe2-1-0-compat`): the interludes are gone (Acts 5 and 6 replace
    /// them), so their zones are never loaded, act 4 is the only free act, Acts 5 and 6 are
    /// loaded, and nothing mentions the interludes.
    #[test]
    fn the_interludes_of_early_access_are_never_loaded() {
        let raw: serde_json::Value = serde_json::from_str(CAMPAIGN).unwrap();
        let legacy: Vec<&str> = raw["zones"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|z| z["legacy"] == true)
            .map(|z| z["area"].as_str().unwrap())
            .collect();
        assert_eq!(legacy.len(), 22);
        let c = campaign();
        for area in &legacy {
            assert!(c.find(area).is_none(), "{area} is loaded");
        }
        assert!(c.zones.iter().all(|z| !z.legacy && z.act <= 6));
        // Acts 5 and 6 of 1.0 are in the data (from poe2db.tw, 2026-12-11).
        for area in [
            "Oriath Harbour",
            "The Hideaway",
            "Square of the Saviour",
            "All That Remains",
            "Nexus of Nightmare",
        ] {
            let i = c.find(area).unwrap_or_else(|| panic!("{area}"));
            assert!(c.zone(i).act >= 5, "{area}");
        }
        assert_eq!(c.free_acts, [4]);
        assert!(!CAMPAIGN.contains("kingsmarch:reward"));
        for z in &c.zones {
            for h in &z.highlights {
                for text in h.text.values() {
                    assert!(!text.to_lowercase().contains("interlud"), "{}", h.id);
                }
            }
        }
    }

    /// PoE 2 1.0: these maps can now fail (dying ends them); each says so first.
    #[test]
    fn maps_that_can_fail_say_one_attempt_only() {
        let m = maps();
        for area in [
            "Derelict Mansion",
            "The Patriarch Halls",
            "The Matriarch Halls",
            "Sacred Reservoir",
            "Sealed Vault",
        ] {
            let note = m.map(area).unwrap_or_else(|| panic!("{area}"));
            let h = note
                .highlights
                .iter()
                .find(|h| h.id.ends_with(":one-attempt"))
                .unwrap_or_else(|| panic!("{area}: no one-attempt highlight"));
            assert_eq!(
                (h.kind, h.priority, h.verify),
                (HighlightKind::Danger, 1, true)
            );
            assert_eq!(h.text["pt-BR"], "Uma tentativa só: morrer encerra o mapa");
        }
        let jade = m.content("The Jade Isles").expect("Jade Isles");
        assert!(
            jade.highlights
                .iter()
                .any(|h| h.id == "content-jade-isles:one-attempt")
        );
    }

    #[test]
    fn names_match_ignoring_case_spaces_and_the() {
        assert_eq!(normalize("  The  Grelwood "), "grelwood");
        assert_eq!(normalize("CLEARFELL."), "clearfell");
        assert_eq!(normalize("The"), "the");
        let c = campaign();
        assert_eq!(c.find("the grelwood"), c.find("Grelwood"));
        assert!(c.find("Grelwood").is_some());
        assert!(c.find("Nowhere Special").is_none());
        assert!(maps().map("  rustbowl ").is_some());
        assert!(maps().map("Hideout").is_none());
    }

    /// The `done_when` patterns (change `guide-window`): how many are confirmed and how many
    /// wait for launch day; every one still to verify is listed in `docs/launch-day.md`.
    #[test]
    fn done_when_patterns_are_counted_and_listed_for_launch_day() {
        let c = Campaign::parse(CAMPAIGN).expect("campaign.json");
        let doc = include_str!("../../../../docs/launch-day.md");
        let (mut confirmed, mut verify) = (0, 0);
        for z in &c.zones {
            for h in &z.highlights {
                for d in &h.done_when {
                    // The log reader only passes on speakers with a space or a comma
                    // (a player's name has neither): a one-word name never matches.
                    if let Some(npc) = &d.npc {
                        assert!(npc.contains([' ', ',']), "{}: {npc} can never match", h.id);
                    }
                    if d.verify {
                        verify += 1;
                        assert!(doc.contains(&h.id), "{} missing from launch-day.md", h.id);
                    } else {
                        confirmed += 1;
                    }
                }
            }
        }
        println!("done_when: {confirmed} confirmed, {verify} to verify");
    }

    #[test]
    fn done_when_matches_only_its_own_kind_of_line() {
        // Any line of the boss (its opening line too): not a pattern, and matches nothing.
        let speaks = DoneWhen {
            npc: Some("The Bloated Miller".into()),
            ..DoneWhen::default()
        };
        assert!(!speaks.is_valid());
        let says = |speaker, text| LogLine::Npc { speaker, text };
        assert!(!speaks.matches(says("The Bloated Miller", "More meat for the grinder!")));
        // Its death line only.
        let boss = DoneWhen {
            says: Some("at last".into()),
            ..speaks.clone()
        };
        assert!(boss.is_valid());
        assert!(boss.matches(says("The Bloated Miller", "Rest... At last.")));
        assert!(boss.matches(says("the bloated  miller", "AT LAST")));
        assert!(!boss.matches(says("The Bloated Miller", "More meat!")));
        assert!(!boss.matches(says("Count Geonor", "At last.")));
        assert!(!boss.matches(LogLine::System("The Bloated Miller: at last")));
        let system = DoneWhen {
            system: Some("you have received".into()),
            ..DoneWhen::default()
        };
        assert!(system.matches(LogLine::System("You have received a Flask.")));
        assert!(!system.matches(says("Some One", "you have received")));
        let level = DoneWhen {
            level: Some(12),
            ..DoneWhen::default()
        };
        assert!(level.matches(LogLine::Level(13)) && !level.matches(LogLine::Level(11)));
        // Two kinds, none, says without an NPC, blank text: refused by the data test.
        assert!(!DoneWhen::default().is_valid());
        assert!(
            !DoneWhen {
                level: Some(3),
                ..boss.clone()
            }
            .is_valid()
        );
        assert!(
            !DoneWhen {
                says: Some("x".into()),
                ..system.clone()
            }
            .is_valid()
        );
        assert!(
            !DoneWhen {
                npc: Some("  ".into()),
                ..DoneWhen::default()
            }
            .is_valid()
        );
    }
}
