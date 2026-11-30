//! Where the character is, from the game log (`Client.txt`).
//!
//! Policy (CLAUDE.md, game log): read only while the player has the setting on, and
//! nothing from the log leaves the machine, except this: when the player also turned on
//! "Share level and zone with the AI provider" (off by default), the agent may send these
//! fields (level, class/ascendancy, zone, area level) to the provider the player chose,
//! only through a [`crate::tools::ProgressPermit`]. The character name is left out on
//! purpose, so it can never be sent.

use serde::{Deserialize, Serialize};

/// The character's progress, as far as the log shows it. Every field is optional: the log
/// may be off, missing or not have shown a level up yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterProgress {
    /// Class or ascendancy from the last level-up line (e.g. "Monk", "Invoker").
    pub class: Option<String>,
    pub level: Option<u32>,
    /// Display name of the last area entered.
    pub area: Option<String>,
    /// Monster level of the last generated area.
    pub area_level: Option<u32>,
}
