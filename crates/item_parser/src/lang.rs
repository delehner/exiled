//! Item text from a game client in another language.
//!
//! The parser reads English text. Text from a localized client is first translated to the
//! English layout with a [`Dictionary`] built from the official trade site of that language
//! (`/api/trade2/data/{stats,items,static,filters}`, by `cargo xtask item-text`), then
//! parsed as usual. Mod lines map through the trade stat id both languages share, so the
//! trade search (by stat id) is language-neutral; names map through the trade item and
//! currency lists; the header and markers are read by structure where the trade data has
//! no wording for them. The dictionaries are game data (Grinding Gear Games): never in git,
//! published and downloaded like the crafting data.
//!
//! What a dictionary cannot translate stays as the game wrote it: an unknown mod line is
//! skipped by the trade search and shown as "not searched", never guessed.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{Item, ParseError, Rarity, SEPARATOR};

/// Language of the game client that produced the item text.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum ClientLanguage {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    Portuguese,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "ru")]
    Russian,
    #[serde(rename = "ja")]
    Japanese,
    #[serde(rename = "ko")]
    Korean,
    #[serde(rename = "zh-CN")]
    ChineseSimplified,
}

impl ClientLanguage {
    pub const ALL: [Self; 7] = [
        Self::English,
        Self::Portuguese,
        Self::Spanish,
        Self::Russian,
        Self::Japanese,
        Self::Korean,
        Self::ChineseSimplified,
    ];

    /// BCP 47 tag, the same the UI uses for its own language.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Portuguese => "pt-BR",
            Self::Spanish => "es",
            Self::Russian => "ru",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::ChineseSimplified => "zh-CN",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }
}

/// Where a client plays and trades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Realm {
    /// pathofexile.com and its language subdomains: same leagues, same trade index.
    #[default]
    International,
    /// Kakao Games (Korea): same league ids as the international realm; its trade site
    /// (poe.kakaogames.com) needs a Kakao login.
    Kakao,
    /// Tencent (mainland China): its own leagues and trade site (poe.game.qq.com), with a
    /// QQ login. Not supported: prices from the international realm would be wrong there.
    Tencent,
}

/// Words the dictionary uses to recognise lines the trade data has no text for. Each list
/// holds every spelling seen for one English keyword; empty means "read by structure".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Labels {
    pub item_level: Vec<String>,
    pub quality: Vec<String>,
    pub stack_size: Vec<String>,
    pub corrupted: Vec<String>,
    pub mirrored: Vec<String>,
    pub unidentified: Vec<String>,
    pub fractured_item: Vec<String>,
    /// Trailing markers of simple text ("(implicit)", "(rune)"...).
    pub implicit: Vec<String>,
    pub rune: Vec<String>,
    pub enchant: Vec<String>,
    pub crafted: Vec<String>,
    pub fractured: Vec<String>,
    pub desecrated: Vec<String>,
    /// Value annotations ("(augmented)", "(unmet)").
    pub augmented: Vec<String>,
    pub unmet: Vec<String>,
    /// Words of the advanced `{ ... }` headers ("Prefix", "Suffix"...).
    pub prefix: Vec<String>,
    pub suffix: Vec<String>,
    pub unique: Vec<String>,
}

/// What a localized name is in English.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Name {
    pub en: String,
    pub kind: NameKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    Base,
    Unique,
    Currency,
    Gem,
}

/// Everything needed to read the item text of one client language.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dictionary {
    pub language: ClientLanguage,
    pub realm: Realm,
    /// `false`: the language is recognised only to say it is not supported.
    pub supported: bool,
    /// Localized rarity word → rarity (`Rarity:` value).
    pub rarities: BTreeMap<String, Rarity>,
    #[serde(default)]
    pub labels: Labels,
    /// Localized trade category (singular, lower case) → English `Item Class:` value.
    #[serde(default)]
    pub classes: BTreeMap<String, String>,
    /// Localized base, unique, currency or gem name → English.
    #[serde(default)]
    pub names: BTreeMap<String, Name>,
    /// [`normalize`]d localized stat text → English stat text (as the trade list has it,
    /// without the "(Local)" suffix).
    #[serde(default)]
    pub stats: BTreeMap<String, String>,
}

