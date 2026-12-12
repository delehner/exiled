//! Dev-only tasks. Never a dependency of the app.
//!
//! - `cargo xtask crafting-data --id <league>` turns the pinned RePoE PoE 2 export into
//!   `data/<league>/` (`manifest.json`, `bases.json`, `mods.json`, `pools.json`, following
//!   `docs/research/crafting-data.md`) and copies the hand-written `rules.json`,
//!   `currencies.json`, `essences.json` and `omens.json` from `xtask/rules/<league>/`. Pretty-printed with
//!   a stable order, so a new export shows as a reviewable diff. `data/<league>/` is not
//!   committed (the data belongs to Grinding Gear Games; see `NOTICE`).
//! - `cargo xtask crafting-publish --out <dir>` does that for every league in
//!   `xtask/rules/`, packs each into one bundle, checks it the way the app will (hash,
//!   loader, engine) and writes `<dir>/<league>/<sha256>.json` plus `<dir>/index.json`, which
//!   the release workflow uploads under `updates/crafting-data/` (`docs/release.md`).
//!
//! - `cargo xtask item-text --out <dir>` builds the dictionaries for item text copied from
//!   a game client in another language, from the official trade sites (`item_text.rs`).
//! - `cargo xtask build-export-data --out <dir>` exports the game ids the Build Planner
//!   export checks against (`build_export_data.rs`, manifest in `data/build-export/`).
//!
//! Only the fields the engine needs are kept (ids, levels, groups, tags, stat ranges, mod
//! text).

mod build_export_data;
mod essences;
mod item_text;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use crafting::remote::{BUNDLE_FORMAT, Bundle, Index, IndexEntry, sha256_hex, verify};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const REPOE_REPO: &str = "https://github.com/repoe-fork/poe2";
const REPOE_RAW: &str = "https://raw.githubusercontent.com/repoe-fork/poe2";
const FILES: [&str; 3] = ["mods.json", "base_items.json", "item_classes.json"];
const SCHEMA_VERSION: u32 = 1;
/// Hand-written files copied from `xtask/rules/<league>/`.
const HAND_WRITTEN: [&str; 4] = [
    "rules.json",
    "currencies.json",
    "essences.json",
    "omens.json",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("crafting-data") => parse(&args[1..]).and_then(|o| generate(&o)),
        Some("crafting-publish") => publish(&args[1..]),
        Some("item-text") => item_text::run(&args[1..]),
        Some("build-export-data") => build_export_data::run(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage:
  cargo xtask crafting-data --id <league> [--out data/<league>] [--repoe-dir <dir>] [--cache <dir>] [--date YYYY-MM-DD] [--essences fetch|<tables dir>]
  cargo xtask crafting-publish --out <dir> [--cache <dir>] [--date YYYY-MM-DD] [--essences fetch|<tables dir>]
  cargo xtask item-text --out <dir> [--from <dir>] [--date YYYY-MM-DD] [--dat fetch|<tables dir>]
  cargo xtask build-export-data --out <dir> [--patch <x.y.z.w>] [--dat fetch|<tables dir>] [--check]

--essences fetch exports the essence tables of the league's dat_patch from GGG's patch CDN
with npx pathofexile-dat (Node needed) into the cache; <tables dir> reads an existing export.
Without it, the hand-written essences.json is copied. item-text's --dat fetch exports the
ClientStrings and ItemClasses tables of each client language the same way.";

/// `xtask/rules/<league>/league.json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeagueConfig {
    /// League name as the game and poe2scout show it.
    league: String,
    /// RePoE commit to import.
    repoe_pin: String,
    /// Date the pin was taken (`YYYY-MM-DD`), written as `manifest.extracted` unless
    /// `--date` says otherwise: the same inputs always give the same bundle hash.
    extracted: String,
    /// Game version whose tables give the essences (`--essences fetch`), e.g. "1.0.0.2.4".
    #[serde(default)]
    dat_patch: Option<String>,
    /// SHA-256 of the exported essence tables of `dat_patch` (`essences::PINNED_TABLES`):
    /// tool, schema or game drift fails the build.
    #[serde(default)]
    dat_tables: BTreeMap<String, String>,
}

struct Options {
    id: String,
    league: String,
    out: PathBuf,
    pin: String,
    rules: PathBuf,
    repoe_dir: Option<PathBuf>,
    cache: PathBuf,
    date: Option<String>,
    /// Where the essence tables come from (`--essences`); `None` = hand-written file.
    essences: Option<PathBuf>,
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn default_cache() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .ok_or("no cache dir: pass --cache")?;
    Ok(base.join("exiled-xtask").join("repoe"))
}

/// Flags as `--name value` pairs.
fn flags(args: &[String], known: &[&str]) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if !known.contains(&flag.as_str()) {
            return Err(format!("unknown flag {flag}\n{USAGE}"));
        }
        let value = it
            .next()
            .ok_or_else(|| format!("{flag} needs a value\n{USAGE}"))?;
        out.insert(flag.clone(), value.clone());
    }
    Ok(out)
}

