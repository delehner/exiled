//! A league folder of `data/` (`data/<league>/`) into a [`Dataset`].
//!
//! Layout (`docs/research/crafting-data.md`, section 3.3):
//!
//! | File | Written by | Holds |
//! |---|---|---|
//! | `manifest.json` | `cargo xtask crafting-data` | league, game version, sources and pins, attribution |
//! | `bases.json` | xtask | item classes and bases with their tags |
//! | `mods.json` | xtask | mods (regular, crafted, desecrated) with groups, type, tier, level, stats, weights |
//! | `pools.json` | xtask | per class: mod types and their tiers (an index for people and checks) |
//! | `rules.json` | by hand | affix caps (per class too), crafted/desecrated limits, operations |
//! | `currencies.json` | by hand | each currency: the operation it runs and its minimum mod level |
//! | `essences.json` | by hand / extraction | each essence: the operation and its mod per item kind |
//! | `omens.json` | by hand (optional) | each crafting omen: the currencies it alters and how |
//! | `weights.json` | optional | our own observed weights (`crate::weights::WeightsFile`) |
//!
//! The engine gets every mod with its kind (regular, crafted, desecrated), the
//! crafted/desecrated limits (`Dataset::limits`) and the per-class caps
//! (`ItemClass::rarities`), and the crafting omens of `omens.json` (`Dataset::omens`; none
//! when the file is missing).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::data::{
    Affix, Base, CostItem, Dataset, Effect, GuaranteedMod, ItemClass, Limits, MethodDef, ModDef,
    ModKind, OmenDef, RarityLimits, Requires, SCHEMA_VERSION, SpawnWeight, StatRange,
};

/// Why a league folder could not be loaded: which file and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    pub file: String,
    pub message: String,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for LoadError {}