/// Rarity words of one language, enough to tell which dictionary a text needs before
/// downloading it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Detector {
    pub language: ClientLanguage,
    pub rarities: Vec<String>,
}

impl Dictionary {
    /// English base, unique, currency and gem name → this language's name (the first in
    /// order when several read as the same English), for showing game names translated.
    pub fn localized_names(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (local, name) in &self.names {
            out.entry(name.en.clone()).or_insert_with(|| local.clone());
        }
        out
    }

    pub fn detector(&self) -> Detector {
        Detector {
            language: self.language,
            rarities: self.rarities.keys().cloned().collect(),
        }
    }
}

/// Format of the published dictionary files and their index.
pub const FORMAT: u32 = 1;

/// `index.json` of the published dictionaries (`updates/data/item-text/`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Index {
    pub format: u32,
    pub generated: String,
    pub languages: Vec<IndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    pub language: ClientLanguage,
    pub realm: Realm,
    pub supported: bool,
    pub path: String,
    pub sha256: String,
    pub size: u64,
    /// Rarity words, to tell the language of a text before downloading its file.
    pub rarities: Vec<String>,
}

/// Published file: one dictionary with where it came from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Published {
    pub format: u32,
    pub generated: String,
    pub source: String,
    pub attribution: String,
    /// From the rules file: where each hand-written label came from.
    pub notes: Vec<String>,
    pub dictionary: Dictionary,
}

impl IndexEntry {
    pub fn detector(&self) -> Detector {
        Detector {
            language: self.language,
            rarities: self.rarities.clone(),
        }
    }
}

/// Parses item text from any client language: English directly, another language through
/// the first dictionary that recognises it.
pub fn parse_localized(text: &str, dictionaries: &[Dictionary]) -> Result<Item, ParseError> {
    let normalized = text.replace("\r\n", "\n");
    if is_english(&normalized) {
        return crate::parse(&normalized);
    }
    let detectors: Vec<Detector> = dictionaries.iter().map(Dictionary::detector).collect();
    let candidates = candidates(&normalized, &detectors);
    // Languages that share rarity words (Portuguese and Spanish: "Raro") are told apart by
    // how many lines each dictionary knows.
    let Some((dictionary, known)) = dictionaries
        .iter()
        .filter(|d| candidates.contains(&d.language))
        .map(|d| (d, known_lines(&normalized, d)))
        .max_by_key(|(d, known)| (*known, std::cmp::Reverse(d.language)))
    else {
        return Err(not_english_error(&normalized));
    };
    // Without a rarity word, at least one line must be known: a German item is not
    // Portuguese just because both use Latin letters.
    let has_rarity = translate_rarity(&normalized, dictionary);
    if known == 0 && !has_rarity {
        return Err(not_english_error(&normalized));
    }
    let language = dictionary.language;
    if !dictionary.supported {
        return Err(ParseError::UnsupportedLanguage(language));
    }
    let english = translate(&normalized, dictionary);
    let mut item = crate::parse(&english)?;
    item.language = language;
    Ok(item)
}

/// Error for text that is neither English nor recognised by any dictionary: looks like
/// an item (a header and `--------` sections) → [`ParseError::UnknownLanguage`].
pub fn not_english_error(text: &str) -> ParseError {
    let text = text.trim();
    if text.is_empty() {
        return ParseError::Empty;
    }
    let sections = text
        .split(SEPARATOR)
        .filter(|s| !s.trim().is_empty())
        .count();
    let header_pairs = text
        .split(SEPARATOR)
        .next()
        .map_or(0, |h| h.lines().filter(|l| key_value(l).is_some()).count());
    if sections >= 2 && header_pairs >= 1 {
        ParseError::UnknownLanguage
    } else {
        ParseError::MissingRarity
    }
}

