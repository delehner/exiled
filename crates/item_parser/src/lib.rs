//! Parser for Path of Exile 2 item text, as the game puts it on the clipboard with
//! Ctrl+C (simple) or Ctrl+Alt+C (advanced, with affix names, tiers and roll ranges).
//!
//! The parser reads the English client's text; [`lang`] translates the text of the other
//! supported clients to it first, with dictionaries built from the official trade site.

pub mod lang;
mod model;
mod mods;

pub use lang::{ClientLanguage, Dictionary, parse_localized};
pub use model::*;

use std::sync::LazyLock;

use regex::Regex;

pub(crate) const SEPARATOR: &str = "--------";
const GRANTS_SKILL: &str = "Grants Skill: ";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("text is empty")]
    Empty,
    #[error("not a Path of Exile item: missing `Rarity:` line")]
    MissingRarity,
    #[error("item header has no name or base type")]
    MissingBaseType,
    /// Looks like an item, but in a client language no loaded dictionary recognises.
    #[error("item text in a language without a loaded dictionary")]
    UnknownLanguage,
    /// Recognised language whose realm is not supported (Tencent).
    #[error("item text from an unsupported client: {0:?}")]
    UnsupportedLanguage(ClientLanguage),
}

/// Parses item text copied from the game.
pub fn parse(text: &str) -> Result<Item, ParseError> {
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    if text.is_empty() {
        return Err(ParseError::Empty);
    }

    let sections: Vec<Vec<&str>> = text
        .split(SEPARATOR)
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
        .filter(|s: &Vec<&str>| !s.is_empty())
        .collect();

    let (header, body) = sections.split_first().ok_or(ParseError::Empty)?;
    let mut item = parse_header(header)?;

    // Sections before `Item Level:` describe the base (properties, requirements, sockets);
    // after it come modifiers and descriptions.
    let mut seen_item_level = false;
    let mut seen_explicit_block = false;

    for (index, section) in body.iter().enumerate() {
        if let [single] = section.as_slice() {
            match *single {
                "Corrupted" => {
                    item.corrupted = true;
                    continue;
                }
                "Unidentified" => {
                    item.unidentified = true;
                    continue;
                }
                "Mirrored" => {
                    item.mirrored = true;
                    continue;
                }
                "Fractured Item" => {
                    item.fractured = true;
                    continue;
                }
                _ => {}
            }
            if let Some(note) = single.strip_prefix("Note: ") {
                item.note = Some(note.to_string());
                continue;
            }
            if let Some(level) = single.strip_prefix("Item Level: ") {
                item.item_level = level.trim().parse().ok();
                seen_item_level = true;
                continue;
            }
            if let Some(sockets) = single.strip_prefix("Sockets: ") {
                item.sockets = Some(sockets.trim().to_string());
                continue;
            }
        }

        // Gems: the first section is a tag line ("Spell, Repeatable") then the gem
        // properties; later `Key: value` sections describe the skill, not the gem.
        if item.rarity == Rarity::Gem {
            if index == 0 {
                let properties = match section.first() {
                    Some(first) if !first.contains(": ") => &section[1..],
                    _ => &section[..],
                };
                parse_properties(&mut item, properties);
                continue;
            }
            if !section[0].starts_with("Requires: ") && section[0] != "Requirements:" {
                continue;
            }
        }

        if section[0].starts_with("Requires: ") || section[0] == "Requirements:" {
            item.requirements = parse_requirements(section);
            continue;
        }

        // `Grants Skill: ...` sits in its own section after the item level; recognised
        // before the simple-text fallback below, which would take it as the explicit block.
        if section.iter().all(|l| l.starts_with(GRANTS_SKILL)) {
            item.granted_skills
                .extend(section.iter().filter_map(|l| parse_granted_skill(l)));
            continue;
        }

        if mods::is_advanced_section(section) {
            item.advanced = true;
            item.modifiers.extend(mods::parse_advanced(section));
            continue;
        }

        if let Some(kind) = mods::annotated_section_kind(section) {
            item.modifiers.extend(mods::parse_simple(section, kind));
            continue;
        }

        if !seen_item_level && is_property_section(section) {
            parse_properties(&mut item, section);
            continue;
        }

        // An advanced header we don't recognise: drop the section rather than turning the
        // header lines into bogus mods.
        if mods::is_header_like(section[0]) {
            continue;
        }

        // Simple text: the first plain section after the item level of a magic/rare/unique
        // item holds the explicit mods; later plain sections are flavour or usage text.
        if seen_item_level
            && !seen_explicit_block
            && !item.advanced
            && !item.unidentified
            && matches!(item.rarity, Rarity::Magic | Rarity::Rare | Rarity::Unique)
        {
            seen_explicit_block = true;
            item.modifiers
                .extend(mods::parse_simple(section, ModKind::Explicit));
        }
    }

    split_magic_name(&mut item);
    Ok(item)
}

