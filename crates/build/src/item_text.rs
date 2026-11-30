//! Converts PoB's item text to the game's Ctrl+C layout so `item_parser` can read it.
//!
//! PoB's format (see `docs/research/pob-poe2-format.md`) is one block of lines:
//!
//! ```text
//! Rarity: RARE
//! Doom Coil
//! Gold Ring
//! Item Level: 82
//! Quality: 20
//! LevelReq: 60
//! Implicits: 1
//! {tags:resource}+10% to Rarity of Items found
//! {crafted}+70 to maximum Life
//! {fractured}+30% to Fire Resistance
//! Corrupted
//! ```
//!
//! The first `Implicits: N` lines after the header are runes, enchants and implicits; the
//! rest are explicit mods. Lines carry `{tag}` prefixes. Unique roll ranges such as
//! `+(60-80) to maximum Life` are kept as PoB wrote them.

/// Game-layout text plus whether the source had an item level (PoB's unique database items
/// do not; the converted text then carries a placeholder the caller must clear).
pub(crate) struct Converted {
    pub text: String,
    pub has_item_level: bool,
}

const SEPARATOR: &str = "--------";

/// Returns `None` when the text is not in PoB's item format.
pub(crate) fn to_game_text(raw: &str, variant_attr: Option<u32>) -> Option<Converted> {
    let mut lines = raw.lines().map(str::trim).filter(|l| !l.is_empty());

    let rarity = match lines.next()?.strip_prefix("Rarity: ")?.trim() {
        "NORMAL" | "Normal" => "Normal",
        "MAGIC" | "Magic" => "Magic",
        "RARE" | "Rare" => "Rare",
        "UNIQUE" | "Unique" | "RELIC" | "Relic" => "Unique",
        _ => return None,
    };
    let mut header = vec![format!("Rarity: {rarity}")];
    header.push(lines.next()?.to_string());
    if matches!(rarity, "Rare" | "Unique") {
        header.push(lines.next()?.to_string());
    }

    let mut properties = Vec::new();
    let mut item_level = None;
    let mut level_req = None;
    let mut sockets = None;
    let mut selected_variant = variant_attr;
    let mut implicit_count = None;

    for line in lines.by_ref() {
        if let Some(n) = line.strip_prefix("Implicits: ") {
            implicit_count = Some(n.trim().parse::<usize>().ok()?);
            break;
        }
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        let value = value.trim();
        match key {
            "Item Level" => item_level = Some(value.parse::<u32>().ok()?),
            "LevelReq" => level_req = Some(value.parse::<u32>().ok()?),
            "Quality" => properties.push(format!("Quality: +{value}%")),
            "Sockets" => sockets = Some(value.to_string()),
            "Selected Variant" => selected_variant = value.parse().ok().or(selected_variant),
            "Armour" | "Evasion" | "Energy Shield" | "Runic Ward" | "Spirit" | "Charm Slots" => {
                properties.push(format!("{key}: {value}"));
            }
            _ => {}
        }
    }
    let implicit_count = implicit_count?;

    let mut runes = Vec::new();
    let mut enchants = Vec::new();
    let mut implicits = Vec::new();
    let mut explicits = Vec::new();
    let mut flags = Vec::new();

    for (index, line) in lines.enumerate() {
        if index >= implicit_count
            && matches!(
                line,
                "Corrupted" | "Twice Corrupted" | "Mirrored" | "Sanctified"
            )
        {
            flags.push(if line == "Twice Corrupted" {
                "Corrupted"
            } else {
                line
            });
            continue;
        }
        let (tags, text) = split_tags(line);
        if text.is_empty() || tags.iter().any(|t| t.name == "disabled") {
            continue;
        }
        let in_variant = tags
            .iter()
            .find(|t| t.name == "variant")
            .zip(selected_variant)
            .is_none_or(|(tag, selected)| {
                tag.value
                    .split(',')
                    .any(|v| v.trim().parse() == Ok(selected))
            });
        if !in_variant {
            continue;
        }
        let has = |name: &str| tags.iter().any(|t| t.name == name);

        if index < implicit_count {
            if has("rune") {
                runes.push(format!("{text} (rune)"));
            } else if has("enchant") {
                enchants.push(format!("{text} (enchant)"));
            } else {
                implicits.push(format!("{text} (implicit)"));
            }
        } else {
            let mut line = text.to_string();
            for (tag, marker) in [
                ("crafted", " (crafted)"),
                ("fractured", " (fractured)"),
                ("desecrated", " (desecrated)"),
            ] {
                if has(tag) {
                    line.push_str(marker);
                }
            }
            explicits.push(line);
        }
    }

    let mut sections: Vec<Vec<String>> = vec![header];
    if !properties.is_empty() {
        sections.push(properties);
    }
    if let Some(level) = level_req {
        sections.push(vec![format!("Requires: Level {level}")]);
    }
    if let Some(sockets) = sockets {
        sections.push(vec![format!("Sockets: {sockets}")]);
    }
    sections.push(vec![format!("Item Level: {}", item_level.unwrap_or(1))]);
    for section in [runes, enchants, implicits, explicits] {
        if !section.is_empty() {
            sections.push(section);
        }
    }
    for flag in flags {
        sections.push(vec![flag.to_string()]);
    }

    let text = sections
        .iter()
        .map(|s| s.join("\n"))
        .collect::<Vec<_>>()
        .join(&format!("\n{SEPARATOR}\n"));
    Some(Converted {
        text,
        has_item_level: item_level.is_some(),
    })
}

