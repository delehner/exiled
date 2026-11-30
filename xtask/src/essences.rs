//! Essences from the game's own tables (`Essences`, `EssenceMods`,
//! `EssenceTargetItemCategories`, with `BaseItemTypes`, `ItemClasses` and `Mods` to resolve
//! rows), which the RePoE export lacks (`docs/research/crafting-data.md`, 3.1).
//!
//! The tables are exported with [`pathofexile-dat`](https://github.com/SnosMe/poe-dat-viewer)
//! (MIT) from GGG's patch CDN for the league's pinned game version (`dat_patch` in
//! `league.json`), into the xtask cache: the exact tool tree of `xtask/dat/package-lock.json` (`npm ci
//! --ignore-scripts`, then `npx --no-install pathofexile-dat`) run in `<cache>/dat/<patch>/`
//! with `xtask/dat/config.json`; the exported tables must match the SHA-256 pins of
//! `league.json` (`dat_tables`). Nothing of it is committed; only the
//! resulting `data/<league>/essences.json` goes into the published bundle.
//!
//! Each essence becomes one method: `essence` (magic → rare with its mod) or
//! `perfect_essence` (remove a random mod, add its mod), with one guaranteed mod per item
//! class it targets. The class is matched by the tags every base of that class shares (most
//! specific first). Essences with a random outcome (corrupted ones: `OutcomeMods`) and rows
//! without a mod are left out.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use serde_json::Value;

/// `pathofexile-dat` version the export runs (dev-only; MIT).
pub const DAT_TOOL: &str = "pathofexile-dat@16.0.1";

/// The tables `config.json` asks for.
pub const TABLES: [&str; 6] = [
    "Essences",
    "EssenceMods",
    "EssenceTargetItemCategories",
    "BaseItemTypes",
    "ItemClasses",
    "Mods",
];

#[derive(Serialize)]
pub struct EssencesFile {
    pub source: String,
    pub essences: Vec<EssenceOut>,
}

#[derive(Serialize)]
pub struct EssenceOut {
    pub id: String,
    pub name: String,
    pub op: String,
    pub mods: Vec<GuaranteedOut>,
}

#[derive(Serialize, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GuaranteedOut {
    pub tags: Vec<String>,
    #[serde(rename = "mod")]
    pub mod_id: String,
}

/// Exports the tables for `patch` into `<cache>/dat/<patch>/tables/English/` (once: an
/// existing export is reused) and returns that folder. Runs `npx` with an argument list,
/// never through a shell, and checks its exit status.
pub fn export(cache: &Path, patch: &str) -> Result<PathBuf, String> {
    if patch.is_empty() || !patch.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("bad dat_patch `{patch}`"));
    }
    let dir = cache.join("dat").join(patch);
    let tables = dir.join("tables").join("English");
    if TABLES
        .iter()
        .all(|t| tables.join(format!("{t}.json")).is_file())
    {
        return Ok(tables);
    }
    fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let template = crate::workspace().join("xtask/dat/config.json");
    let mut config: Value = serde_json::from_str(
        &fs::read_to_string(&template)
            .map_err(|e| format!("reading {}: {e}", template.display()))?,
    )
    .map_err(|e| format!("{}: {e}", template.display()))?;
    config["patch"] = Value::String(patch.to_string());
    fs::write(
        dir.join("config.json"),
        serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("writing config.json: {e}"))?;
    eprintln!("exporting the essence tables of {patch} with {DAT_TOOL} (GGG patch CDN)");
    run_dat_tool(&dir)?;
    Ok(tables)
}

/// The essence tables whose SHA-256 `league.json` pins per `dat_patch` (`dat_tables`).
pub const PINNED_TABLES: [&str; 3] = ["Essences", "EssenceMods", "EssenceTargetItemCategories"];