fn options(id: &str, out: Option<PathBuf>, f: &HashMap<String, String>) -> Result<Options, String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!("bad league id `{id}`"));
    }
    let rules = workspace().join("xtask/rules").join(id);
    let config_path = rules.join("league.json");
    let config: LeagueConfig = serde_json::from_str(
        &fs::read_to_string(&config_path)
            .map_err(|e| format!("reading {}: {e}", config_path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", config_path.display()))?;
    if !config.repoe_pin.chars().all(|c| c.is_ascii_hexdigit()) || config.repoe_pin.len() != 40 {
        return Err(format!(
            "{}: repoe_pin must be a full commit",
            config_path.display()
        ));
    }
    Ok(Options {
        id: id.to_string(),
        league: config.league,
        out: out.unwrap_or_else(|| workspace().join("data").join(id)),
        pin: config.repoe_pin,
        rules,
        repoe_dir: f.get("--repoe-dir").map(PathBuf::from),
        cache: match f.get("--cache") {
            Some(c) => PathBuf::from(c),
            None => default_cache()?,
        },
        date: Some(f.get("--date").cloned().unwrap_or(config.extracted)),
        essences: match f.get("--essences").map(String::as_str) {
            None => None,
            Some("fetch") => {
                let patch = config.dat_patch.ok_or_else(|| {
                    format!(
                        "{}: --essences fetch needs dat_patch",
                        config_path.display()
                    )
                })?;
                let cache = match f.get("--cache") {
                    Some(c) => PathBuf::from(c),
                    None => default_cache()?,
                };
                // Beside the RePoE cache: `<cache>/../dat/<patch>/`.
                let root = cache.parent().map_or(cache.clone(), Path::to_path_buf);
                let dir = essences::export(&root, &patch)?;
                essences::verify_tables(&dir, &config.dat_tables)?;
                Some(dir)
            }
            Some(dir) => {
                let dir = PathBuf::from(dir);
                essences::verify_tables(&dir, &config.dat_tables)?;
                Some(dir)
            }
        },
    })
}

fn parse(args: &[String]) -> Result<Options, String> {
    let f = flags(
        args,
        &[
            "--id",
            "--out",
            "--repoe-dir",
            "--cache",
            "--date",
            "--essences",
        ],
    )?;
    let id = f.get("--id").ok_or(format!("--id is required\n{USAGE}"))?;
    options(id, f.get("--out").map(PathBuf::from), &f)
}

/// Every league of `xtask/rules/`, generated, bundled, checked and indexed into `--out`.
fn publish(args: &[String]) -> Result<(), String> {
    let f = flags(args, &["--out", "--cache", "--date", "--essences"])?;
    let out = PathBuf::from(
        f.get("--out")
            .ok_or(format!("--out is required\n{USAGE}"))?,
    );
    let mut ids: Vec<String> = fs::read_dir(workspace().join("xtask/rules"))
        .map_err(|e| format!("xtask/rules: {e}"))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("league.json").is_file())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    ids.sort();
    if ids.is_empty() {
        return Err("no league in xtask/rules/".into());
    }
    let mut leagues = Vec::new();
    for id in &ids {
        let opts = options(id, None, &f)?;
        generate(&opts)?;
        let bundle = Bundle::from_dir(id, &opts.out).map_err(|e| e.to_string())?;
        let bytes = bundle.to_bytes();
        let sha = sha256_hex(&bytes);
        let league = verify(&bytes, &sha, id).map_err(|e| format!("{id}: {e}"))?;
        let dir = out.join(id);
        fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        fs::write(dir.join(format!("{sha}.json")), &bytes)
            .map_err(|e| format!("writing bundle: {e}"))?;
        eprintln!("{id}: {} bytes, sha256 {sha}", bytes.len());
        leagues.push(IndexEntry {
            id: id.clone(),
            league: league.manifest.league.clone(),
            game_version: league.manifest.game_version.clone(),
            path: format!("{id}/{sha}.json"),
            sha256: sha,
            size: bytes.len() as u64,
        });
    }
    write(
        &out.join("index.json"),
        &Index {
            format: BUNDLE_FORMAT,
            leagues,
        },
    )
}

/// The pinned files, downloaded once into the cache (or read from `--repoe-dir`).
fn fetch(opts: &Options) -> Result<(PathBuf, String), String> {
    if let Some(dir) = &opts.repoe_dir {
        let version = fs::read_to_string(dir.join("version.txt")).unwrap_or_default();
        return Ok((dir.clone(), version.trim().to_string()));
    }
    let dir = opts.cache.join(&opts.pin);
    fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("exiled-xtask (crafting data import)")
        .build()
        .map_err(|e| e.to_string())?;
    let get = |url: String, path: PathBuf| -> Result<(), String> {
        if path.exists() {
            return Ok(());
        }
        eprintln!("downloading {url}");
        let resp = client
            .get(&url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("{url}: {e}"))?;
        let bytes = resp.bytes().map_err(|e| format!("{url}: {e}"))?;
        let tmp = path.with_extension("part");
        fs::write(&tmp, &bytes).map_err(|e| format!("writing {}: {e}", tmp.display()))?;
        fs::rename(&tmp, &path).map_err(|e| format!("renaming {}: {e}", tmp.display()))
    };
    for f in FILES {
        get(format!("{REPOE_RAW}/{}/data/{f}", opts.pin), dir.join(f))?;
    }
    get(
        format!("{REPOE_RAW}/{}/version.txt", opts.pin),
        dir.join("version.txt"),
    )?;
    let version = fs::read_to_string(dir.join("version.txt")).map_err(|e| e.to_string())?;
    Ok((dir, version.trim().to_string()))
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("parsing {}: {e}", path.display()))
}

