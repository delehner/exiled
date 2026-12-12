//! Reads the Path of Exile 2 game log (`Client.txt`) and turns it into typed events.
//!
//! Policy (see CLAUDE.md and `docs/research/policies-and-data-sources.md`, section 1):
//! reading the game log continuously is allowed as long as the player knows what is read,
//! so the app only starts a watcher when the player turned it on. This crate only ever
//! reads: the file is opened with shared read access (never locked, written or truncated),
//! reopened on each poll so no handle is kept between polls, and nothing here sends input
//! to the game. It only surfaces what the log already shows the player.
//!
//! - [`parse_line`]: one log line → [`Event`] (level up, zone entered, area generated,
//!   character select, passive skill allocated or unallocated).
//! - [`Tailer`]: follows the file from its end, handling truncation and replacement.
//! - [`Identity`]: which character is the player's own (level-ups, party members, the
//!   zone the login starts in, the player's answer).
//! - [`LogWatcher`]: tailer + parser + current [`Progress`].
//! - [`spawn`]: polls a [`LogWatcher`] on a background thread until the handle is dropped.
//! - [`discover`]: default `Client.txt` locations for Steam and standalone installs.
//!
//! Pure Rust, no Tauri, no async runtime.

mod discover;
mod identity;
mod parse;
mod tail;
mod watch;

pub use discover::{candidates, discover, steam_library_paths};
pub use identity::{
    Candidate, HELD_MAX, Hint, Identity, KnownCharacter, OwnCharacter, Source, Verdict, base_class,
    pick_class, player_tag, same_base_class, surely_same_base_class,
};
pub use parse::{Event, parse_line};
pub use tail::{TailOptions, Tailer};
pub use watch::{
    FALLBACK_POLL, LogWatcher, Progress, Sleep, Snapshot, Waiter, WatchHandle, WatchStatus, spawn,
    spawn_with_events, spawn_with_waiter,
};