struct Tag<'a> {
    name: &'a str,
    value: &'a str,
}

/// Splits leading `{name}` / `{name:value}` tags from a PoB mod line.
fn split_tags(line: &str) -> (Vec<Tag<'_>>, &str) {
    let mut tags = Vec::new();
    let mut rest = line;
    while let Some(inner) = rest.strip_prefix('{') {
        let Some((tag, after)) = inner.split_once('}') else {
            break;
        };
        let (name, value) = tag.split_once(':').unwrap_or((tag, ""));
        tags.push(Tag { name, value });
        rest = after;
    }
    (tags, rest.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    use item_parser::{ModKind, Rarity};

    #[test]
    fn converts_rare_ring() {
        let raw = "Rarity: RARE\nDoom Coil\nGold Ring\nUnique ID: abc\nItem Level: 82\n\
                   Quality: 20\nLevelReq: 60\nImplicits: 1\n\
                   {tags:resource}+10% to Rarity of Items found\n\
                   {crafted}+70 to maximum Life\n{fractured}+30% to Fire Resistance\nCorrupted";
        let converted = to_game_text(raw, None).expect("PoB item text");
        assert!(converted.has_item_level);
        let item = item_parser::parse(&converted.text).expect("parses");
        assert_eq!(item.rarity, Rarity::Rare);
        assert_eq!(item.name.as_deref(), Some("Doom Coil"));
        assert_eq!(item.base_type, "Gold Ring");
        assert_eq!(item.item_level, Some(82));
        assert_eq!(item.quality, Some(20));
        assert_eq!(item.requirements.level, Some(60));
        assert!(item.corrupted);
        let kinds: Vec<_> = item.modifiers.iter().map(|m| m.kind).collect();
        assert_eq!(
            kinds,
            [ModKind::Implicit, ModKind::Explicit, ModKind::Explicit]
        );
        assert!(item.modifiers[2].fractured);
        assert_eq!(item.modifiers[1].lines[0].text, "+70 to maximum Life");
    }

    #[test]
    fn filters_unique_variants() {
        let raw = "Rarity: UNIQUE\nSome Unique\nIron Ring\nVariant: Old\nVariant: New\n\
                   Selected Variant: 2\nImplicits: 0\n{variant:1}+10 to Strength\n\
                   {variant:2}+20 to Strength\n+5 to Dexterity";
        let converted = to_game_text(raw, None).expect("PoB item text");
        assert!(!converted.has_item_level);
        assert!(!converted.text.contains("+10 to Strength"));
        assert!(converted.text.contains("+20 to Strength"));
        assert!(converted.text.contains("+5 to Dexterity"));
    }

    #[test]
    fn rejects_text_without_implicits_line() {
        assert!(to_game_text("Rarity: Rare\nGrim Coil\nSapphire Ring", None).is_none());
        assert!(to_game_text("Item Class: Rings\nRarity: Rare", None).is_none());
        assert!(to_game_text("Rarity: RARE\nA\nB\nImplicits: x", None).is_none());
    }
}
