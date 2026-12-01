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
}

/// A content area (league mechanic, trial, pinnacle arena).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub area: String,
    pub mechanic: Mechanic,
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
}
