//! Loot filters for Path of Exile 2 (change `loot-filter`): a lossless parser for the
//! filter syntax, the blocks exiled adds for a build and its prices, and the composer
//! that puts them in front of a copy of the player's filter. Pure Rust: no Tauri, no
//! network, and no writes: the only file access is [`store`], a read-only, bounded look at
//! the player's filter folder; the shell downloads NeverSink's filter ([`neversink`] has
//! the pinned hashes) and saves the result through the Save dialog (`src-tauri/src/filter.rs`).
//!
//! - [`Document`]: every line of a filter kept as read (comments, blank lines, line
//!   endings, unknown syntax), grouped in text, [`Block`]s and imports; `to_text` gives
//!   back the same bytes.
//! - [`generate`]: [`Generated`] blocks from a [`domain::BuildProfile`] and [`Prices`]
//!   (the build's bases and classes, price tiers, an optional conservative hide block).
//! - [`compose`]: header + generated blocks + a copy of the original (or an `Import` of
//!   it), checked by reading the result back before it is offered.
//!
//! The original filter is never modified: the result is a new text.

mod classes;
mod compose;
mod document;
mod generate;
mod info;
mod known;
pub mod neversink;
pub mod store;
mod syntax;

pub use classes::{POE2_ITEM_CLASSES, poe2_class};
pub use compose::{
    ComposeError, Issue, Meta, Mode, OUTPUT_PREFIX, compose, output_file_name, utc_date, validate,
};
pub use document::{Block, Document, Item, MAX_BYTES, ParseError};
pub use generate::{
    EQUIPMENT_CLASSES, Generated, GeneratedBlock, Options, Prices, Reason, Thresholds, Warning,
    WarningCode, generate,
};
pub use info::{FilterInfo, info};
pub use known::{BUILTIN_CLASSES, Known, TextIssue, check_text};
pub use syntax::{ACTIONS, BlockKind, CONDITIONS, Import, Line, Rule};
