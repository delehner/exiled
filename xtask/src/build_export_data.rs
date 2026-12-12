//! `cargo xtask build-export-data`: the game ids the Build Planner export checks against
//! (`build_export::data`), from the game's own tables of one patch.
//!
//! Exports `SkillGems`, `GemEffects`, `GrantedEffects`, `BaseItemTypes`, `Ascendancy`,
//! `Inventories` and `Words` (English) of the patch with the pinned `pathofexile-dat`
//! (GGG's patch CDN; Node needed), or reads an existing export (`--dat <tables dir>`), and
//! writes `build-export-<patch>-<sha12>.json` into `--out`. Without `--check` it also
//! writes `data/build-export/manifest.json` (commit it); with `--check` the file must match
//! the committed manifest byte for byte (the workflows publish only that). The file is game
//! data: never committed (`data/NOTICE`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use build_export::data::{Ascendancy, ExportData, Gem, Manifest, SCHEMA_VERSION, sha256_hex};
use serde_json::Value;

use crate::essences::{DAT_TOOL, run_dat_tool};

const MANIFEST: &str = "data/build-export/manifest.json";

/// `Words.Wordlist` of unique item names (`UNIQUE_ITEM`, 1-based in the schema's
/// `Wordlists` enumeration).
const UNIQUE_ITEM_WORDLIST: u64 = 6;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut out = None;
    let mut patch = None;
    let mut dat = None;
    let mut check = false;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value()?)),
            "--patch" => patch = Some(value()?),
            "--dat" => dat = Some(value()?),
            "--check" => check = true,
            _ => return Err(format!("unknown flag {flag}\n{}", crate::USAGE)),
        }
    }
    let out = out.ok_or("--out is required")?;
    let manifest_path = crate::workspace().join(MANIFEST);
    let pinned = fs::read_to_string(&manifest_path)
        .ok()
        .map(|t| Manifest::from_json(&t).map_err(|e| format!("{MANIFEST}: {e}")))
        .transpose()?;
    let patch = match (patch, &pinned) {
        (Some(p), _) => p,
        (None, Some(m)) => m.game_version.clone(),
        (None, None) => return Err("--patch is required (no manifest yet)".into()),
    };
    if patch.is_empty() || !patch.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("bad patch `{patch}`"));
    }
    let tables = match dat.as_deref() {
        None | Some("fetch") => export_tables(&patch)?,
        Some(dir) => PathBuf::from(dir),
    };
    let data = build(&tables, &patch)?;
    let bytes = data.to_bytes().map_err(|e| e.to_string())?;
    let sha = sha256_hex(&bytes);
    let manifest = Manifest {
        schema: SCHEMA_VERSION,
        game_version: patch.clone(),
        dat_tool: DAT_TOOL.to_string(),
        file: format!("build-export-{patch}-{}.json", &sha[..12]),
        sha256: sha,
        size: bytes.len() as u64,
    };
    fs::create_dir_all(&out).map_err(|e| format!("creating {}: {e}", out.display()))?;
    let file = out.join(&manifest.file);
    fs::write(&file, &bytes).map_err(|e| format!("writing {}: {e}", file.display()))?;
    eprintln!(
        "{}: {} gems, {} ascendancies, {} inventories, {} unique names",
        file.display(),
        data.gems.len(),
        data.ascendancies.len(),
        data.inventories.len(),
        data.unique_names.len()
    );
    if check {
        let pinned = pinned.ok_or_else(|| format!("--check needs {MANIFEST}"))?;
        if pinned != manifest {
            return Err(format!(
                "the generated file does not match {MANIFEST} (got {} {}, pinned {} {}): \
                 tool, schema or game files changed",
                manifest.file, manifest.sha256, pinned.file, pinned.sha256
            ));
        }
        eprintln!("matches {MANIFEST}");
    } else {
        let mut text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        text.push('\n');
        fs::write(&manifest_path, text)
            .map_err(|e| format!("writing {}: {e}", manifest_path.display()))?;
        eprintln!("wrote {MANIFEST}");
    }
    Ok(())
}

/// Exports the tables into `<cache>/dat/<patch>/build-export/tables/English/` (reused when
/// already there).
fn export_tables(patch: &str) -> Result<PathBuf, String> {
    let cache = crate::default_cache()?
        .parent()
        .map(Path::to_path_buf)
        .ok_or("no cache dir")?;
    let dir = cache.join("dat").join(patch).join("build-export");
    let tables = dir.join("tables").join("English");
    let names = [
        "SkillGems",
        "GemEffects",
        "GrantedEffects",
        "BaseItemTypes",
        "Ascendancy",
        "Inventories",
        "Words",
    ];
    if names
        .iter()
        .all(|t| tables.join(format!("{t}.json")).is_file())
    {
        return Ok(tables);
    }
    fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let config = serde_json::json!({
        "patch": patch,
        "translations": ["English"],
        "tables": [
            { "name": "SkillGems", "columns": ["BaseItemType", "GemEffects"] },
            { "name": "GemEffects", "columns": ["Id", "GrantedEffect"] },
            { "name": "GrantedEffects", "columns": ["Id"] },
            { "name": "BaseItemTypes", "columns": ["Id", "Name"] },
            { "name": "Ascendancy", "columns": ["Id", "Name", "Disabled"] },
            { "name": "Inventories", "columns": ["Id"] },
            { "name": "Words", "columns": ["Wordlist", "Text"] }
        ]
    });
    fs::write(
        dir.join("config.json"),
        serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("writing config.json: {e}"))?;
    eprintln!(
        "exporting the gem, ascendancy, inventory and word tables of {patch} with {DAT_TOOL} (GGG patch CDN)"
    );
    run_dat_tool(&dir)?;
    Ok(tables)
}