fn err(file: &str, message: impl Into<String>) -> LoadError {
    LoadError {
        file: file.to_string(),
        message: message.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub league: String,
    pub game_version: String,
    pub extracted: String,
    pub sources: Vec<Source>,
    pub attribution: String,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub pin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BasesFile {
    classes: Vec<FileClass>,
    bases: Vec<FileBase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileClass {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBase {
    id: String,
    name: String,
    class: String,
    tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModsFile {
    mods: Vec<FileMod>,
}

/// Where a mod comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModDomain {
    Item,
    Crafted,
    Desecrated,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileMod {
    id: String,
    #[serde(default)]
    name: Option<String>,
    text: String,
    affix: Affix,
    domain: ModDomain,
    mod_type: String,
    groups: Vec<String>,
    tier: u32,
    level: u32,
    stats: Vec<FileStat>,
    weights: Vec<SpawnWeight>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileStat {
    id: String,
    min: i64,
    max: i64,
}

/// `rules.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub source: String,
    pub since: String,
    pub rarities: RarityLimits,
    /// Affix caps for classes that differ (jewels: 2+2), into `ItemClass::rarities`.
    #[serde(default)]
    pub class_limits: BTreeMap<String, RarityLimits>,
    /// Where each per-class cap comes from (a note per class of `class_limits`, hand-written).
    #[serde(default)]
    pub class_limits_sources: BTreeMap<String, String>,
    /// Methods (currency ids) a class can't use at all, by class (Fracturing Orb on waystones
    /// and tablets); into `ItemClass::excluded_methods`.
    #[serde(default)]
    pub class_excluded_methods: BTreeMap<String, Vec<String>>,
    /// Where each exclusion comes from (a note per class of `class_excluded_methods`).
    #[serde(default)]
    pub class_excluded_methods_sources: BTreeMap<String, String>,
    /// One crafted and one desecrated mod per item, into `Dataset::limits`.
    #[serde(default)]
    pub limits: Limits,
    pub operations: BTreeMap<String, Operation>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    /// Where the rule comes from (in-game text, patch note).
    pub source: String,
    #[serde(default)]
    pub requires: Requires,
    pub effects: Vec<Effect>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CurrenciesFile {
    #[allow(dead_code)]
    source: String,
    currencies: Vec<FileCurrency>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCurrency {
    id: String,
    name: String,
    op: String,
    #[serde(default)]
    min_mod_level: Option<u32>,
    #[serde(default)]
    cost: Vec<CostItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EssencesFile {
    #[allow(dead_code)]
    source: String,
    essences: Vec<FileEssence>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileEssence {
    id: String,
    name: String,
    /// Operation with an `add_guaranteed` effect; its mods are replaced by `mods`.
    op: String,
    mods: Vec<GuaranteedMod>,
}

/// One league folder, loaded.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OmensFile {
    #[allow(dead_code)]
    source: String,
    omens: Vec<OmenDef>,
}

#[derive(Debug, Clone)]
pub struct League {
    pub manifest: Manifest,
    pub rules: Rules,
    /// What the engine reads ([`crate::Engine::new`]): regular, crafted and desecrated mods
    /// (`ModDef::kind`), the crafted/desecrated limits and per-class caps.
    pub dataset: Dataset,
    /// `pools.json`: class → affix → mod type → mod ids, lowest level first.
    pub pools: BTreeMap<String, BTreeMap<Affix, BTreeMap<String, Vec<String>>>>,
    /// Mod type of every mod (regular and special), by id.
    pub mod_types: BTreeMap<String, String>,
}

/// The contents of a league folder, file by file (`essences`, `omens` and `weights`
/// optional).
pub struct LeagueFiles<'a> {
    pub manifest: &'a str,
    pub bases: &'a str,
    pub mods: &'a str,
    pub pools: &'a str,
    pub rules: &'a str,
    pub currencies: &'a str,
    pub essences: Option<&'a str>,
    pub omens: Option<&'a str>,
}

fn parse<'de, T: Deserialize<'de>>(file: &str, text: &'de str) -> Result<T, LoadError> {
    serde_json::from_str(text).map_err(|e| err(file, e.to_string()))
}

impl League {
    /// Builds the league from the files' text (no I/O; see [`League::load`]).
    pub fn from_files(files: &LeagueFiles<'_>) -> Result<Self, LoadError> {
        let manifest: Manifest = parse("manifest.json", files.manifest)?;
        if manifest.schema_version != SCHEMA_VERSION {
            return Err(err(
                "manifest.json",
                format!(
                    "schema_version {} (this build reads {SCHEMA_VERSION})",
                    manifest.schema_version
                ),
            ));
        }
        if manifest.league.trim().is_empty()
            || manifest.game_version.trim().is_empty()
            || manifest.sources.is_empty()
            || manifest.attribution.trim().is_empty()
        {
            return Err(err(
                "manifest.json",
                "league, game_version, sources and attribution are required",
            ));
        }
        let bases: BasesFile = parse("bases.json", files.bases)?;
        let mods: ModsFile = parse("mods.json", files.mods)?;
        let pools: BTreeMap<String, BTreeMap<Affix, BTreeMap<String, Vec<String>>>> =
            parse("pools.json", files.pools)?;
        let rules: Rules = parse("rules.json", files.rules)?;
        let currencies: CurrenciesFile = parse("currencies.json", files.currencies)?;
        let essences: EssencesFile = match files.essences {
            Some(text) => parse("essences.json", text)?,
            None => EssencesFile {
                source: String::new(),
                essences: Vec::new(),
            },
        };
        let omens: Vec<OmenDef> = match files.omens {
            Some(text) => parse::<OmensFile>("omens.json", text)?.omens,
            None => Vec::new(),
        };

        for class in rules.class_excluded_methods.keys() {
            if !bases.classes.iter().any(|c| &c.id == class) {
                return Err(err(
                    "rules.json",
                    format!("class_excluded_methods: unknown class `{class}`"),
                ));
            }
            if rules
                .class_excluded_methods_sources
                .get(class)
                .is_none_or(|s| s.trim().is_empty())
            {
                return Err(err(
                    "rules.json",
                    format!("class_excluded_methods: `{class}` needs a source note"),
                ));
            }
        }
        for class in rules.class_limits.keys() {
            if !bases.classes.iter().any(|c| &c.id == class) {
                return Err(err(
                    "rules.json",
                    format!("class_limits: unknown class `{class}`"),
                ));
            }
        }

        let mut all_mods = Vec::new();
        let mut mod_types = BTreeMap::new();
        for m in mods.mods {
            let mut stats = Vec::with_capacity(m.stats.len());
            for s in m.stats {
                let narrow = |v: i64| {
                    i32::try_from(v).map_err(|_| {
                        err(
                            "mods.json",
                            format!("mod `{}`: stat `{}` out of range", m.id, s.id),
                        )
                    })
                };
                stats.push(StatRange {
                    min: narrow(s.min)?,
                    max: narrow(s.max)?,
                    id: s.id.clone(),
                });
            }
            mod_types.insert(m.id.clone(), m.mod_type.clone());
            let def = ModDef {
                id: m.id,
                name: m.name,
                text: m.text,
                affix: m.affix,
                groups: m.groups,
                tier: m.tier,
                level: m.level,
                stats,
                weights: m.weights,
                kind: match m.domain {
                    ModDomain::Item => ModKind::Regular,
                    ModDomain::Crafted => ModKind::Crafted,
                    ModDomain::Desecrated => ModKind::Desecrated,
                },
                tags: m.tags,
            };
            all_mods.push(def);
        }

        let op = |file: &str, name: &str| -> Result<&Operation, LoadError> {
            rules
                .operations
                .get(name)
                .ok_or_else(|| err(file, format!("unknown operation `{name}`")))
        };
        let mut methods = Vec::new();
        for c in currencies.currencies {
            let o = op("currencies.json", &c.op)?;
            let effects = o
                .effects
                .iter()
                .map(|e| match (e, c.min_mod_level) {
                    (Effect::AddRandom { .. }, Some(level)) => {
                        let mut e = e.clone();
                        if let Effect::AddRandom { min_mod_level, .. } = &mut e {
                            *min_mod_level = level;
                        }
                        e
                    }
                    (other, _) => other.clone(),
                })
                .collect::<Vec<_>>();
            if effects
                .iter()
                .any(|e| matches!(e, Effect::AddGuaranteed { mods } if mods.is_empty()))
            {
                return Err(err(
                    "currencies.json",
                    format!("`{}`: operation `{}` needs an essence's mods", c.id, c.op),
                ));
            }
            methods.push(MethodDef {
                id: c.id,
                name: c.name,
                cost: c.cost,
                requires: o.requires.clone(),
                effects,
            });
        }
        for e in essences.essences {
            let o = op("essences.json", &e.op)?;
            let mut has_guaranteed = false;
            let effects = o
                .effects
                .iter()
                .map(|x| match x {
                    Effect::AddGuaranteed { .. } => {
                        has_guaranteed = true;
                        Effect::AddGuaranteed {
                            mods: e.mods.clone(),
                        }
                    }
                    other => other.clone(),
                })
                .collect();
            if !has_guaranteed {
                return Err(err(
                    "essences.json",
                    format!("`{}`: operation `{}` adds no guaranteed mod", e.id, e.op),
                ));
            }
            methods.push(MethodDef {
                id: e.id,
                name: e.name,
                cost: Vec::new(),
                requires: o.requires.clone(),
                effects,
            });
        }

        for o in &omens {
            if let Some(m) = o
                .applies_to
                .iter()
                .find(|m| !methods.iter().any(|x| &x.id == *m))
            {
                return Err(err(
                    "omens.json",
                    format!("`{}`: unknown currency `{m}`", o.id),
                ));
            }
        }

        for (class, ids) in &rules.class_excluded_methods {
            if let Some(id) = ids.iter().find(|id| !methods.iter().any(|m| &m.id == *id)) {
                return Err(err(
                    "rules.json",
                    format!("class_excluded_methods: `{class}`: unknown currency `{id}`"),
                ));
            }
        }

        let dataset = Dataset {
            schema_version: SCHEMA_VERSION,
            source: format!(
                "{} (game {}, extracted {}; {}); rules hand-written since {}",
                manifest
                    .sources
                    .iter()
                    .map(|s| format!("{} @ {}", s.name, s.pin))
                    .collect::<Vec<_>>()
                    .join(", "),
                manifest.game_version,
                manifest.extracted,
                manifest.attribution,
                rules.since
            ),
            league: manifest.league.clone(),
            rarities: rules.rarities,
            classes: bases
                .classes
                .into_iter()
                .map(|c| ItemClass {
                    rarities: rules.class_limits.get(&c.id).copied(),
                    excluded_methods: rules
                        .class_excluded_methods
                        .get(&c.id)
                        .cloned()
                        .unwrap_or_default(),
                    id: c.id,
                    name: c.name,
                    tags: Vec::new(),
                })
                .collect(),
            bases: bases
                .bases
                .into_iter()
                .map(|b| Base {
                    id: b.id,
                    name: b.name,
                    class: b.class,
                    tags: b.tags,
                })
                .collect(),
            mods: all_mods,
            methods,
            omens,
            limits: rules.limits,
        };
        Ok(Self {
            manifest,
            rules,
            dataset,
            pools,
            mod_types,
        })
    }

    /// Reads `dir` (one league folder).
    pub fn load(dir: &Path) -> Result<Self, LoadError> {
        let read = |name: &str| {
            std::fs::read_to_string(dir.join(name))
                .map_err(|e| err(name, format!("reading {}: {e}", dir.join(name).display())))
        };
        let optional = |name: &str| match std::fs::read_to_string(dir.join(name)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(name, e.to_string())),
        };
        let essences = optional("essences.json")?;
        let omens = optional("omens.json")?;
        let (manifest, bases, mods, pools, rules, currencies) = (
            read("manifest.json")?,
            read("bases.json")?,
            read("mods.json")?,
            read("pools.json")?,
            read("rules.json")?,
            read("currencies.json")?,
        );
        Self::from_files(&LeagueFiles {
            manifest: &manifest,
            bases: &bases,
            mods: &mods,
            pools: &pools,
            rules: &rules,
            currencies: &currencies,
            essences: essences.as_deref(),
            omens: omens.as_deref(),
        })
    }

    /// The league folders under `data_root`, sorted: every directory whose `manifest.json`
    /// names a league. Other game data shares `data/` (the build guide's
    /// `data/passive-tree/` has a manifest of its own, without a league) and is skipped.
    pub fn folders(data_root: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(data_root)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| is_league_folder(p))
            .collect();
        out.sort();
        Ok(out)
    }
}

/// Whether `dir` holds a league: its `manifest.json` is a JSON object with a `league`
/// field. A manifest that does not parse still counts, so a broken league folder fails
/// loudly in `League::load` instead of being skipped.
fn is_league_folder(dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(dir.join("manifest.json")) else {
        return false;
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) => value.get("league").is_some(),
        Err(_) => true,
    }
}
