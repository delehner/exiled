//! `cargo xtask item-text --out <dir>`: dictionaries for item text copied from a game
//! client in another language (`item_parser::lang`).
//!
//! Each language in `xtask/rules/item-text/<code>.json` names the official trade site of
//! that client. The task reads the public data lists of that site and of the English one
//! (`/api/trade2/data/{stats,items,static,filters}`) and pairs them:
//!
//! - stats by their trade id (`explicit.stat_…`), the same on every site;
//! - currency and other static items by their id;
//! - uniques by position (both lists are in the same order, checked by count), and bases
//!   from the uniques' base types plus, where the counts match, the base lists by position;
//! - rarity words, the item level label and other labels from the search filters, by id;
//! - item classes from the category filter, by id, through `pricing::trade_categories`.
//!
//! With `--dat fetch` (or `--dat <dir>` of an existing export), the game's own
//! `ClientStrings` and `ItemClasses` tables of each language are exported from GGG's patch
//! CDN with the same `pathofexile-dat` the essences use (`essences::DAT_TOOL`), for the
//! `dat_patch` of the newest league in `xtask/rules/`: they give the clipboard's real
//! words (the `Rarity:` values, "Item Level", "Corrupted", the `{ Prefix Modifier ... }`
//! headers) and the item class names, by row id. Without them, those words come from the
//! trade site's filter labels, which may differ from the clipboard's.
//!
//! Hand-written labels in the rules file are added to the generated ones. The output is
//! game data (Grinding Gear Games): never committed. It is written as one content-addressed
//! file per language plus `index.json`, which the release and data workflows upload under
//! `updates/data/item-text/` (`docs/release.md`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crafting::remote::sha256_hex;
use item_parser::Rarity;
use item_parser::lang::{
    ClientLanguage, Dictionary, Index, IndexEntry, Labels, Name, NameKind, Published, Realm,
    normalize,
};
use serde::Deserialize;
use serde_json::Value;

use item_parser::lang::FORMAT;
const ENGLISH_SITE: &str = "https://www.pathofexile.com";
const LISTS: [&str; 4] = ["stats", "items", "static", "filters"];
/// Stat groups whose texts are translated (pseudo stats never appear in item text).
const STAT_GROUPS: [&str; 9] = [
    "explicit",
    "implicit",
    "rune",
    "enchant",
    "desecrated",
    "fractured",
    "crafted",
    "sanctum",
    "skill",
];

/// `xtask/rules/item-text/<code>.json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub language: ClientLanguage,
    /// Trade site of this client, without a trailing slash.
    pub site: String,
    pub realm: Realm,
    pub supported: bool,
    /// Folder of this language in the game files (`Data/<dat_language>/`), when the
    /// international client has it.
    #[serde(default)]
    pub dat_language: Option<String>,
    /// Words the trade data does not have, each with its source in `notes`.
    #[serde(default)]
    pub labels: Labels,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// The four data lists of one trade site.
pub struct Site {
    pub stats: Value,
    pub items: Value,
    pub statics: Value,
    pub filters: Value,
}