/// English text has a `Rarity: ` line in its header.
pub fn is_english(text: &str) -> bool {
    text.split(SEPARATOR)
        .next()
        .is_some_and(|h| h.lines().any(|l| l.trim().starts_with("Rarity: ")))
}

/// Languages whose rarity word is the value of a header line, best first (more header
/// values recognised). Several when languages share the words; empty when none fits.
pub fn candidates(text: &str, detectors: &[Detector]) -> Vec<ClientLanguage> {
    let Some(header) = text.split(SEPARATOR).next() else {
        return Vec::new();
    };
    let values: Vec<String> = header
        .lines()
        .filter_map(key_value)
        .map(|(_, v)| v.to_lowercase())
        .collect();
    let mut scored: Vec<(ClientLanguage, usize)> = detectors
        .iter()
        .map(|d| {
            let hits = d
                .rarities
                .iter()
                .filter(|w| values.iter().any(|v| v == &w.to_lowercase()))
                .count();
            (d.language, hits)
        })
        .filter(|(_, hits)| *hits > 0)
        .collect();
    let best = scored.iter().map(|(_, h)| *h).max().unwrap_or(0);
    scored.retain(|(_, h)| *h == best);
    scored.sort();
    if !scored.is_empty() {
        return scored.into_iter().map(|(l, _)| l).collect();
    }
    // Currency and gems carry a rarity word the trade data does not list: the script of
    // the header tells the language, or the few that share it.
    by_script(header)
        .into_iter()
        .filter(|l| detectors.iter().any(|d| d.language == *l))
        .collect()
}

/// Languages written in the script of the text's letters.
fn by_script(text: &str) -> Vec<ClientLanguage> {
    use ClientLanguage::*;
    let has = |range: std::ops::RangeInclusive<char>| text.chars().any(|c| range.contains(&c));
    if has('\u{3040}'..='\u{30FF}') {
        vec![Japanese]
    } else if has('\u{AC00}'..='\u{D7AF}') || has('\u{1100}'..='\u{11FF}') {
        vec![Korean]
    } else if has('\u{4E00}'..='\u{9FFF}') {
        vec![ChineseSimplified, Japanese]
    } else if has('\u{0400}'..='\u{04FF}') {
        vec![Russian]
    } else if text.chars().any(|c| c.is_ascii_alphabetic()) {
        vec![Portuguese, Spanish]
    } else {
        Vec::new()
    }
}

/// Header names and mod lines the dictionary knows.
fn known_lines(text: &str, d: &Dictionary) -> usize {
    text.lines()
        .map(str::trim)
        .filter(|l| {
            d.names.contains_key(*l) || {
                let (template, _) = template_of(l);
                d.stats.contains_key(&normalize(&template))
            }
        })
        .count()
}

/// `Key: value` with an ASCII or full-width colon; `None` for plain lines.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    let (i, sep) = line.char_indices().find(|(_, c)| *c == ':' || *c == '：')?;
    let key = line[..i].trim();
    let value = line[i + sep.len_utf8()..].trim();
    (!key.is_empty() && !value.is_empty() && !key.contains(['{', '}'])).then_some((key, value))
}

/// Same rules as the trade stat matching: lower case, "+#" → "#", single spaces.
pub fn normalize(template: &str) -> String {
    let lower = template.to_lowercase().replace("+#", "#").replace('＋', "");
    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A number with its sign and advanced roll range, as written: `+15`, `-5(-10--5)`, `1.5`.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[+-]?\d+(?:[.,]\d+)?(?:\(-?\d+(?:[.,]\d+)?-(?:-?\d+(?:[.,]\d+)?)\))?")
        .expect("valid regex")
});