// ----- output shapes (read by crates/crafting/src/loader.rs) -----

#[derive(Serialize)]
struct Manifest {
    schema_version: u32,
    league: String,
    game_version: String,
    extracted: String,
    sources: Vec<Source>,
    attribution: String,
    notes: Vec<String>,
}

#[derive(Serialize)]
struct Source {
    name: String,
    url: String,
    pin: String,
}

#[derive(Serialize)]
struct BasesFile {
    classes: Vec<ClassOut>,
    bases: Vec<BaseOut>,
}

#[derive(Serialize)]
struct ClassOut {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct BaseOut {
    id: String,
    name: String,
    class: String,
    tags: Vec<String>,
}

#[derive(Serialize)]
struct ModsFile {
    mods: Vec<ModOut>,
}

#[derive(Serialize)]
struct ModOut {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    text: String,
    affix: String,
    domain: String,
    mod_type: String,
    groups: Vec<String>,
    tier: u32,
    level: u32,
    stats: Vec<StatOut>,
    weights: Vec<WeightOut>,
    /// Mod tags (RePoE `implicit_tags`), with `ulaman`/`amanamu`/`kurgal` added next to the
    /// game's `*_mod` tags of desecrated mods (what omens filter on).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
}

#[derive(Serialize)]
struct StatOut {
    id: String,
    min: i64,
    max: i64,
}

#[derive(Serialize, Deserialize, Clone)]
struct WeightOut {
    tag: String,
    weight: u32,
}

/// `class -> affix -> mod type -> mod ids, lowest level first`.
type Pools = BTreeMap<String, BTreeMap<String, BTreeMap<String, Vec<String>>>>;

fn generate(opts: &Options) -> Result<(), String> {
    let (dir, version) = fetch(opts)?;
    let mods = read_json(&dir.join("mods.json"))?;
    let bases = read_json(&dir.join("base_items.json"))?;
    let classes = read_json(&dir.join("item_classes.json"))?;
    let mods = mods.as_object().ok_or("mods.json: not an object")?;
    let bases = bases.as_object().ok_or("base_items.json: not an object")?;
    let classes = classes
        .as_object()
        .ok_or("item_classes.json: not an object")?;

    // Equipment and jewel mods: regular prefixes/suffixes, plus crafted and desecrated ones
    // (kept with their domain; the loader passes only regular ones to the engine for now).
    let mut picked: Vec<(&String, &Value, &'static str, &'static str)> = Vec::new();
    for (id, m) in mods {
        let domain = match m["domain"].as_str() {
            // Jewel mods live in the `misc` domain and flask and charm mods in `flask`; they
            // are regular affixes.
            // Waystone mods live in `area`; only waystones (class `Map`) get them below.
            Some("item") | Some("misc") | Some("flask") | Some("area") | Some("tablet") => "item",
            Some("crafted") => "crafted",
            Some("desecrated") => "desecrated",
            _ => continue,
        };
        let affix = match m["generation_type"].as_str() {
            Some("prefix") => "prefix",
            Some("suffix") => "suffix",
            _ => continue,
        };
        picked.push((id, m, domain, affix));
    }

    // Bases: released items with at least one of those mods rollable.
    let weights_of = |m: &Value| -> Vec<WeightOut> {
        m["spawn_weights"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|w| {
                        Some(WeightOut {
                            tag: w["tag"].as_str()?.to_string(),
                            weight: u32::try_from(w["weight"].as_u64()?).ok()?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let first_match = |weights: &[WeightOut], tags: &BTreeSet<&str>| -> u32 {
        weights
            .iter()
            .find(|w| w.tag == "default" || tags.contains(w.tag.as_str()))
            .map_or(0, |w| w.weight)
    };
    // A flask-domain mod's `default` entry means "any flask", not "any item": it is read as
    // the `flask` tag every flask and charm base has, so no other base rolls it.
    let mod_weights: HashMap<&String, Vec<WeightOut>> = picked
        .iter()
        .map(|(id, m, ..)| {
            let mut w = weights_of(m);
            // Same for `area` mods: `default` is "any area item", read as the `map` tag of
            // waystones.
            let any = match m["domain"].as_str() {
                Some("flask") => Some("flask"),
                Some("area") => Some("map"),
                Some("tablet") => Some("tower_augment"),
                _ => None,
            };
            if let Some(any) = any {
                for entry in w.iter_mut().filter(|e| e.tag == "default") {
                    entry.tag = any.to_string();
                }
            }
            (*id, w)
        })
        .collect();

    let mut base_out = Vec::new();
    let mut eligible: HashMap<&String, Vec<&String>> = HashMap::new(); // base id -> mod ids
    for (bid, b) in bases {
        let name = b["name"].as_str().unwrap_or_default();
        // Equipment is `item`; jewels are `misc`; flasks and charms are `flask`.
        if !matches!(
            b["domain"].as_str(),
            Some("item") | Some("misc") | Some("flask") | Some("area") | Some("tablet")
        ) || b["release_state"].as_str() != Some("released")
            || name.is_empty()
        {
            continue;
        }
        let Some(class) = b["item_class"].as_str() else {
            continue;
        };
        // Area items other than waystones (logbooks, misc map items) are not crafted here.
        if b["domain"].as_str() == Some("area") && class != "Map" {
            continue;
        }
        // Internal placeholder class, never a player item.
        if class == "HiddenItem" {
            continue;
        }
        let tags: BTreeSet<&str> = b["tags"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let ok: Vec<&String> = picked
            .iter()
            .filter(|(id, _, domain, _)| {
                *domain == "item" && first_match(&mod_weights[id], &tags) > 0
            })
            .map(|(id, ..)| *id)
            .collect();
        if ok.is_empty() {
            continue;
        }
        let with_others: Vec<&String> = picked
            .iter()
            .filter(|(id, ..)| first_match(&mod_weights[id], &tags) > 0)
            .map(|(id, ..)| *id)
            .collect();
        eligible.insert(bid, with_others);
        base_out.push(BaseOut {
            id: bid.clone(),
            name: name.to_string(),
            class: class.to_string(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
        });
    }
    base_out.sort_by(|a, b| a.id.cmp(&b.id));

    // Essences from the game tables, when asked: their guaranteed mods never roll at random
    // (weight 0 everywhere), so they are kept on top of the rollable ones.
    let essences = match &opts.essences {
        Some(dir) => {
            let kept: Vec<(String, Vec<String>)> = base_out
                .iter()
                .map(|b| (b.class.clone(), b.tags.clone()))
                .collect();
            let item_mods: BTreeSet<&str> = picked
                .iter()
                .filter(|(_, _, domain, _)| *domain == "item")
                .map(|(id, ..)| id.as_str())
                .collect();
            Some(essences::convert(
                dir,
                &kept,
                &|id| item_mods.contains(id),
                &version,
            )?)
        }
        None => None,
    };
    let guaranteed: BTreeSet<&str> = essences
        .as_ref()
        .map(|(_, needed)| needed.iter().map(String::as_str).collect())
        .unwrap_or_default();

    let used_classes: BTreeSet<&str> = base_out.iter().map(|b| b.class.as_str()).collect();
    let class_out: Vec<ClassOut> = used_classes
        .iter()
        .map(|c| ClassOut {
            id: c.to_string(),
            name: classes
                .get(*c)
                .and_then(|v| v["name"].as_str())
                .filter(|n| !n.is_empty())
                .unwrap_or(c)
                .to_string(),
        })
        .collect();

    // Mods that roll on at least one kept base.
    let mut on_some_base: BTreeSet<&String> = eligible.values().flatten().copied().collect();
    // Mods a rune lets roll ("Can roll Marksman modifiers"): the soul cores named
    // `RuneWarping<Family>Influence` name the families, and the family's mods (`<Family>Influence…`)
    // are weighted on a tag no base has (the rune grants it). They roll on no base by
    // themselves, so they are kept on top: the planner adds the tag to the base of an item
    // that has the rune (`Engine::influence_tag`).
    let all_base_tags: BTreeSet<&str> = bases
        .values()
        .filter_map(|b| b["tags"].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let families: Vec<String> = bases
        .keys()
        .filter_map(|id| {
            id.strip_prefix("Metadata/Items/SoulCores/RuneWarping")?
                .strip_suffix("Influence")
        })
        .map(str::to_ascii_lowercase)
        .collect();
    for (id, _, domain, _) in &picked {
        let Some(at) = id.find("Influence") else {
            continue;
        };
        let name = id[..at].to_ascii_lowercase();
        let named = families.iter().any(|f| {
            *f == name
                || (name.len() >= 4 && f.starts_with(&name))
                || (f.len() >= 4 && name.starts_with(f.as_str()))
        });
        let granted = mod_weights[id]
            .iter()
            .any(|w| w.weight > 0 && w.tag != "default" && !all_base_tags.contains(w.tag.as_str()));
        if *domain == "item" && named && granted {
            on_some_base.insert(id);
        }
    }
    let mut mod_out = Vec::new();
    for (id, m, domain, affix) in &picked {
        if !on_some_base.contains(id) && !guaranteed.contains(id.as_str()) {
            continue;
        }
        let groups: Vec<String> = m["groups"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|g| g.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if groups.is_empty() {
            continue;
        }
        let stats: Vec<StatOut> = m["stats"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| {
                        // Display-only placeholders (`dummy_stat_display_nothing`) are no stat.
                        if s["id"].as_str()?.starts_with("dummy_stat") {
                            return None;
                        }
                        let (lo, hi) = (s["min"].as_i64()?, s["max"].as_i64()?);
                        Some(StatOut {
                            id: s["id"].as_str()?.to_string(),
                            min: lo.min(hi),
                            max: lo.max(hi),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        // Every kept mod gives a real stat: a mod left with none (all placeholders) is a
        // generator error, not something to ship.
        if stats.is_empty() {
            return Err(format!(
                "mod `{id}` has no stat after dropping placeholders"
            ));
        }
        let text = m["text"]
            .as_str()
            .map(template)
            .unwrap_or_else(|| id.to_string());
        mod_out.push(ModOut {
            id: id.to_string(),
            name: m["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map(str::to_string),
            text,
            affix: affix.to_string(),
            domain: domain.to_string(),
            mod_type: m["type"].as_str().unwrap_or(&groups[0]).to_string(),
            groups,
            tier: 0, // filled below
            level: u32::try_from(m["required_level"].as_u64().unwrap_or(1)).unwrap_or(1),
            stats,
            weights: trim(&mod_weights[id]),
            tags: mod_tags(m),
        });
    }
    // Source tier: per mod type, domain and affix, the highest level is tier 1.
    let mut by_type: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
    for (i, m) in mod_out.iter().enumerate() {
        // Essence-only mods take the tier of the regular one they match (below).
        if guaranteed.contains(m.id.as_str()) && !on_some_base.contains(&m.id) {
            continue;
        }
        by_type
            .entry((m.mod_type.clone(), m.domain.clone(), m.affix.clone()))
            .or_default()
            .push(i);
    }
    for list in by_type.values() {
        let mut levels: Vec<u32> = list.iter().map(|&i| mod_out[i].level).collect();
        levels.sort_unstable_by(|a, b| b.cmp(a));
        levels.dedup();
        for &i in list {
            let rank = levels
                .iter()
                .position(|l| *l == mod_out[i].level)
                .unwrap_or(0);
            mod_out[i].tier = rank as u32 + 1;
        }
    }
    essence_tiers(&mut mod_out, &guaranteed, &on_some_base);
    mod_out.sort_by(|a, b| a.id.cmp(&b.id));

    // Pools per class (regular mods only): union over the class's bases.
    let level_of: HashMap<&str, (u32, &str, &str)> = mod_out
        .iter()
        .map(|m| {
            (
                m.id.as_str(),
                (m.level, m.affix.as_str(), m.mod_type.as_str()),
            )
        })
        .collect();
    let domain_of: HashMap<&str, &str> = mod_out
        .iter()
        .map(|m| (m.id.as_str(), m.domain.as_str()))
        .collect();
    let mut pools: Pools = BTreeMap::new();
    for b in &base_out {
        for id in &eligible[&b.id] {
            let Some(&(_, affix, ty)) = level_of.get(id.as_str()) else {
                continue;
            };
            if domain_of[id.as_str()] != "item" {
                continue;
            }
            let list = pools
                .entry(b.class.clone())
                .or_default()
                .entry(affix.to_string())
                .or_default()
                .entry(ty.to_string())
                .or_default();
            if !list.contains(id) {
                list.push(id.to_string());
            }
        }
    }
    for affixes in pools.values_mut() {
        for types in affixes.values_mut() {
            for list in types.values_mut() {
                list.sort_by_key(|id| (level_of[id.as_str()].0, id.clone()));
            }
        }
    }

    let manifest = Manifest {
        schema_version: SCHEMA_VERSION,
        league: opts.league.clone(),
        game_version: version.clone(),
        extracted: opts.date.clone().unwrap_or_else(today),
        sources: vec![Source {
            name: "RePoE PoE 2 export (mods.json, base_items.json, item_classes.json)".into(),
            url: REPOE_REPO.into(),
            pin: opts.pin.clone(),
        }],
        attribution: "Derived from Path of Exile 2 game files. The data belongs to Grinding \
                      Gear Games; obtained through the RePoE export. exiled is not affiliated \
                      with or endorsed by Grinding Gear Games."
            .into(),
        notes: vec![
            "Spawn weights in the game files are only 1 (can roll) or 0: every probability is \
             an estimate (uniform among the mods that can roll)."
                .into(),
            "rules.json, currencies.json and omens.json are hand-written from the patch notes \
             and in-game texts (each entry cites its source); this tool never writes them. \
             essences.json is hand-written too, unless generated from the game tables \
             (--essences)."
                .into(),
        ],
    };

    fs::create_dir_all(&opts.out).map_err(|e| format!("creating {}: {e}", opts.out.display()))?;
    write(&opts.out.join("manifest.json"), &manifest)?;
    write(
        &opts.out.join("bases.json"),
        &BasesFile {
            classes: class_out,
            bases: base_out,
        },
    )?;
    let n_mods = mod_out.len();
    write(&opts.out.join("mods.json"), &ModsFile { mods: mod_out })?;
    write(&opts.out.join("pools.json"), &pools)?;
    for name in HAND_WRITTEN {
        let from = opts.rules.join(name);
        if from.is_file() {
            fs::copy(&from, opts.out.join(name))
                .map_err(|e| format!("copying {}: {e}", from.display()))?;
        }
    }
    if let Some((file, _)) = &essences {
        write(&opts.out.join("essences.json"), file)?;
        eprintln!(
            "essences.json: {} essences from the game tables",
            file.essences.len()
        );
    }
    eprintln!(
        "wrote {} ({}, game {version}): {n_mods} mods, {} classes",
        opts.out.display(),
        opts.id,
        pools.len()
    );
    Ok(())
}

fn write(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    text.push('\n');
    fs::write(path, text).map_err(|e| format!("writing {}: {e}", path.display()))
}

fn mod_tags(m: &Value) -> Vec<String> {
    let mut tags: Vec<String> = m["implicit_tags"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for god in ["ulaman", "amanamu", "kurgal"] {
        if tags.iter().any(|t| *t == format!("{god}_mod")) && !tags.iter().any(|t| t == god) {
            tags.push(god.to_string());
        }
    }
    tags
}

/// Drops trailing zero weights (no match already means 0).
fn trim(weights: &[WeightOut]) -> Vec<WeightOut> {
    let last = weights.iter().rposition(|w| w.weight > 0);
    match last {
        Some(i) => weights[..=i].to_vec(),
        None => Vec::new(),
    }
}

/// RePoE text → display template: `"+(5-8) to [Strength|Strength]"` → `"+# to Strength"`.
/// Ranges become `#`; `[key|shown]` and `[shown]` markup keeps the shown text.
fn template(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '(' => {
                if let Some(end) = chars[i..].iter().position(|c| *c == ')') {
                    let inner: String = chars[i + 1..i + end].iter().collect();
                    if is_range(&inner) {
                        out.push('#');
                        i += end + 1;
                        continue;
                    }
                }
                out.push('(');
                i += 1;
            }
            '[' => {
                if let Some(end) = chars[i..].iter().position(|c| *c == ']') {
                    let inner: String = chars[i + 1..i + end].iter().collect();
                    out.push_str(inner.rsplit('|').next().unwrap_or(&inner));
                    i += end + 1;
                    continue;
                }
                out.push('[');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// `"5-8"`, `"-10--5"`, `"0.5-1.5"`.
fn is_range(s: &str) -> bool {
    let num = |t: &str| !t.is_empty() && t.trim_start_matches('-').parse::<f64>().is_ok();
    let bytes = s.as_bytes();
    (1..bytes.len()).any(|i| bytes[i] == b'-' && num(&s[..i]) && num(&s[i + 1..]))
}

/// Today's date (UTC), `YYYY-MM-DD`, without a date crate.
fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    // Civil from days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Tier of each essence-only mod: the tier of the rollable mod of its first group and side
/// whose first stat range holds the essence mod's lowest roll (else the best tier of that
/// group: essences give high rolls), so tier targets compare them with rolled ones.
fn essence_tiers(mods: &mut [ModOut], guaranteed: &BTreeSet<&str>, rollable: &BTreeSet<&String>) {
    let tiers: Vec<(String, String, Option<StatOut>, u32)> = mods
        .iter()
        .filter(|m| rollable.contains(&m.id))
        .map(|m| {
            (
                m.groups[0].clone(),
                m.affix.clone(),
                m.stats.first().map(|s| StatOut {
                    id: s.id.clone(),
                    min: s.min,
                    max: s.max,
                }),
                m.tier,
            )
        })
        .collect();
    for m in mods.iter_mut() {
        if !guaranteed.contains(m.id.as_str()) || rollable.contains(&m.id) {
            continue;
        }
        let same: Vec<&(String, String, Option<StatOut>, u32)> = tiers
            .iter()
            .filter(|(g, a, ..)| *g == m.groups[0] && *a == m.affix)
            .collect();
        let low = m.stats.first().map(|s| s.min);
        m.tier = same
            .iter()
            .filter(|(_, _, s, _)| {
                s.as_ref()
                    .zip(low)
                    .is_some_and(|(s, v)| s.min <= v && v <= s.max)
            })
            .map(|t| t.3)
            .min()
            .or_else(|| same.iter().map(|t| t.3).min())
            .unwrap_or(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates() {
        assert_eq!(template("+(5-8) to [Strength|Strength]"), "+# to Strength");
        assert_eq!(
            template("Adds (1-3) to (28-40) [Lightning] Damage"),
            "Adds # to # Lightning Damage"
        );
        assert_eq!(template("(-10--5)% reduced Cost"), "#% reduced Cost");
        assert_eq!(
            template("+1 to Level of all Skills (Local)"),
            "+1 to Level of all Skills (Local)"
        );
        assert_eq!(
            template("(0.5-1)% of Damage Leeched"),
            "#% of Damage Leeched"
        );
    }

    #[test]
    fn trims_trailing_zeros() {
        let w = |t: &str, n| WeightOut {
            tag: t.into(),
            weight: n,
        };
        let out = trim(&[w("no_life", 0), w("ring", 1), w("default", 0)]);
        assert_eq!(out.len(), 2);
        assert!(trim(&[w("default", 0)]).is_empty());
    }

    #[test]
    fn dates() {
        assert_eq!(today().len(), 10);
    }
}