pub fn run(args: &[String]) -> Result<(), String> {
    let f = crate::flags(args, &["--out", "--from", "--date", "--dat"])?;
    let out = PathBuf::from(f.get("--out").ok_or("--out is required")?);
    let date = f.get("--date").cloned().unwrap_or_else(crate::today);
    let from = f.get("--from").map(PathBuf::from);
    let codes = rule_files()?;

    let cache = match &from {
        Some(dir) => dir.clone(),
        None => cache_dir()?.join(&date),
    };
    let english = load_site(ENGLISH_SITE, &cache, from.is_none())?;
    let dat = match f.get("--dat").map(String::as_str) {
        None => None,
        Some("fetch") => Some(export_dat(&cache_dir()?)?),
        Some(dir) => Some(PathBuf::from(dir)),
    };
    let dat_english = dat
        .as_deref()
        .map(|d| DatTables::load(d, "English"))
        .transpose()?;
    let mut languages = Vec::new();
    for path in codes {
        let rules = read_rules(&path)?;
        let site = load_site(&rules.site, &cache, from.is_none())?;
        let mut dictionary = build(&english, &site, &rules)?;
        if let (Some(dir), Some(en), Some(lang)) = (&dat, &dat_english, &rules.dat_language) {
            from_dat(en, &DatTables::load(dir, lang)?, &mut dictionary);
        }
        english_markers(&mut dictionary.labels);
        let code = rules.language.code();
        let published = Published {
            format: FORMAT,
            generated: date.clone(),
            source: format!("{}/api/trade2/data/ (stats, items, static, filters)", rules.site),
            attribution: "Game text © Grinding Gear Games, from the official trade site. Not affiliated with or endorsed by Grinding Gear Games.".into(),
            notes: rules.notes,
            dictionary,
        };
        let mut bytes = serde_json::to_vec(&published).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        let sha = sha256_hex(&bytes);
        let dir = out.join(code);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        fs::write(dir.join(format!("{sha}.json")), &bytes).map_err(|e| e.to_string())?;
        let d = &published.dictionary;
        eprintln!(
            "{code}: {} stats, {} names, {} classes, {} bytes",
            d.stats.len(),
            d.names.len(),
            d.classes.len(),
            bytes.len()
        );
        languages.push(IndexEntry {
            language: rules.language,
            realm: rules.realm,
            supported: rules.supported,
            path: format!("{code}/{sha}.json"),
            sha256: sha,
            size: bytes.len() as u64,
            rarities: d.rarities.keys().cloned().collect(),
        });
    }
    crate::write(
        &out.join("index.json"),
        &Index {
            format: FORMAT,
            generated: date,
            languages,
        },
    )
}

/// Exports `ClientStrings` and `ItemClasses` in every language the rules name, for the
/// newest league's `dat_patch`, into `<cache>/dat/<patch>/item-text/tables/` (reused when
/// already there). `npx` runs with an argument list, never through a shell.
fn export_dat(cache: &Path) -> Result<PathBuf, String> {
    let patch = newest_dat_patch()?;
    if patch.is_empty() || !patch.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("bad dat_patch `{patch}`"));
    }
    let dir = cache.join("dat").join(&patch).join("item-text");
    let tables = dir.join("tables");
    let mut languages = vec!["English".to_string()];
    for path in rule_files()? {
        let rules = read_rules(&path)?;
        languages.extend(rules.dat_language);
    }
    if languages
        .iter()
        .all(|l| tables.join(l).join("ClientStrings.json").is_file())
    {
        return Ok(tables);
    }
    fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let config = serde_json::json!({
        "patch": patch,
        "translations": languages,
        "tables": [
            { "name": "ClientStrings", "columns": ["Id", "Text"] },
            { "name": "ItemClasses", "columns": ["Id", "Name"] }
        ]
    });
    fs::write(
        dir.join("config.json"),
        serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("writing config.json: {e}"))?;
    eprintln!(
        "exporting ClientStrings and ItemClasses of {patch} with {} (GGG patch CDN)",
        crate::essences::DAT_TOOL
    );
    let status = std::process::Command::new("npx")
        .args(["--yes", crate::essences::DAT_TOOL])
        .current_dir(&dir)
        .status()
        .map_err(|e| format!("running npx {}: {e}", crate::essences::DAT_TOOL))?;
    if !status.success() {
        return Err(format!(
            "npx {} failed ({status})",
            crate::essences::DAT_TOOL
        ));
    }
    Ok(tables)
}