/// Runs the pinned `pathofexile-dat` in `dir` (which holds its `config.json`): installs the
/// exact tool tree of `xtask/dat/package-lock.json` there (`npm ci --ignore-scripts`), then
/// runs it from that tree only (`npx --no-install`). Argument lists, never a shell; each
/// exit status checked.
pub fn run_dat_tool(dir: &Path) -> Result<(), String> {
    let pinned = crate::workspace().join("xtask/dat");
    for f in ["package.json", "package-lock.json"] {
        fs::copy(pinned.join(f), dir.join(f))
            .map_err(|e| format!("copying xtask/dat/{f} to {}: {e}", dir.display()))?;
    }
    let run = |program: &str, args: &[&str]| -> Result<(), String> {
        let status = Command::new(program)
            .args(args)
            .current_dir(dir)
            .status()
            .map_err(|e| format!("running {program} {}: {e}", args.join(" ")))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{program} {} failed ({status})", args.join(" ")))
        }
    };
    run(
        "npm",
        &["ci", "--ignore-scripts", "--no-audit", "--no-fund"],
    )?;
    run("npx", &["--no-install", "pathofexile-dat"])
}

/// Checks the exported essence tables in `dir` against the SHA-256 pins of `league.json`
/// (`dat_tables`): a different tool, schema or game file changes them, and the build fails
/// instead of publishing essences read with the wrong columns.
pub fn verify_tables(dir: &Path, pins: &BTreeMap<String, String>) -> Result<(), String> {
    for name in PINNED_TABLES {
        let pin = pins.get(name).ok_or_else(|| {
            format!("league.json: dat_tables has no SHA-256 for {name} (pin the export)")
        })?;
        let path = dir.join(format!("{name}.json"));
        let bytes = fs::read(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
        let got = crafting::remote::sha256_hex(&bytes);
        if &got != pin {
            return Err(format!(
                "{}: SHA-256 {got}, league.json pins {pin} (tool, schema or game files changed: \
                 check the export, then update dat_tables)",
                path.display()
            ));
        }
    }
    Ok(())
}

fn table(dir: &Path, name: &str) -> Result<Vec<Value>, String> {
    let path = dir.join(format!("{name}.json"));
    let text = fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    match serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))? {
        Value::Array(rows) => Ok(rows),
        _ => Err(format!("{}: not an array of rows", path.display())),
    }
}

/// Row index (a `foreignrow`) of `column`, when set.
fn row(v: &Value, column: &str) -> Option<usize> {
    v[column].as_u64().and_then(|n| usize::try_from(n).ok())
}

/// String column of row `i` of `rows`.
fn text_of<'a>(rows: &'a [Value], i: usize, column: &str) -> Option<&'a str> {
    rows.get(i)?[column].as_str().filter(|s| !s.is_empty())
}

/// The family of a plain essence id (`currency[lesser|greater|perfect]essence<family>[n]`,
/// e.g. `currencygreateressencelife` → `life`); `None` for the other rows of the table (the
/// corrupted essences `currencycorruptedessence…`, the Verisium Alloys).
fn plain_family(id: &str) -> Option<&str> {
    let rest = id.strip_prefix("currency")?;
    let rest = ["lesser", "greater", "perfect"]
        .iter()
        .find_map(|v| rest.strip_prefix(v))
        .unwrap_or(rest);
    let family = rest
        .strip_prefix("essence")?
        .trim_end_matches(|c: char| c.is_ascii_digit());
    (!family.is_empty() && family.chars().all(|c| c.is_ascii_lowercase())).then_some(family)
}