/// Line → (template with `#`, the numbers as written).
fn template_of(line: &str) -> (String, Vec<&str>) {
    let mut template = String::with_capacity(line.len());
    let mut numbers = Vec::new();
    let mut last = 0;
    for m in NUMBER.find_iter(line) {
        template.push_str(&line[last..m.start()]);
        template.push('#');
        numbers.push(m.as_str());
        last = m.end();
    }
    template.push_str(&line[last..]);
    (template, numbers)
}

/// English stat text with the localized numbers put back in order. `None` when the counts
/// differ.
fn fill(english: &str, numbers: &[&str]) -> Option<String> {
    if english.matches('#').count() != numbers.len() {
        return None;
    }
    let mut out = String::with_capacity(english.len() + 8);
    let mut numbers = numbers.iter();
    for c in english.chars() {
        if c == '#' {
            let n = numbers.next()?;
            // "+#% total..." already has the sign.
            if out.ends_with('+') {
                out.push_str(n.trim_start_matches('+'));
            } else {
                out.push_str(n);
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// Translates localized item text to the English layout the parser reads.
pub fn translate(text: &str, d: &Dictionary) -> String {
    let sections: Vec<Vec<&str>> = text
        .split(SEPARATOR)
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
        .filter(|s: &Vec<&str>| !s.is_empty())
        .collect();
    let Some((header, body)) = sections.split_first() else {
        return String::new();
    };
    let mut out: Vec<Translated> = Vec::with_capacity(sections.len());
    out.push(Translated::fixed(translate_header(header, d)));
    let mut seen_item_level = false;
    // One header the labels cannot read: all headers go, and the mods are read as simple
    // text, so prefix and suffix are never guessed.
    let keep_headers = !body
        .iter()
        .flatten()
        .any(|l| is_header_like(l) && advanced_header(l, d).is_none());
    for section in body {
        if let [single] = section.as_slice()
            && let Some(line) = single_line(single, d, &mut seen_item_level)
        {
            out.push(Translated::fixed(line));
            continue;
        }
        let mut t = Translated::default();
        for (i, line) in section.iter().enumerate() {
            if is_header_like(line) {
                t.had_header = true;
                if keep_headers && let Some(h) = advanced_header(line, d) {
                    t.lines.push(h);
                    t.known_kind = true;
                }
                continue;
            }
            if !seen_item_level && let Some((key, value)) = key_value(line) {
                t.lines.push(property(key, value, i, d));
                continue;
            }
            let m = mod_line(line, d);
            t.stats += usize::from(m.matched);
            t.known_kind |= m.known_marker;
            t.unknown_marker |= m.unknown_marker;
            t.lines.push(m.text);
        }
        t.mods = seen_item_level;
        out.push(t);
    }
    // Mod sections whose kind the labels could not tell: the last one with stats holds the
    // explicit mods; earlier ones (implicits, runes) are marked implicit, as the game lists
    // them first. Searching a rune line as implicit finds nothing and is reported.
    if let Some(last) = out.iter().rposition(|t| t.mods && t.stats > 0) {
        for t in &mut out[..last] {
            let unknown = !t.known_kind && (t.had_header && !keep_headers || t.unknown_marker);
            if t.mods && t.stats > 0 && unknown {
                for line in &mut t.lines {
                    line.push_str(" (implicit)");
                }
            }
        }
    }
    out.into_iter()
        .filter(|t| !t.lines.is_empty())
        .map(|t| t.lines.join("\n"))
        .collect::<Vec<_>>()
        .join(&format!("\n{SEPARATOR}\n"))
}

/// One section after translation, with what the positional fallback needs.
#[derive(Default)]
struct Translated {
    lines: Vec<String>,
    /// After the item level: modifiers, not properties.
    mods: bool,
    /// Lines that matched a stat.
    stats: usize,
    had_header: bool,
    /// A header or marker the labels recognised.
    known_kind: bool,
    /// A trailing "(...)" marker the labels did not know.
    unknown_marker: bool,
}

impl Translated {
    fn fixed(line: String) -> Self {
        Self {
            lines: vec![line],
            ..Self::default()
        }
    }
}

fn translate_header(header: &[&str], d: &Dictionary) -> String {
    let mut class = None;
    let mut rarity = None;
    let mut names = Vec::new();
    for line in header {
        match key_value(line) {
            Some((_, value)) if rarity.is_none() && rarity_of(value, d).is_some() => {
                rarity = rarity_of(value, d);
            }
            Some((_, value)) if class.is_none() && rarity.is_none() => {
                class = Some(class_of(value, d).unwrap_or_else(|| value.to_string()));
            }
            Some(_) => {}
            None => names.push(*line),
        }
    }
    // Currency and gems: rarity words the trade data does not list; the name tells.
    let base = names.last().and_then(|n| d.names.get(*n));
    let rarity = rarity.unwrap_or(match base.map(|n| n.kind) {
        Some(NameKind::Currency) => Rarity::Currency,
        Some(NameKind::Gem) => Rarity::Gem,
        _ => Rarity::Other,
    });
    let mut lines = Vec::new();
    if let Some(class) = class {
        lines.push(format!("Item Class: {class}"));
    }
    lines.push(format!("Rarity: {}", rarity_word(rarity)));
    let last = names.len().saturating_sub(1);
    for (i, name) in names.iter().enumerate() {
        let english = d.names.get(*name).filter(|n| {
            // The first of two lines is a unique's or rare's name; the last is the base.
            if i == last {
                n.kind != NameKind::Unique
            } else {
                n.kind == NameKind::Unique
            }
        });
        lines.push(english.map_or_else(|| name.to_string(), |n| n.en.clone()));
    }
    lines.join("\n")
}

/// A header value is one of the dictionary's rarity words.
fn translate_rarity(text: &str, d: &Dictionary) -> bool {
    text.split(SEPARATOR).next().is_some_and(|h| {
        h.lines()
            .filter_map(key_value)
            .any(|(_, v)| rarity_of(v, d).is_some())
    })
}

fn rarity_of(value: &str, d: &Dictionary) -> Option<Rarity> {
    let value = value.to_lowercase();
    d.rarities
        .iter()
        .find(|(w, _)| w.to_lowercase() == value)
        .map(|(_, r)| *r)
}

fn rarity_word(r: Rarity) -> &'static str {
    match r {
        Rarity::Normal => "Normal",
        Rarity::Magic => "Magic",
        Rarity::Rare => "Rare",
        Rarity::Unique => "Unique",
        Rarity::Currency => "Currency",
        Rarity::Gem => "Gem",
        Rarity::QuestItem => "Quest",
        Rarity::Other => "Other",
    }
}

/// Localized `Item Class:` value (plural) → English, through the singular trade category
/// names: every word of the category starts like the matching word of the class.
fn class_of(value: &str, d: &Dictionary) -> Option<String> {
    let value = value.to_lowercase();
    if let Some(c) = d.classes.get(&value) {
        return Some(c.clone());
    }
    let words: Vec<&str> = value.split_whitespace().collect();
    d.classes
        .iter()
        .filter(|(singular, _)| {
            let s: Vec<&str> = singular.split_whitespace().collect();
            s.len() == words.len() && s.iter().zip(&words).all(|(a, b)| same_stem(a, b))
        })
        .max_by_key(|(singular, _)| singular.len())
        .map(|(_, c)| c.clone())
}

/// "arco" ~ "arcos", "одноручный" ~ "одноручные": a shared start of all but the last two
/// letters of the shorter word (at least three).
fn same_stem(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let shorter = a.len().min(b.len());
    let need = shorter.saturating_sub(2).max(3);
    shorter >= need && a.iter().zip(&b).take_while(|(x, y)| x == y).count() >= need
}

fn matches_any(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|w| w.to_lowercase() == text)
}

/// One-line sections: item level, corrupted, mirrored, unidentified, fractured.
fn single_line(line: &str, d: &Dictionary, seen_item_level: &mut bool) -> Option<String> {
    let l = &d.labels;
    if let Some((key, value)) = key_value(line) {
        // By label, or by shape: the only one-line `Key: <number>` section of an item.
        let numeric = !value.is_empty() && value.chars().all(|c| c.is_ascii_digit());
        if !*seen_item_level && (matches_any(key, &l.item_level) || numeric) {
            *seen_item_level = true;
            return Some(format!("Item Level: {value}"));
        }
        return None;
    }
    for (words, english) in [
        (&l.corrupted, "Corrupted"),
        (&l.mirrored, "Mirrored"),
        (&l.unidentified, "Unidentified"),
        (&l.fractured_item, "Fractured Item"),
    ] {
        if matches_any(line, words) {
            return Some(english.to_string());
        }
    }
    None
}

/// `Key: value` before the item level: quality and stack size by label or by the shape of
/// the value; other properties keep their localized name (shown, never searched).
fn property(key: &str, value: &str, index: usize, d: &Dictionary) -> String {
    static QUALITY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\+\d+%").expect("valid regex"));
    static STACK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\d,.\s]+/\s*[\d,.\s]+$").expect("valid regex"));
    let value = annotations(value, d);
    let bare = value
        .replace("(augmented)", "")
        .replace("(unmet)", "")
        .trim()
        .to_string();
    let name = if matches_any(key, &d.labels.quality) || (index == 0 && QUALITY.is_match(&bare)) {
        "Quality"
    } else if matches_any(key, &d.labels.stack_size) || STACK.is_match(&bare) {
        "Stack Size"
    } else {
        key
    };
    format!("{name}: {value}")
}

/// Localized "(augmented)" / "(unmet)" → English.
fn annotations(text: &str, d: &Dictionary) -> String {
    let mut out = text.to_string();
    for (words, english) in [
        (&d.labels.augmented, "(augmented)"),
        (&d.labels.unmet, "(unmet)"),
    ] {
        for w in words {
            out = out.replace(w.as_str(), english);
        }
    }
    out
}

fn is_header_like(line: &str) -> bool {
    line.starts_with("{ ") && line.ends_with(" }")
}

/// `{ Префикс "Name" (Уровень: 1) — Tags }` → `{ Prefix Modifier "Name" (Tier: 1) }`. The
/// kind comes from the label words; `None` when none fits (the caller then drops every
/// header and reads the mods as simple text, never guessing prefix or suffix).
fn advanced_header(line: &str, d: &Dictionary) -> Option<String> {
    static QUOTED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""([^"]*)"|“([^”]*)”|「([^」]*)」"#).expect("valid regex"));
    static TIER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[(（][^)）\d]*[:：]\s*(\d+)[)）]").expect("valid regex"));
    let inner = line.trim_start_matches("{ ").trim_end_matches(" }");
    let lower = inner.to_lowercase();
    let has = |words: &[String]| words.iter().any(|w| lower.contains(&w.to_lowercase()));
    let l = &d.labels;
    let kind = [
        (&l.implicit, "Implicit"),
        (&l.prefix, "Prefix"),
        (&l.suffix, "Suffix"),
        (&l.unique, "Unique"),
        (&l.rune, "Rune"),
        (&l.enchant, "Enchant"),
    ]
    .into_iter()
    .find(|(w, _)| has(w))
    .map(|(_, k)| k)?;
    let mut flags = String::new();
    for (words, flag) in [
        (&l.fractured, "Fractured "),
        (&l.desecrated, "Desecrated "),
        (&l.crafted, "Crafted "),
    ] {
        if has(words) {
            flags.push_str(flag);
        }
    }
    let name = QUOTED.captures(inner).map(|c| {
        c.iter()
            .skip(1)
            .flatten()
            .next()
            .map_or("", |m| m.as_str())
            .to_string()
    });
    let tier = TIER.captures(inner).map(|c| c[1].to_string());
    let mut out = format!("{{ {flags}{kind} Modifier");
    if let Some(name) = name {
        out.push_str(&format!(" \"{name}\""));
    }
    if let Some(tier) = tier {
        out.push_str(&format!(" (Tier: {tier})"));
    }
    out.push_str(" }");
    Some(out)
}

struct ModLineOut {
    text: String,
    matched: bool,
    known_marker: bool,
    unknown_marker: bool,
}

/// A mod line: trailing markers to English, the stat text through the trade stat id. A
/// trailing "(...)" the labels do not know is dropped when the line matches without it.
fn mod_line(line: &str, d: &Dictionary) -> ModLineOut {
    static TRAILING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s*[(（][^()（）]*[)）]$").expect("valid regex"));
    let l = &d.labels;
    let mut text = line.trim();
    let mut markers = Vec::new();
    'strip: loop {
        for (words, english) in [
            (&l.implicit, "(implicit)"),
            (&l.rune, "(rune)"),
            (&l.enchant, "(enchant)"),
            (&l.crafted, "(crafted)"),
            (&l.fractured, "(fractured)"),
            (&l.desecrated, "(desecrated)"),
        ] {
            for w in words.iter().filter(|w| w.starts_with(['(', '（'])) {
                if let Some(rest) = text.strip_suffix(w.as_str()) {
                    markers.insert(0, english);
                    text = rest.trim_end();
                    continue 'strip;
                }
            }
        }
        break;
    }
    let lookup = |t: &str| {
        let (template, numbers) = template_of(t);
        d.stats
            .get(&normalize(&template))
            .and_then(|e| fill(e, &numbers))
    };
    let mut unknown_marker = false;
    let english = lookup(text).or_else(|| {
        let m = TRAILING.find(text)?;
        let found = lookup(&text[..m.start()])?;
        unknown_marker = true;
        Some(found)
    });
    let matched = english.is_some();
    let mut out = english.unwrap_or_else(|| text.to_string());
    for m in &markers {
        out.push(' ');
        out.push_str(m);
    }
    ModLineOut {
        text: out,
        matched,
        known_marker: !markers.is_empty(),
        unknown_marker,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_keep_numbers_as_written() {
        let (t, n) = template_of("+15(12-18)% de Resistência a Fogo");
        assert_eq!(t, "#% de Resistência a Fogo");
        assert_eq!(n, ["+15(12-18)"]);
        assert_eq!(normalize("+#%  de   Resistência"), "#% de resistência");
    }

    #[test]
    fn fill_keeps_the_sign_once() {
        assert_eq!(
            fill("# to maximum Life", &["+30"]).as_deref(),
            Some("+30 to maximum Life")
        );
        assert_eq!(
            fill("+#% total to Fire Resistance", &["+30"]).as_deref(),
            Some("+30% total to Fire Resistance")
        );
        assert_eq!(fill("Adds # to # Fire Damage", &["1"]), None);
    }

    #[test]
    fn stems() {
        assert!(same_stem("arco", "arcos"));
        assert!(same_stem("одноручный", "одноручные"));
        assert!(!same_stem("anel", "arco"));
    }

    #[test]
    fn localized_names_go_from_english() {
        let mut d = Dictionary::default();
        for (local, en) in [
            ("Orbe Exaltado", "Exalted Orb"),
            ("Anel de Ferro", "Iron Ring"),
        ] {
            d.names.insert(
                local.into(),
                Name {
                    en: en.into(),
                    kind: NameKind::Currency,
                },
            );
        }
        let names = d.localized_names();
        assert_eq!(names["Exalted Orb"], "Orbe Exaltado");
        assert_eq!(names["Iron Ring"], "Anel de Ferro");
    }

    #[test]
    fn colon_variants() {
        assert_eq!(key_value("稀有度: 稀有"), Some(("稀有度", "稀有")));
        assert_eq!(key_value("ノコキレヒ：ムリ"), Some(("ノコキレヒ", "ムリ")));
        assert_eq!(key_value("Sem dois pontos"), None);
    }
}