/// `dat_patch` of the league rules, the highest version.
fn newest_dat_patch() -> Result<String, String> {
    let dir = crate::workspace().join("xtask/rules");
    let mut patches: Vec<Vec<u32>> = Vec::new();
    for entry in fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let league = entry.path().join("league.json");
        let Ok(text) = fs::read_to_string(&league) else {
            continue;
        };
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", league.display()))?;
        if let Some(p) = value["dat_patch"].as_str() {
            patches.push(p.split('.').filter_map(|n| n.parse().ok()).collect());
        }
    }
    patches
        .into_iter()
        .max()
        .map(|p| p.iter().map(u32::to_string).collect::<Vec<_>>().join("."))
        .ok_or_else(|| "no league in xtask/rules/ has a dat_patch".to_string())
}

fn rule_files() -> Result<Vec<PathBuf>, String> {
    let rules_dir = crate::workspace().join("xtask/rules/item-text");
    let mut files: Vec<PathBuf> = fs::read_dir(&rules_dir)
        .map_err(|e| format!("{}: {e}", rules_dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    Ok(files)
}

fn read_rules(path: &Path) -> Result<Rules, String> {
    serde_json::from_str(&fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// `ClientStrings` (by `Id`) and `ItemClasses` (by `Id`) of one language.
pub struct DatTables {
    pub strings: BTreeMap<String, String>,
    pub classes: BTreeMap<String, String>,
}

impl DatTables {
    fn load(dir: &Path, language: &str) -> Result<Self, String> {
        let rows = |table: &str, column: &str| -> Result<BTreeMap<String, String>, String> {
            let path = dir.join(language).join(format!("{table}.json"));
            let value = crate::read_json(&path)?;
            Ok(value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| {
                    Some((
                        r["Id"].as_str()?.to_string(),
                        r[column].as_str()?.to_string(),
                    ))
                })
                .collect())
        };
        Ok(Self {
            strings: rows("ClientStrings", "Text")?,
            classes: rows("ItemClasses", "Name")?,
        })
    }
}

/// Shown text of a game string: `[Corrupted|Corrompido]` → `Corrompido`, `{0}`, quotes and
/// edge punctuation dropped (`Rompido: {0}` → `Rompido`).
fn shown(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find(']') else {
            break;
        };
        let inner = &rest[start + 1..start + end];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    let out = out
        .replace("{0}", "")
        .replace(['"', '「', '」', '“', '”'], "");
    out.trim_matches(|c: char| c.is_whitespace() || c == ':' || c == '：' || c == '\u{a0}')
        .to_string()
}

/// The clipboard's words from the game's own strings, by row id; item classes by id.
pub fn from_dat(en: &DatTables, loc: &DatTables, d: &mut Dictionary) {
    let get = |id: &str| {
        loc.strings
            .get(id)
            .map(|t| shown(t))
            .filter(|t| !t.is_empty())
    };
    for (id, rarity) in [
        ("ItemDisplayStringNormal", Rarity::Normal),
        ("ItemDisplayStringMagic", Rarity::Magic),
        ("ItemDisplayStringRare", Rarity::Rare),
        ("ItemDisplayStringUnique", Rarity::Unique),
        ("ItemDisplayStringCurrency", Rarity::Currency),
        ("ItemDisplayStringGem", Rarity::Gem),
    ] {
        if let Some(word) = get(id) {
            d.rarities.insert(word, rarity);
        }
    }
    let l = &mut d.labels;
    for (id, list) in [
        ("ItemDisplayStringItemLevel", &mut l.item_level),
        ("Quality", &mut l.quality),
        ("ItemDisplayStackSize", &mut l.stack_size),
        ("ItemPopupCorrupted", &mut l.corrupted),
        ("ItemPopupMirrored", &mut l.mirrored),
        ("ItemPopupUnidentified", &mut l.unidentified),
        ("ItemPopupFracturedItem", &mut l.fractured_item),
        ("ModDescriptionLinePrefix", &mut l.prefix),
        ("ModDescriptionLineSuffix", &mut l.suffix),
        ("ModDescriptionLineImplicit", &mut l.implicit),
        ("ModDescriptionLineUnique", &mut l.unique),
        ("ModDescriptionLineCrafted", &mut l.crafted),
        ("ModDescriptionLineFractured", &mut l.fractured),
        ("ModDescriptionLineDesecrated", &mut l.desecrated),
    ] {
        if let Some(word) = get(id)
            && !list.contains(&word)
        {
            // The clipboard's word first: it is the one item text uses.
            list.insert(0, word);
        }
    }
    for (id, name) in &loc.classes {
        if let Some(english) = en.classes.get(id).filter(|e| !e.is_empty())
            && !name.is_empty()
        {
            d.classes.insert(name.to_lowercase(), english.clone());
        }
    }
}

/// The markers of simple text and the value annotations in English, which item text keeps
/// whatever the client's language (they are not in the game's string tables).
fn english_markers(l: &mut Labels) {
    for (list, word) in [
        (&mut l.implicit, "(implicit)"),
        (&mut l.rune, "(rune)"),
        (&mut l.enchant, "(enchant)"),
        (&mut l.crafted, "(crafted)"),
        (&mut l.fractured, "(fractured)"),
        (&mut l.desecrated, "(desecrated)"),
        (&mut l.augmented, "(augmented)"),
        (&mut l.unmet, "(unmet)"),
    ] {
        if !list.iter().any(|w| w == word) {
            list.push(word.to_string());
        }
    }
}

fn cache_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .ok_or("no cache dir: pass --from")?;
    Ok(base.join("exiled-xtask").join("item-text"))
}

/// `https://br.pathofexile.com` → `br.pathofexile.com`.
fn host(site: &str) -> &str {
    site.trim_start_matches("https://").trim_end_matches('/')
}

/// The four lists of a site, from the cache (`<host>-<list>.json`) or downloaded into it,
/// one request a second.
fn load_site(site: &str, cache: &Path, download: bool) -> Result<Site, String> {
    fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("exiled-xtask (item text dictionaries; +https://exiled.denilsonlehner.com)")
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let mut lists = Vec::new();
    for list in LISTS {
        let path = cache.join(format!("{}-{list}.json", host(site)));
        if !path.exists() {
            if !download {
                return Err(format!("{} is missing", path.display()));
            }
            let url = format!("{site}/api/trade2/data/{list}");
            eprintln!("downloading {url}");
            let bytes = client
                .get(&url)
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.bytes())
                .map_err(|e| format!("{url}: {e}"))?;
            fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            std::thread::sleep(Duration::from_secs(1));
        }
        lists.push(crate::read_json(&path)?);
    }
    let mut it = lists.into_iter();
    let mut next = || it.next().expect("four lists");
    Ok(Site {
        stats: next(),
        items: next(),
        statics: next(),
        filters: next(),
    })
}

fn groups(v: &Value) -> &[Value] {
    v["result"].as_array().map_or(&[], Vec::as_slice)
}

fn entries(g: &Value) -> &[Value] {
    g["entries"].as_array().map_or(&[], Vec::as_slice)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v[key]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// Pairs the English and localized lists of one language.
pub fn build(en: &Site, loc: &Site, rules: &Rules) -> Result<Dictionary, String> {
    let mut d = Dictionary {
        language: rules.language,
        realm: rules.realm,
        supported: rules.supported,
        ..Dictionary::default()
    };
    filters(en, loc, &mut d);
    if d.rarities.is_empty() {
        return Err(format!("{}: no rarity words in the filters", rules.site));
    }
    stats(en, loc, &mut d);
    names(en, loc, &mut d);
    merge_labels(&mut d.labels, &rules.labels);
    Ok(d)
}

/// Every filter of a site by id, with its text and its options by id.
fn filter_map(site: &Site) -> BTreeMap<String, (Option<String>, BTreeMap<String, String>)> {
    let mut out = BTreeMap::new();
    for g in groups(&site.filters) {
        for f in g["filters"].as_array().into_iter().flatten() {
            let Some(id) = f["id"].as_str() else { continue };
            let options = f["option"]["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| Some((o["id"].as_str()?.to_string(), text(o, "text")?)))
                .collect();
            out.insert(id.to_string(), (text(f, "text"), options));
        }
    }
    out
}

fn filters(_en: &Site, loc: &Site, d: &mut Dictionary) {
    let loc = filter_map(loc);
    if let Some((_, options)) = loc.get("rarity") {
        for (id, rarity) in [
            ("normal", Rarity::Normal),
            ("magic", Rarity::Magic),
            ("rare", Rarity::Rare),
            ("unique", Rarity::Unique),
        ] {
            if let Some(word) = options.get(id) {
                d.rarities.insert(word.clone(), rarity);
            }
        }
    }
    let label = |id: &str| {
        loc.get(id)
            .and_then(|(t, _)| t.clone())
            .into_iter()
            .collect()
    };
    d.labels.item_level = label("ilvl");
    d.labels.quality = label("quality");
    d.labels.stack_size = label("stack_size");
    d.labels.corrupted = label("corrupted");
    d.labels.mirrored = label("mirrored");
    if let Some((_, options)) = loc.get("category") {
        for (class, category) in pricing::trade_categories() {
            if let Some(name) = options.get(*category) {
                d.classes
                    .entry(name.to_lowercase())
                    .or_insert_with(|| class.to_string());
            }
        }
    }
}

/// Stat texts by id. "(Local)" is dropped from the English text, and the localized text's
/// last parenthesis with it, since item text never shows it. Multi-line stats are skipped.
fn stats(en: &Site, loc: &Site, d: &mut Dictionary) {
    let by_id = |site: &Site| -> BTreeMap<String, String> {
        groups(&site.stats)
            .iter()
            .filter(|g| g["id"].as_str().is_some_and(|id| STAT_GROUPS.contains(&id)))
            .flat_map(entries)
            .filter_map(|e| Some((e["id"].as_str()?.to_string(), text(e, "text")?)))
            .collect()
    };
    let english = by_id(en);
    let localized = by_id(loc);
    // Explicit first, so its text wins over the same text in other groups.
    let mut ids: Vec<&String> = localized.keys().collect();
    ids.sort_by_key(|id| (!id.starts_with("explicit."), id.as_str()));
    for id in ids {
        let (Some(en_text), Some(loc_text)) = (english.get(id), localized.get(id)) else {
            continue;
        };
        if en_text.contains('\n') || loc_text.contains('\n') {
            continue;
        }
        let (en_text, loc_text) = match en_text.strip_suffix(" (Local)") {
            Some(base) => (base.to_string(), strip_last_paren(loc_text)),
            None => (en_text.clone(), loc_text.clone()),
        };
        if en_text.matches('#').count() != loc_text.matches('#').count() {
            continue;
        }
        d.stats.entry(normalize(&loc_text)).or_insert(en_text);
    }
}

fn strip_last_paren(text: &str) -> String {
    let t = text.trim_end();
    if t.ends_with([')', '）'])
        && let Some(i) = t.rfind(['(', '（'])
    {
        return t[..i].trim_end().to_string();
    }
    t.to_string()
}

/// Names that map to more than one English name are dropped: a wrong price is worse than
/// none.
#[derive(Default)]
struct NameSet {
    names: BTreeMap<String, Option<Name>>,
}

impl NameSet {
    fn add(&mut self, loc: &str, en: &str, kind: NameKind) {
        let name = Name {
            en: en.to_string(),
            kind,
        };
        self.names
            .entry(loc.to_string())
            .and_modify(|existing| {
                if existing.as_ref().is_some_and(|e| e.en != name.en) {
                    *existing = None;
                }
            })
            .or_insert(Some(name));
    }
}

fn names(en: &Site, loc: &Site, d: &mut Dictionary) {
    let mut set = NameSet::default();
    // Static items (currency, fragments, runes, essences...) by id.
    let statics = |site: &Site| -> BTreeMap<String, (String, String)> {
        groups(&site.statics)
            .iter()
            .flat_map(|g| {
                let group = g["id"].as_str().unwrap_or_default().to_string();
                entries(g).iter().filter_map(move |e| {
                    Some((
                        e["id"].as_str()?.to_string(),
                        (group.clone(), text(e, "text")?),
                    ))
                })
            })
            .collect()
    };
    let en_static = statics(en);
    for (id, (group, loc_text)) in statics(loc) {
        if let Some((_, en_text)) = en_static.get(&id) {
            let kind = if group == "Waystones" {
                NameKind::Base
            } else {
                NameKind::Currency
            };
            set.add(&loc_text, en_text, kind);
        }
    }
    // Items by category.
    let en_items = groups(&en.items);
    for loc_group in groups(&loc.items) {
        let Some(en_group) = en_items.iter().find(|g| g["id"] == loc_group["id"]) else {
            continue;
        };
        let kind = match loc_group["id"].as_str() {
            Some("gem") => NameKind::Gem,
            Some("currency") => NameKind::Currency,
            _ => NameKind::Base,
        };
        let split = |g: &Value| -> (Vec<Value>, Vec<Value>) {
            entries(g)
                .iter()
                .cloned()
                .partition(|e| e.get("name").is_none())
        };
        let (en_bases, en_uniques) = split(en_group);
        let (loc_bases, loc_uniques) = split(loc_group);
        if en_uniques.len() == loc_uniques.len() {
            for (e, l) in en_uniques.iter().zip(&loc_uniques) {
                if let (Some(en_name), Some(loc_name), Some(en_type), Some(loc_type)) = (
                    text(e, "name"),
                    text(l, "name"),
                    text(e, "type"),
                    text(l, "type"),
                ) {
                    set.add(&loc_name, &en_name, NameKind::Unique);
                    set.add(&loc_type, &en_type, kind);
                }
            }
        }
        let types = |list: &[Value]| -> Vec<String> {
            list.iter().filter_map(|e| text(e, "type")).collect()
        };
        for (en_type, loc_type) in align(&types(&en_bases), &types(&loc_bases), &set) {
            set.add(&loc_type, &en_type, kind);
        }
    }
    d.names = set
        .names
        .into_iter()
        .filter_map(|(k, v)| Some((k, v?)))
        .collect();
}

/// Base lists in the same order, where a localized list may be shorter (two bases with
/// the same localized name appear once). Names already known (from the uniques) anchor
/// the lists; between two anchors, runs of the same length are paired by position.
fn align(en: &[String], loc: &[String], known: &NameSet) -> Vec<(String, String)> {
    let mut anchors = vec![(0usize, 0usize)];
    let mut from = 0;
    for (j, l) in loc.iter().enumerate() {
        let Some(Some(name)) = known.names.get(l) else {
            continue;
        };
        if let Some(i) = en[from..].iter().position(|e| *e == name.en) {
            anchors.push((from + i, j));
            from += i + 1;
        }
    }
    anchors.push((en.len(), loc.len()));
    let mut pairs = Vec::new();
    for w in anchors.windows(2) {
        let ((ei, li), (ee, le)) = (w[0], w[1]);
        if ee.saturating_sub(ei) == le.saturating_sub(li) {
            pairs.extend(
                en[ei..ee.max(ei)]
                    .iter()
                    .zip(&loc[li..le.max(li)])
                    .map(|(e, l)| (e.clone(), l.clone())),
            );
        }
    }
    pairs
}

fn merge_labels(into: &mut Labels, extra: &Labels) {
    let pairs: [(&mut Vec<String>, &Vec<String>); 18] = [
        (&mut into.item_level, &extra.item_level),
        (&mut into.quality, &extra.quality),
        (&mut into.stack_size, &extra.stack_size),
        (&mut into.corrupted, &extra.corrupted),
        (&mut into.mirrored, &extra.mirrored),
        (&mut into.unidentified, &extra.unidentified),
        (&mut into.fractured_item, &extra.fractured_item),
        (&mut into.implicit, &extra.implicit),
        (&mut into.rune, &extra.rune),
        (&mut into.enchant, &extra.enchant),
        (&mut into.crafted, &extra.crafted),
        (&mut into.fractured, &extra.fractured),
        (&mut into.desecrated, &extra.desecrated),
        (&mut into.augmented, &extra.augmented),
        (&mut into.unmet, &extra.unmet),
        (&mut into.prefix, &extra.prefix),
        (&mut into.suffix, &extra.suffix),
        (&mut into.unique, &extra.unique),
    ];
    for (to, from) in pairs {
        for w in from {
            if !to.contains(w) {
                to.push(w.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn site(stats: Value, items: Value, statics: Value, rarity: &[(&str, &str)]) -> Site {
        let options: Vec<Value> = rarity
            .iter()
            .map(|(id, t)| json!({"id": id, "text": t}))
            .collect();
        Site {
            stats: json!({"result": [{"id": "explicit", "entries": stats}]}),
            items: json!({"result": [{"id": "accessory", "entries": items}]}),
            statics: json!({"result": [{"id": "Currency", "entries": statics}]}),
            filters: json!({"result": [{"id": "type_filters", "filters": [
                {"id": "rarity", "text": "R", "option": {"options": options}},
                {"id": "ilvl", "text": if rarity[0].1 == "Rare" { "Item Level" } else { "Nível do Item" }},
                {"id": "category", "option": {"options": [{"id": "accessory.ring", "text": if rarity[0].1 == "Rare" { "Ring" } else { "Anel" }}]}}
            ]}]}),
        }
    }

    /// Synthetic lists in the shape of the trade site's (texts from br.pathofexile.com,
    /// trimmed).
    #[test]
    fn pairs_by_id_and_position() {
        let en = site(
            json!([
                {"id": "explicit.stat_1", "text": "# to maximum Life"},
                {"id": "explicit.stat_2", "text": "#% increased Physical Damage (Local)"},
                {"id": "explicit.stat_3", "text": "Adds # to # Fire Damage"}
            ]),
            json!([{"type": "Sapphire Ring"}, {"type": "Ruby Ring", "name": "Blackflame", "flags": {"unique": true}}]),
            json!([{"id": "exalted", "text": "Exalted Orb"}]),
            &[("rare", "Rare")],
        );
        let br = site(
            json!([
                {"id": "explicit.stat_1", "text": "# de Vida máxima"},
                {"id": "explicit.stat_2", "text": "#% de aumento de Dano Físico (Local)"},
                {"id": "explicit.stat_3", "text": "Adiciona # a # de Dano de Fogo"}
            ]),
            json!([{"type": "Anel de Safira"}, {"type": "Anel de Rubi", "name": "Chama Negra", "flags": {"unique": true}}]),
            json!([{"id": "exalted", "text": "Orbe Exaltado"}]),
            &[("rare", "Raro")],
        );
        let rules = Rules {
            language: ClientLanguage::Portuguese,
            site: "https://br.pathofexile.com".into(),
            realm: Realm::International,
            supported: true,
            dat_language: None,
            labels: Labels::default(),
            notes: Vec::new(),
        };
        let d = build(&en, &br, &rules).unwrap();
        assert_eq!(d.rarities.get("Raro"), Some(&Rarity::Rare));
        assert_eq!(
            d.stats.get("# de vida máxima").unwrap(),
            "# to maximum Life"
        );
        assert_eq!(
            d.stats.get("#% de aumento de dano físico").unwrap(),
            "#% increased Physical Damage"
        );
        assert_eq!(d.names["Orbe Exaltado"].en, "Exalted Orb");
        assert_eq!(d.names["Orbe Exaltado"].kind, NameKind::Currency);
        assert_eq!(d.names["Chama Negra"].en, "Blackflame");
        assert_eq!(d.names["Anel de Safira"].en, "Sapphire Ring");
        assert_eq!(d.labels.item_level, ["Nível do Item"]);
        assert_eq!(d.classes["anel"], "Rings");
    }
}
