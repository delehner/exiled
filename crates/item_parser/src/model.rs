use serde::Serialize;

/// An item as copied from the game with Ctrl+C (simple) or Ctrl+Alt+C (advanced).
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Item {
    /// `Item Class:` header (e.g. "Body Armours", "Stackable Currency").
    pub item_class: Option<String>,
    pub rarity: Rarity,
    /// Rare/unique name (e.g. "Oblivion Strike"); for a magic item from advanced text, its
    /// full name ("Glinting Gauze Wraps of Skill"). `None` for normal and currency items,
    /// and for magic items from simple text.
    pub name: Option<String>,
    /// Base type ("Gauze Wraps"). For a magic item from simple text, which names no
    /// affixes, the full magic name line as the game wrote it.
    pub base_type: String,
    pub item_level: Option<u32>,
    /// Quality in percent, from the `Quality:` property (also `Quality (Fire Modifiers):`).
    pub quality: Option<u32>,
    pub requirements: Requirements,
    /// `Key: value` lines from the property sections (armour, damage, waystone stats...).
    pub properties: Vec<Property>,
    /// Raw `Sockets:` value (e.g. "S S").
    pub sockets: Option<String>,
    pub stack_size: Option<StackSize>,
    /// Waystone tier, from a base type like "Waystone (Tier 14)".
    pub waystone_tier: Option<u32>,
    pub corrupted: bool,
    pub unidentified: bool,
    pub mirrored: bool,
    /// `Fractured Item` line: at least one modifier is fractured.
    pub fractured: bool,
    /// Gem level, from the `Level:` property of a gem (e.g. "20 (Max)" → 20).
    pub gem_level: Option<u32>,
    /// Premium stash / trade note (`Note:` line).
    pub note: Option<String>,
    pub modifiers: Vec<Modifier>,
    /// Skills the item grants (`Grants Skill: Level 18 Eternal Rage`).
    pub granted_skills: Vec<GrantedSkill>,
    /// True when the text came from Ctrl+Alt+C (has `{ ... Modifier ... }` headers with tiers).
    pub advanced: bool,
    /// Client language of the copied text. Other languages are translated to English
    /// before parsing (`lang`), so every other field is in English where the dictionary
    /// knew the words.
    pub language: crate::ClientLanguage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Currency,
    Gem,
    QuestItem,
    Other,
}

impl Rarity {
    pub(crate) fn parse(s: &str) -> Self {
        match s.trim() {
            "Normal" => Self::Normal,
            "Magic" => Self::Magic,
            "Rare" => Self::Rare,
            "Unique" => Self::Unique,
            "Currency" => Self::Currency,
            "Gem" => Self::Gem,
            "Quest" => Self::QuestItem,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Requirements {
    pub level: Option<u32>,
    pub str: Option<u32>,
    pub dex: Option<u32>,
    pub int: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Property {
    pub name: String,
    /// Value with annotations such as "(augmented)" removed.
    pub value: String,
    /// The value is modified by quality or mods.
    pub augmented: bool,
}

/// A skill granted by the item, from a `Grants Skill: Level 18 Eternal Rage` line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct GrantedSkill {
    /// Skill name (e.g. "Eternal Rage").
    pub name: String,
    /// Skill level, when the line shows one.
    pub level: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct StackSize {
    pub current: u32,
    pub max: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    Implicit,
    Prefix,
    Suffix,
    /// Unique item modifier (advanced text).
    Unique,
    /// Explicit modifier whose affix type is unknown (simple Ctrl+C text).
    Explicit,
    Rune,
    Enchant,
}

/// One modifier. In advanced text a hybrid mod has several lines under one header.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Modifier {
    pub kind: ModKind,
    /// Affix name (e.g. "Merciless"), advanced text only.
    pub name: Option<String>,
    /// Tier (1 = best), advanced text only.
    pub tier: Option<u32>,
    /// Mod tags (e.g. "Damage", "Physical"), advanced text only.
    pub tags: Vec<String>,
    pub fractured: bool,
    pub desecrated: bool,
    /// Crafted modifier (`Crafted` in the advanced header or a "(crafted)" marker).
    pub crafted: bool,
    pub lines: Vec<ModLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct ModLine {
    /// Line as shown in game, without annotations and roll ranges.
    pub text: String,
    /// Line with each number replaced by `#` (e.g. "+#% to Fire Resistance"), the key for stat lookups.
    pub template: String,
    pub values: Vec<Roll>,
}

/// A numeric value in a mod line, with its roll range when the advanced text shows it.
/// `min <= max` even when the game shows the range reversed (`79(80-70)% reduced ...`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub struct Roll {
    pub value: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
}