/// A magic item's text has no base line: its one name line is "<prefix> <Base> <suffix>".
/// Advanced text names the affixes, so the base is that line without them, and the line
/// becomes the item's name. Simple text has no affix names: the line stays the base, as
/// the game wrote it (consumers that need the base look for a known base inside it).
fn split_magic_name(item: &mut Item) {
    if item.rarity != Rarity::Magic || item.name.is_some() {
        return;
    }
    let affix = |kind: ModKind| {
        item.modifiers
            .iter()
            .filter(|m| m.kind == kind)
            .filter_map(|m| m.name.as_deref())
            .map(str::trim)
            .find(|n| !n.is_empty())
    };
    let line = item.base_type.trim();
    let mut base = line;
    if let Some(prefix) = affix(ModKind::Prefix)
        && let Some(rest) = base.strip_prefix(prefix)
        && rest.starts_with(' ')
    {
        base = rest.trim_start();
    }
    if let Some(suffix) = affix(ModKind::Suffix)
        && let Some(rest) = base.strip_suffix(suffix)
        && rest.ends_with(' ')
    {
        base = rest.trim_end();
    }
    if base.len() < line.len() && !base.is_empty() {
        let base = base.to_string();
        item.name = Some(line.to_string());
        item.base_type = base;
    }
}

/// The base of a magic item whose name line [`parse`] could not split (simple text, which
/// names no affixes): the longest run of whole words of the line that `is_base` knows, as
/// "Gauze Wraps" in "Glinting Gauze Wraps of Skill". Takes it as `base_type` and the line as
/// `name`; `false` (item unchanged) when the item is not such a magic item or no run is a
/// known base.
pub fn resolve_magic_base(item: &mut Item, is_base: impl Fn(&str) -> bool) -> bool {
    if item.rarity != Rarity::Magic || item.name.is_some() {
        return false;
    }
    let line = item.base_type.trim().to_string();
    let words: Vec<&str> = line.split(' ').filter(|w| !w.is_empty()).collect();
    let mut best: Option<String> = None;
    for start in 0..words.len() {
        for end in (start + 1..=words.len()).rev() {
            let run = words[start..end].join(" ");
            if best.as_ref().is_some_and(|b| b.len() >= run.len()) {
                break;
            }
            if is_base(&run) {
                best = Some(run);
                break;
            }
        }
    }
    let Some(base) = best else {
        return false;
    };
    if base != line {
        item.name = Some(line);
    }
    item.base_type = base;
    true
}

fn parse_header(header: &[&str]) -> Result<Item, ParseError> {
    let mut item_class = None;
    let mut rarity = None;
    let mut names = Vec::new();

    for line in header {
        if let Some(class) = line.strip_prefix("Item Class: ") {
            item_class = Some(class.trim().to_string());
        } else if let Some(r) = line.strip_prefix("Rarity: ") {
            rarity = Some(Rarity::parse(r));
        } else {
            names.push(*line);
        }
    }

    let rarity = rarity.ok_or(ParseError::MissingRarity)?;
    let (name, base_type) = match names.as_slice() {
        [] => return Err(ParseError::MissingBaseType),
        [base] => (None, base.to_string()),
        [name, base, ..] => (Some(name.to_string()), base.to_string()),
    };

    static WAYSTONE_TIER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\(Tier (\d+)\)").expect("valid regex"));
    let waystone_tier = WAYSTONE_TIER
        .captures(&base_type)
        .and_then(|c| c[1].parse().ok());

    Ok(Item {
        item_class,
        rarity,
        name,
        base_type,
        item_level: None,
        quality: None,
        requirements: Requirements::default(),
        properties: Vec::new(),
        sockets: None,
        stack_size: None,
        waystone_tier,
        corrupted: false,
        unidentified: false,
        mirrored: false,
        fractured: false,
        gem_level: None,
        note: None,
        modifiers: Vec::new(),
        granted_skills: Vec::new(),
        advanced: false,
        language: ClientLanguage::English,
    })
}

/// Handles both `Requires: Level 79, 89 (unmet) Str, 89 Dex` and the older multi-line
/// `Requirements:` / `Level: 65` / `Str: 121` layout.
fn parse_requirements(section: &[&str]) -> Requirements {
    let mut req = Requirements::default();
    let mut set = |key: &str, value: Option<u32>| match key {
        "Level" => req.level = value,
        "Str" => req.str = value,
        "Dex" => req.dex = value,
        "Int" => req.int = value,
        _ => {}
    };

    if let Some(rest) = section[0].strip_prefix("Requires: ") {
        for part in rest.split(',') {
            let part = strip_annotations(part);
            let words: Vec<&str> = part.split_whitespace().collect();
            match words.as_slice() {
                ["Level", n] => set("Level", n.parse().ok()),
                [n, attr] => set(attr, n.parse().ok()),
                _ => {}
            }
        }
    } else {
        for line in &section[1..] {
            if let Some((key, value)) = line.split_once(": ") {
                set(key.trim(), strip_annotations(value).trim().parse().ok());
            }
        }
    }
    req
}

/// A section whose first line is `Key: value`. Later lines may be free text, as in
/// flasks ("Recovers 1104 Life over 3 Seconds") or runes ("Rune", "Limited to: 1").
fn is_property_section(section: &[&str]) -> bool {
    section.first().is_some_and(|l| {
        l.split_once(": ")
            .is_some_and(|(k, _)| !k.is_empty() && !k.contains(['{', '}']))
    })
}