fn rows(dir: &Path, table: &str) -> Result<Vec<Value>, String> {
    match crate::read_json(&dir.join(format!("{table}.json")))? {
        Value::Array(rows) => Ok(rows),
        _ => Err(format!("{table}.json is not a list of rows")),
    }
}

fn str_at<'a>(rows: &'a [Value], index: Option<u64>, column: &str) -> Option<&'a str> {
    rows.get(usize::try_from(index?).ok()?)?[column]
        .as_str()
        .filter(|s| !s.is_empty())
}

/// The tables → [`ExportData`], sorted for a stable hash.
fn build(dir: &Path, patch: &str) -> Result<ExportData, String> {
    let skill_gems = rows(dir, "SkillGems")?;
    let gem_effects = rows(dir, "GemEffects")?;
    let granted = rows(dir, "GrantedEffects")?;
    let bases = rows(dir, "BaseItemTypes")?;

    let mut gems: BTreeMap<String, Gem> = BTreeMap::new();
    for row in &skill_gems {
        let Some(id) = str_at(&bases, row["BaseItemType"].as_u64(), "Id") else {
            continue;
        };
        let name = str_at(&bases, row["BaseItemType"].as_u64(), "Name").unwrap_or_default();
        let mut effects = BTreeSet::new();
        for effect in row["GemEffects"].as_array().into_iter().flatten() {
            let Some(gem_effect) = effect.as_u64().and_then(|i| gem_effects.get(i as usize)) else {
                continue;
            };
            if let Some(g) = str_at(&granted, gem_effect["GrantedEffect"].as_u64(), "Id") {
                effects.insert(g.to_string());
            }
        }
        let gem = gems.entry(id.to_string()).or_insert_with(|| Gem {
            id: id.to_string(),
            name: name.to_string(),
            effects: Vec::new(),
        });
        gem.effects.extend(effects);
        gem.effects.sort();
        gem.effects.dedup();
    }
    if gems.len() < 100 {
        return Err(format!(
            "only {} gems in SkillGems: wrong columns?",
            gems.len()
        ));
    }

    let mut ascendancies: Vec<Ascendancy> = rows(dir, "Ascendancy")?
        .iter()
        .filter(|r| r["Disabled"].as_bool() != Some(true))
        .filter_map(|r| {
            let id = r["Id"].as_str().filter(|s| !s.is_empty())?;
            let name = r["Name"].as_str().filter(|s| !s.is_empty())?;
            // Unused rows are named "[DNT-UNUSED] ...".
            (!name.starts_with('[')).then(|| Ascendancy {
                id: id.to_string(),
                name: name.to_string(),
            })
        })
        .collect();
    ascendancies.sort_by(|a, b| a.id.cmp(&b.id));

    let inventories: BTreeSet<String> = rows(dir, "Inventories")?
        .iter()
        .filter_map(|r| r["Id"].as_str().filter(|s| !s.is_empty()))
        .map(str::to_string)
        .collect();
    let unique_names: BTreeSet<String> = rows(dir, "Words")?
        .iter()
        .filter(|r| r["Wordlist"].as_u64() == Some(UNIQUE_ITEM_WORDLIST))
        .filter_map(|r| r["Text"].as_str().filter(|s| !s.is_empty()))
        .map(str::to_string)
        .collect();
    if unique_names.len() < 100 {
        return Err(format!(
            "only {} unique names in Words: wrong word list?",
            unique_names.len()
        ));
    }
    for id in build_export::convert::slot_inventory_ids() {
        if !inventories.contains(id) {
            eprintln!(
                "note: inventory {id} is not in this patch's Inventories (slots in it are skipped)"
            );
        }
    }

    Ok(ExportData {
        schema: SCHEMA_VERSION,
        game_version: patch.to_string(),
        source: format!(
            "Path of Exile 2 {patch} game files (SkillGems, GemEffects, GrantedEffects, \
             BaseItemTypes, Ascendancy, Inventories, Words), exported with {DAT_TOOL}"
        ),
        gems: gems.into_values().collect(),
        ascendancies,
        inventories: inventories.into_iter().collect(),
        unique_names: unique_names.into_iter().collect(),
    })
}