/// The essences of the exported tables in `dir`, for the kept bases (`(class, tags)`) and
/// mods (`known` ids). Also returns the guaranteed mods, which the mod list must keep even
/// though they never roll at random.
pub fn convert(
    dir: &Path,
    bases: &[(String, Vec<String>)],
    known: &dyn Fn(&str) -> bool,
    patch: &str,
) -> Result<(EssencesFile, BTreeSet<String>), String> {
    let essences = table(dir, "Essences")?;
    let essence_mods = table(dir, "EssenceMods")?;
    let categories = table(dir, "EssenceTargetItemCategories")?;
    let base_types = table(dir, "BaseItemTypes")?;
    let item_classes = table(dir, "ItemClasses")?;
    let mods = table(dir, "Mods")?;

    // Tags every kept base of a class shares (`default` aside): what picks the class.
    let mut class_tags: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (class, tags) in bases {
        let set: BTreeSet<&str> = tags
            .iter()
            .map(String::as_str)
            .filter(|t| *t != "default")
            .collect();
        class_tags
            .entry(class.as_str())
            .and_modify(|s| *s = s.intersection(&set).copied().collect())
            .or_insert(set);
    }

    let mut by_essence: BTreeMap<usize, BTreeSet<GuaranteedOut>> = BTreeMap::new();
    for em in &essence_mods {
        let (Some(e), Some(cat), Some(m)) = (
            row(em, "Essence"),
            row(em, "TargetItemCategory"),
            row(em, "Mod"),
        ) else {
            continue;
        };
        if em["OutcomeMods"].as_array().is_some_and(|a| !a.is_empty()) {
            continue;
        }
        let Some(mod_id) = text_of(&mods, m, "Id") else {
            continue;
        };
        if !known(mod_id) {
            continue;
        }
        let classes = categories
            .get(cat)
            .and_then(|c| c["ItemClasses"].as_array())
            .cloned()
            .unwrap_or_default();
        for c in classes.iter().filter_map(|c| c.as_u64()) {
            let Some(class) = text_of(&item_classes, c as usize, "Id") else {
                continue;
            };
            let Some(tags) = class_tags.get(class).filter(|t| !t.is_empty()) else {
                continue;
            };
            by_essence.entry(e).or_default().insert(GuaranteedOut {
                tags: tags.iter().map(|t| t.to_string()).collect(),
                mod_id: mod_id.to_string(),
            });
        }
    }

    // How many rows of the table each plain family has.
    let mut families: BTreeMap<String, usize> = BTreeMap::new();
    for ess in &essences {
        let id = row(ess, "BaseItemType")
            .and_then(|b| text_of(&base_types, b, "Id"))
            .map(|id| id.rsplit('/').next().unwrap_or(id).to_ascii_lowercase());
        if let Some(f) = id.as_deref().and_then(plain_family) {
            *families.entry(f.to_string()).or_default() += 1;
        }
    }

    let mut out = Vec::new();
    for (e, list) in by_essence {
        let Some(ess) = essences.get(e) else {
            continue;
        };
        let Some(base) = row(ess, "BaseItemType") else {
            continue;
        };
        let (Some(base_id), Some(name)) = (
            text_of(&base_types, base, "Id"),
            text_of(&base_types, base, "Name"),
        ) else {
            continue;
        };
        let id = base_id
            .rsplit('/')
            .next()
            .unwrap_or(base_id)
            .to_ascii_lowercase();
        // Only the plain essences: a family the table has in several tiers (Lesser, plain,
        // Greater, Perfect). A one-off with a plain-looking id (Hysteria, Delirium in older
        // tables) and the corrupted essences and Verisium Alloys are left out until their
        // use on an item is confirmed.
        if plain_family(&id).is_none_or(|f| families.get(f).copied().unwrap_or(0) < 2) {
            continue;
        }
        let perfect = ess["Perfect"].as_bool().unwrap_or(false);
        let mut mods: Vec<GuaranteedOut> = list.into_iter().collect();
        // Most specific class first: the engine takes the first entry the base matches.
        mods.sort_by(|a, b| b.tags.len().cmp(&a.tags.len()).then(a.cmp(b)));
        out.push(EssenceOut {
            id,
            name: name.to_string(),
            op: if perfect {
                "perfect_essence"
            } else {
                "essence"
            }
            .into(),
            mods,
        });
    }
    // A table layout the export no longer matches yields nothing: fail the build rather
    // than publish a league without essences.
    if !out.iter().any(|e| e.op == "essence") || !out.iter().any(|e| e.op == "perfect_essence") {
        return Err(format!(
            "{}: no essence or no perfect essence for the kept bases (table layout changed?)",
            dir.display()
        ));
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    let needed: BTreeSet<String> = out
        .iter()
        .flat_map(|e| e.mods.iter().map(|m| m.mod_id.clone()))
        .collect();
    Ok((
        EssencesFile {
            source: format!(
                "Generated by cargo xtask from the game tables Essences, EssenceMods and \
                 EssenceTargetItemCategories of {patch} ({DAT_TOOL}, GGG patch CDN); never \
                 committed."
            ),
            essences: out,
        },
        needed,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up export (`xtask/tests/fixtures/dat/`): one normal essence for rings and
    /// crossbows, one perfect, Hysteria (a random outcome, and also a fixed mod under a
    /// plain-looking id, `CurrencyEssenceHysteria`), a row without a mod and one with a mod
    /// the league doesn't keep, a Verisium Alloy and a corrupted essence with a fixed mod
    /// (all left out but the first two).
    #[test]
    fn converts_the_tables_into_essence_methods() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dat");
        let bases = vec![
            ("Ring".to_string(), vec!["ring".into(), "default".into()]),
            (
                "Crossbow".to_string(),
                vec!["crossbow".into(), "weapon".into(), "default".into()],
            ),
            (
                "Crossbow".to_string(),
                vec!["crossbow".into(), "weapon".into(), "cannon".into()],
            ),
        ];
        let known = |id: &str| id != "NotKept";
        let (file, needed) = convert(&dir, &bases, &known, "0.5.5.10").unwrap();

        let ids: Vec<&str> = file.essences.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["currencyessencelife2", "currencyessencelife4"]);
        let body = &file.essences[0];
        assert_eq!(body.name, "Essence of the Body");
        assert_eq!(body.op, "essence");
        // Crossbow tags are the ones every crossbow base shares, and come first (more).
        assert_eq!(body.mods[0].tags, ["crossbow", "weapon"]);
        assert_eq!(body.mods[1].tags, ["ring"]);
        assert!(body.mods.iter().all(|m| m.mod_id == "EssenceLife2"));
        let perfect = &file.essences[1];
        assert_eq!(perfect.op, "perfect_essence");
        assert_eq!(perfect.mods.len(), 1, "the mod not kept is left out");
        assert_eq!(
            needed.into_iter().collect::<Vec<_>>(),
            ["EssenceLife2", "EssenceLife4"]
        );
    }

    /// The pin in the message and the lockfile's are the same version.
    #[test]
    fn the_tool_pin_matches_the_lockfile() {
        let lock: Value = serde_json::from_str(include_str!("../dat/package-lock.json")).unwrap();
        let version = lock["packages"]["node_modules/pathofexile-dat"]["version"]
            .as_str()
            .unwrap();
        assert_eq!(DAT_TOOL, format!("pathofexile-dat@{version}"));
        let package: Value = serde_json::from_str(include_str!("../dat/package.json")).unwrap();
        assert_eq!(package["dependencies"]["pathofexile-dat"], version);
    }

    #[test]
    fn exported_tables_must_match_their_pins() {
        let dat = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dat");
        let pin = |name: &str| {
            crafting::remote::sha256_hex(&fs::read(dat.join(format!("{name}.json"))).unwrap())
        };
        let mut pins: BTreeMap<String, String> = PINNED_TABLES
            .iter()
            .map(|n| (n.to_string(), pin(n)))
            .collect();
        assert!(verify_tables(&dat, &pins).is_ok());
        pins.insert("EssenceMods".into(), "0".repeat(64));
        assert!(
            verify_tables(&dat, &pins)
                .unwrap_err()
                .contains("EssenceMods")
        );
        pins.remove("Essences");
        assert!(
            verify_tables(&dat, &pins).is_err(),
            "a missing pin fails too"
        );
    }

    #[test]
    fn plain_families_are_told_apart() {
        assert_eq!(plain_family("currencyessencelife2"), Some("life"));
        assert_eq!(
            plain_family("currencygreateressencecoldresist"),
            Some("coldresist")
        );
        assert_eq!(plain_family("currencyperfectessencespeed"), Some("speed"));
        assert_eq!(plain_family("currencyessencehysteria"), Some("hysteria"));
        assert_eq!(plain_family("currencycorruptedessencebreach"), None);
        assert_eq!(plain_family("currencyverisiumalloy3"), None);
        assert_eq!(plain_family("currencyessence"), None);
    }

    #[test]
    fn missing_tables_and_bad_patches_are_errors() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/no-such-dir");
        assert!(convert(&dir, &[], &|_| true, "0.5.5.10").is_err());
        // Tables that yield no essence for the kept bases fail instead of publishing none.
        let dat = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dat");
        let bases = vec![("Ring".to_string(), vec!["ring".to_string()])];
        assert!(convert(&dat, &bases, &|_| false, "0.5.5.10").is_err());
        assert!(export(&dir, "0.5;rm").is_err());
    }
}
