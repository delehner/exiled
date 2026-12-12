//! A Path of Building (PoE 2) build → the Path of Exile 2 in-game Build Planner's `.build`
//! file (GGG's format, "Build Planner (PoE2 only)", version 1, at
//! <https://www.pathofexile.com/developer/docs/game>).
//!
//! The mapping is ported from Path of Building Community's PoE 2 exporter,
//! `src/Modules/BuildExportPoE2.lua` in
//! <https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2> (MIT License,
//! Copyright (c) 2016 David Gowor; see `NOTICE`): which passives, skills and slots are
//! written, the weapon set of a passive, the active gem of a skill group and its supports,
//! the "Level N, Q% Quality" hint, the item hint and the slot map. No PoB data is used: the
//! ids come from Grinding Gear Games' own data (the passive tree export for passives, the
//! game's tables for gems, ascendancies, inventories and unique names; [`data`]).
//!
//! Pure: no I/O and no network. The shell reads the data from its cache and writes the
//! file only where the player confirms a Save dialog.

pub mod convert;
pub mod data;
pub mod file_name;

pub use convert::{
    BuildFile, Export, FilePassive, FileSkill, FileSlot, FileSupport, Report, TreePassive, export,
};
pub use data::{DataError, ExportData, Manifest};
pub use file_name::{EXTENSION, file_name, safe_file_stem};
