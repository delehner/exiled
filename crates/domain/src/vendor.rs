//! The vendor helper: a search string the player pastes in the game's vendor search box
//! (the game highlights the matching items) and the "for your build" verdict on a checked
//! item. Built by `upgrades::vendor`; shown by the Upgrades view, the price view and the
//! agent's `vendor_search_string` tool.
//!
//! Policy: the string goes to the clipboard only when the player clicks "Copy"; the player
//! pastes it in the game. Nothing is ever typed into the game, and the verdict reuses the
//! item of the last price check (no new Ctrl+C, no clipboard read, no trade search).

use serde::{Deserialize, Serialize};

/// Which search the player wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorPreset {
    /// Items with the stats the build wants (movement speed, resistances, life, the
    /// slots' key mods) and the base types it uses.
    Upgrades,
    /// Normal and magic items of the build's base types at an item level the crafting
    /// planner needs.
    CraftingBases,
}

/// How a term combines with the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TermRole {
    /// One of the alternatives: an item matching any of them is highlighted.
    Any,
    /// A filter every highlighted item must also match (item level, rarity).
    All,
}

/// Whether a term made it into the string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TermStatus {
    Included,
    /// The player turned it off.
    Off,
    /// Left out: adding it would pass the game's length limit (lower priority than the
    /// terms that fit).
    OverLimit,
}

/// One term of the search, as the player can toggle it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VendorTerm {
    /// Stable id the UI sends back to turn the term off (e.g. `stat:maximum life`).
    pub id: String,
    /// What the UI shows ("Movement speed", "Fire resistance", "Sandsworn Sandals").
    pub label: String,
    /// The fragment as the game reads it (case-insensitive regex, no quotes).
    pub pattern: String,
    pub role: TermRole,
    /// Higher first: terms are added in this order until the limit.
    pub priority: f64,
    /// Build slots the term comes from (canonical names).
    pub slots: Vec<String>,
    pub status: TermStatus,
}

/// The search string and how it was built.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VendorSearch {
    pub preset: VendorPreset,
    /// What the player pastes in the vendor search box; empty when no term is included.
    pub text: String,
    /// Characters of `text` (the game counts characters).
    pub length: usize,
    /// The game's limit for the search box.
    pub limit: usize,
    /// Every term, highest priority first.
    pub terms: Vec<VendorTerm>,
    /// What the player should know (no build, item level from the planner or not...).
    pub notes: Vec<String>,
    /// `notes` as codes for the UI's language, in the same order.
    #[serde(default)]
    pub note_texts: Vec<crate::Text>,
}

/// A base the build would craft on, for the "Good crafting bases" search and the verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftBase {
    /// The build slot (canonical name).
    pub slot: String,
    pub base_type: String,
    pub item_class: Option<String>,
    /// Lowest item level that can roll the tiers the build wants there, from the crafting
    /// planner; `None` when the crafting data is not loaded or has no mod for the stats.
    pub min_item_level: Option<u32>,
}

/// What the verdict says about the checked item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictKind {
    /// Better than the build's item in a slot, by the upgrades' stat comparison.
    Upgrade,
    /// Not the build's item, but with most of the stats the build wants in a slot (a
    /// stopgap while levelling).
    Useful,
    /// The build's base for a slot, normal or magic, at an item level that can roll the
    /// wanted tiers.
    CraftingBase,
    NotUseful,
}

/// The "For your build" line of the price view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildVerdict {
    pub kind: VerdictKind,
    /// The slot it is for, when there is one.
    pub slot: Option<String>,
    /// One line, in English.
    pub reason: String,
    /// `reason` as a code for the UI's language.
    #[serde(default)]
    pub reason_text: Option<crate::Text>,
}
