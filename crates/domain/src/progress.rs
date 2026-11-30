//! Where the character is, from the game log (`Client.txt`).
//!
//! Policy (CLAUDE.md, game log): read only while the player has the setting on, and
//! **nothing from the log leaves the machine**. So this type feeds local features (the
//! guide position, the level hint for upgrades) and is never part of an agent tool output
//! or of what is sent to an LLM provider (see [`crate::tools`]). The character name is
//! left out on purpose: no feature needs it.

use serde::{Deserialize, Serialize};

/// The character's progress, as far as the log shows it. Every field is optional: the log
/// may be off, missing or not have shown a level up yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterProgress {
    /// Class from the last level-up line (e.g. "Monk").
    pub class: Option<String>,
    pub level: Option<u32>,
    /// Display name of the last area entered.
    pub area: Option<String>,
    /// Monster level of the last generated area.
    pub area_level: Option<u32>,
}