/// The value of a stack size line, `1,041/40` in English and `1.041/40`, `1 041/40` or
/// with a no-break space in the other client languages: `,` `.` space and the no-break
/// spaces are only thousands separators.
pub(crate) fn parse_stack_size(value: &str) -> Option<StackSize> {
    let c = STACK_SIZE.captures(value.trim())?;
    let number = |text: &str| -> Option<u32> {
        text.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .ok()
    };
    Some(StackSize {
        current: number(&c[1])?,
        max: number(&c[2])?,
    })
}

/// A stack size value: two numbers around a slash, with thousands separators.
pub(crate) static STACK_SIZE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9][0-9,.\s]*?)\s*/\s*([0-9][0-9,.\s]*)$").expect("valid regex")
});

fn parse_properties(item: &mut Item, section: &[&str]) {
    static QUALITY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\+?(\d+)%").expect("valid regex"));
    static LEADING_NUMBER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(\d+)").expect("valid regex"));

    for line in section {
        if let Some(skill) = parse_granted_skill(line) {
            item.granted_skills.push(skill);
            continue;
        }
        let Some((name, raw)) = line.split_once(": ") else {
            continue;
        };
        let augmented = raw.contains("(augmented)");
        let value = strip_annotations(raw).trim().to_string();

        match name {
            // `Quality (Lightning Modifiers): +20%` on rings and amulets.
            _ if name == "Quality" || name.starts_with("Quality (") => {
                item.quality = QUALITY.captures(&value).and_then(|c| c[1].parse().ok());
            }
            "Level" if item.rarity == Rarity::Gem => {
                item.gem_level = LEADING_NUMBER
                    .captures(&value)
                    .and_then(|c| c[1].parse().ok());
            }
            "Stack Size" => {
                item.stack_size = parse_stack_size(&value);
            }
            _ => {}
        }

        item.properties.push(Property {
            name: name.to_string(),
            value,
            augmented,
        });
    }
}

/// `Grants Skill: Level 18 Eternal Rage` → Eternal Rage, level 18. The level is optional.
fn parse_granted_skill(line: &str) -> Option<GrantedSkill> {
    static LEVEL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^Level (\d+) (.+)$").expect("valid regex"));
    let rest = strip_annotations(line.strip_prefix(GRANTS_SKILL)?);
    let (name, level) = match LEVEL.captures(&rest) {
        Some(c) => (c[2].trim().to_string(), c[1].parse().ok()),
        None => (rest, None),
    };
    (!name.is_empty()).then_some(GrantedSkill { name, level })
}

/// Removes "(augmented)", "(unmet)" and similar markers, keeping damage-type markers
/// inside values such as "27-36 (fire), 9-13 (cold)".
fn strip_annotations(s: &str) -> String {
    static ANNOTATION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\s*\((augmented|unmet)\)").expect("valid regex"));
    ANNOTATION.replace_all(s, "").trim().to_string()
}

/// The effect text of an item that has no modifier lines: the description sections of the
/// copied text (an omen's "while this item is active...", a rune's note), each section's
/// wrapped lines joined into one. Sections that are `Key: value` properties (stack size,
/// limits) or instructions are left out, and so is the header. For "what does this do" on
/// items whose effect the parser keeps nowhere else; empty when there is none.
pub fn effect_lines(text: &str) -> Vec<String> {
    let mut sections: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines().map(str::trim) {
        if line == "--------" {
            sections.push(Vec::new());
        } else if !line.is_empty()
            && let Some(last) = sections.last_mut()
        {
            last.push(line);
        }
    }
    sections
        .into_iter()
        .skip(1)
        .filter(|s| {
            !s.is_empty()
                && !s.iter().any(|l| {
                    let lower = l.to_lowercase();
                    lower.starts_with("right click")
                        || lower.starts_with("shift click")
                        || lower.starts_with("place into")
                        || lower.starts_with("note:")
                })
                && !s[0]
                    .split_once(": ")
                    .is_some_and(|(k, _)| k.chars().count() <= 30 && !k.contains(['.', ',', '%']))
        })
        .map(|s| s.join(" "))
        .take(3)
        .collect()
}

#[cfg(test)]
mod effect_tests {
    use super::effect_lines;

    #[test]
    fn omens_give_their_description_joined() {
        let text = "Item Class: Omen\nRarity: Currency\nOlroth's Saga\n--------\nStack Size: 3/10\n--------\nWhile this item is active in your inventory your next Logbook\nguarantees an Olroth encounter in the revealed Biome\n--------\nRight click to use.\n";
        assert_eq!(
            effect_lines(text),
            [
                "While this item is active in your inventory your next Logbook guarantees an Olroth encounter in the revealed Biome"
            ]
        );
    }

    #[test]
    fn properties_and_plain_items_give_nothing() {
        assert!(
            effect_lines(
                "Item Class: Rings\nRarity: Rare\nX\nGold Ring\n--------\nItem Level: 80\n"
            )
            .is_empty()
        );
        assert!(effect_lines("garbage").is_empty());
    }
}
