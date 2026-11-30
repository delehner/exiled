//! The crafting data as stored in JSON (`data/` for the game, `tests/fixtures/` for tests).
//!
//! Nothing here knows about a particular league or data source: an importer turns whatever the
//! source publishes into this shape, and [`crate::Engine::new`] checks it. Game rules that
//! change between patches (affix caps, what each currency does, minimum modifier levels,
//! essence mods) are data; the code only knows the generic operations in [`Effect`].

use serde::{Deserialize, Serialize};

/// Format version of [`Dataset`]. Bumped on any breaking change to the JSON shape.
pub const SCHEMA_VERSION: u32 = 1;

/// One league's crafting data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dataset {
    /// Must equal [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Where the data came from (URL, tool and date). Shown next to every estimate.
    pub source: String,
    /// League or patch the data belongs to (e.g. `"1.0"`).
    pub league: String,
    /// Affix caps per rarity.
    pub rarities: RarityLimits,
    pub classes: Vec<ItemClass>,
    pub bases: Vec<Base>,
    pub mods: Vec<ModDef>,
    /// Currencies, essences and any other way to change an item.
    pub methods: Vec<MethodDef>,
}

/// Item rarity, as far as crafting cares. Uniques are not crafted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
}

impl Rarity {
    pub fn label(self) -> &'static str {
        match self {
            Rarity::Normal => "normal",
            Rarity::Magic => "magic",
            Rarity::Rare => "rare",
        }
    }
}

/// Prefix or suffix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Affix {
    Prefix,
    Suffix,
}

impl Affix {
    pub fn label(self) -> &'static str {
        match self {
            Affix::Prefix => "prefix",
            Affix::Suffix => "suffix",
        }
    }
}

/// How many prefixes and suffixes an item of each rarity can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RarityLimits {
    pub normal: AffixLimit,
    pub magic: AffixLimit,
    pub rare: AffixLimit,
}

impl RarityLimits {
    pub fn get(&self, rarity: Rarity) -> AffixLimit {
        match rarity {
            Rarity::Normal => self.normal,
            Rarity::Magic => self.magic,
            Rarity::Rare => self.rare,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AffixLimit {
    pub prefixes: u32,
    pub suffixes: u32,
}

impl AffixLimit {
    pub fn of(&self, affix: Affix) -> u32 {
        match affix {
            Affix::Prefix => self.prefixes,
            Affix::Suffix => self.suffixes,
        }
    }
}

/// An item class (`"Body Armour"`); its tags apply to every base of the class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemClass {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// A base type (`"Plate Vest"`). An item's tags are its class tags plus these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Base {
    pub id: String,
    pub name: String,
    /// [`ItemClass::id`].
    pub class: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// One tier of one modifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModDef {
    pub id: String,
    /// Affix name as shown in game (`"Prime"`), when known.
    #[serde(default)]
    pub name: Option<String>,
    /// Display text with `#` for each value (`"+# to maximum Life"`).
    pub text: String,
    pub affix: Affix,
    /// Exclusivity groups: an item never has two mods sharing a group.
    pub groups: Vec<String>,
    /// Source tier, 1 = best, as the data gives it. The engine re-ranks it per base: among the
    /// mods of the same first group and affix that can roll on the base, the best one is
    /// tier 1 there (some tiers only roll on some classes). `max_tier` in a target compares
    /// that per-base tier ([`crate::Engine::tier`]).
    pub tier: u32,
    /// Required item level (the modifier level).
    pub level: u32,
    #[serde(default)]
    pub stats: Vec<StatRange>,
    /// Spawn weights, checked in order: the first entry whose tag the item has (or `"default"`)
    /// gives the weight; no match means weight 0. Empty = never rolled at random (only added by
    /// an effect such as an essence).
    #[serde(default)]
    pub weights: Vec<SpawnWeight>,
}

/// One value of a modifier, rolled uniformly in `min..=max`. Values are integers; a source
/// with decimal values stores them scaled (e.g. tenths) and says so in its stat id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatRange {
    pub id: String,
    pub min: i32,
    pub max: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnWeight {
    pub tag: String,
    pub weight: u32,
}

/// A way to change an item: a currency, an essence, an omen combination...
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MethodDef {
    pub id: String,
    /// Display name (`"Orb of Transmutation"`).
    pub name: String,
    /// What one use consumes, by price name. Empty = one of [`MethodDef::name`].
    #[serde(default)]
    pub cost: Vec<CostItem>,
    #[serde(default)]
    pub requires: Requires,
    /// Applied in order.
    pub effects: Vec<Effect>,
}

impl MethodDef {
    /// What one use consumes, with the default filled in.
    pub fn cost_items(&self) -> Vec<CostItem> {
        if self.cost.is_empty() {
            vec![CostItem {
                item: self.name.clone(),
                count: 1,
            }]
        } else {
            self.cost.clone()
        }
    }
}

/// One item consumed by a method, by the name prices are looked up with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CostItem {
    pub item: String,
    pub count: u32,
}

/// When a method can be used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requires {
    /// Allowed rarities; empty = any.
    #[serde(default)]
    pub rarity: Vec<Rarity>,
    /// The item needs a free prefix or suffix.
    #[serde(default)]
    pub free_affix: bool,
    /// The item needs at least this many modifiers that can be removed (not fractured).
    #[serde(default)]
    pub min_mods: u32,
}

/// The generic operations every method is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Changes the rarity, keeping the modifiers.
    SetRarity { rarity: Rarity },
    /// Adds `count` modifiers, one at a time, each drawn by weight from the eligible pool
    /// (item level, free affix, no shared group, modifier level at least `min_mod_level`).
    /// When the pool is empty the remaining additions are skipped. `affix` limits the
    /// additions to prefixes or suffixes (omens such as Sinistral Exaltation).
    AddRandom {
        #[serde(default = "one")]
        count: u32,
        #[serde(default)]
        min_mod_level: u32,
        #[serde(default)]
        affix: Option<Affix>,
    },
    /// Removes `count` modifiers, one at a time, uniformly among those not fractured
    /// (and of `affix`, when set).
    RemoveRandom {
        #[serde(default = "one")]
        count: u32,
        #[serde(default)]
        affix: Option<Affix>,
    },
    /// Rerolls the values of every mod not fractured, within its range (Divine Orb).
    RerollValues,
    /// Adds a fixed modifier, chosen by the item's tags (first matching entry). The method
    /// can't be used when no entry matches, the group is taken or the affix is full.
    ///
    /// Unconfirmed in game, modelled this way until checked: after a removal (Perfect
    /// Essence) the addition is skipped on the branches where the affix is still full, and an
    /// item that already has the guaranteed mod's group blocks the method.
    AddGuaranteed { mods: Vec<GuaranteedMod> },
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuaranteedMod {
    /// The item must have every one of these tags (class tags included).
    pub tags: Vec<String>,
    /// [`ModDef::id`].
    #[serde(rename = "mod")]
    pub mod_id: String,
}

impl Dataset {
    /// Parses the JSON form. Run the result through [`crate::Engine::new`] to validate it.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}
