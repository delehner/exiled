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

/// Variant choices stored as `<Item variant variantAlt... variantAlt5>` attributes. The
/// `Selected ...` lines in the item text take precedence.
#[derive(Debug, Default)]
pub(crate) struct VariantAttrs {
    pub variant: Option<u32>,
    pub alt: Vec<u32>,
}

/// Which mod lines of a unique apply, following PoB's `ItemClass:CheckModLineVariant`.
#[derive(Debug, Default)]
struct Selection {
    variant: Option<u32>,
    alt: Vec<u32>,
    has_versions: bool,
    version: Option<u32>,
    has_bases: bool,
    base: Option<u32>,
    groups: Vec<(u32, u32)>,
}

impl Selection {
    fn keeps(&self, tags: &[Tag<'_>]) -> bool {
        let ids = |name: &str| -> Option<Vec<u32>> {
            tags.iter().find(|t| t.name == name).map(|t| {
                t.value
                    .split(',')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect()
            })
        };
        let variants = ids("variant");
        if self.has_versions
            && let Some(versions) = ids("version")
            && !self.version.is_some_and(|v| versions.contains(&v))
        {
            return false;
        }
        if self.has_bases
            && let Some(bases) = ids("base")
            && !self.base.is_some_and(|b| bases.contains(&b))
        {
            return false;
        }
        if let Some(groups) = ids("group") {
            let Some(variants) = &variants else {
                return false;
            };
            return self
                .groups
                .iter()
                .any(|(group, selected)| groups.contains(group) && variants.contains(selected));
        }
        match (&variants, self.variant) {
            (Some(variants), Some(selected)) => {
                variants.contains(&selected) || self.alt.iter().any(|a| variants.contains(a))
            }
            // No selection known: keep every line rather than guess.
            _ => true,
        }
    }
}

/// Returns `None` when the text is not in PoB's item format.
pub(crate) fn to_game_text(raw: &str, attrs: &VariantAttrs) -> Option<Converted> {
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
    let mut selection = Selection {
        variant: attrs.variant,
        ..Selection::default()
    };
    let mut alt_from_text = Vec::new();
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
            // The game omits the requirement line when there is none.
            "LevelReq" => level_req = Some(value.parse::<u32>().ok()?).filter(|l| *l > 0),
            "Quality" => properties.push(format!("Quality: +{value}%")),
            "Sockets" => sockets = Some(value.to_string()),
            "Selected Variant" => selection.variant = value.parse().ok().or(selection.variant),
            "Selected Alt Variant"
            | "Selected Alt Variant Two"
            | "Selected Alt Variant Three"
            | "Selected Alt Variant Four"
            | "Selected Alt Variant Five" => alt_from_text.extend(value.parse::<u32>().ok()),
            "Version" => selection.has_versions = true,
            "Selected Version" => selection.version = value.parse().ok(),
            "Base Variant" => selection.has_bases = true,
            "Selected Base Variant" => selection.base = value.parse().ok(),
            "Selected Variant Group" => {
                if let Some((group, variant)) = value.split_once('=')
                    && let (Ok(group), Ok(variant)) = (group.trim().parse(), variant.trim().parse())
                {
                    selection.groups.push((group, variant));
                }
            }
            "Armour" | "Evasion" | "Energy Shield" | "Runic Ward" | "Spirit" | "Charm Slots" => {
                properties.push(format!("{key}: {value}"));
            }
            _ => {}
        }
    }
    let implicit_count = implicit_count?;
    selection.alt = if alt_from_text.is_empty() {
        attrs.alt.clone()
    } else {
        alt_from_text
    };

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
        if !selection.keeps(&tags) {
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
        let converted = to_game_text(raw, &VariantAttrs::default()).expect("PoB item text");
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

    /// Denilson's crossbow as PoB exports it (`tests/fixtures/pob_item_*`): item level,
    /// fractured, desecrated and crafted markers and corruption survive the conversion.
    #[test]
    fn crossbow_with_fractured_desecrated_and_crafted_mods() {
        let raw = include_str!("../tests/fixtures/pob_item_crossbow_fractured_desecrated.txt");
        let converted = to_game_text(raw, &VariantAttrs::default()).expect("PoB item text");
        let item = item_parser::parse(&converted.text).expect("converted text parses");
        assert_eq!(item.item_level, Some(86));
        assert!(item.corrupted);
        let find = |start: &str| {
            item.modifiers
                .iter()
                .find(|m| m.lines[0].text.starts_with(start))
                .unwrap_or_else(|| panic!("{start}"))
        };
        assert!(find("135% increased Elemental Damage").fractured);
        assert!(find("Adds 9 to 313 Lightning Damage").desecrated);
        assert!(find("24% chance to gain Onslaught").crafted);
        assert_eq!(find("Loads an additional bolt").kind, ModKind::Implicit);
        assert_eq!(
            item.modifiers
                .iter()
                .filter(|m| m.kind == ModKind::Rune)
                .count(),
            4
        );
    }

    #[test]
    fn filters_unique_variants() {
        let raw = "Rarity: UNIQUE\nSome Unique\nIron Ring\nVariant: Old\nVariant: New\n\
                   Selected Variant: 2\nImplicits: 0\n{variant:1}+10 to Strength\n\
                   {variant:2}+20 to Strength\n+5 to Dexterity";
        let converted = to_game_text(raw, &VariantAttrs::default()).expect("PoB item text");
        assert!(!converted.has_item_level);
        assert!(!converted.text.contains("+10 to Strength"));
        assert!(converted.text.contains("+20 to Strength"));
        assert!(converted.text.contains("+5 to Dexterity"));
    }

    #[test]
    fn keeps_alt_variant_lines() {
        let raw = "Rarity: UNIQUE\nSome Unique\nIron Ring\nVariant: A\nVariant: B\nVariant: C\n\
                   Selected Variant: 1\nHas Alt Variant: true\nSelected Alt Variant: 3\n\
                   Implicits: 0\n{variant:1}+10 to Strength\n{variant:2}+10 to Dexterity\n\
                   {variant:3}+10 to Intelligence";
        let text = to_game_text(raw, &VariantAttrs::default())
            .expect("PoB item text")
            .text;
        assert!(text.contains("Strength") && text.contains("Intelligence"));
        assert!(!text.contains("Dexterity"));

        // Alt variant from the XML attribute when the text has no `Selected Alt Variant`.
        let raw = "Rarity: UNIQUE\nSome Unique\nIron Ring\nImplicits: 0\n\
                   {variant:1}+10 to Strength\n{variant:2}+10 to Dexterity";
        let attrs = VariantAttrs {
            variant: Some(1),
            alt: vec![2],
        };
        let text = to_game_text(raw, &attrs).expect("PoB item text").text;
        assert!(text.contains("Strength") && text.contains("Dexterity"));
    }

    #[test]
    fn filters_versions_and_variant_groups() {
        let raw = "Rarity: UNIQUE\nSome Unique\nIron Ring\nVersion: 0.1\nVersion: 0.2\n\
                   Selected Version: 2\nVariant: Fire\nVariant: Cold\n\
                   Selected Variant Group: 1=2\nImplicits: 0\n\
                   {version:1}+5 to Strength\n{version:2}+15 to Strength\n\
                   {group:1}{variant:1}+20% to Fire Resistance\n\
                   {group:1}{variant:2}+20% to Cold Resistance\n+3 to Dexterity";
        let text = to_game_text(raw, &VariantAttrs::default())
            .expect("PoB item text")
            .text;
        assert!(!text.contains("+5 to Strength"));
        assert!(text.contains("+15 to Strength"));
        assert!(!text.contains("Fire Resistance"));
        assert!(text.contains("Cold Resistance"));
        assert!(text.contains("+3 to Dexterity"));
    }

    #[test]
    fn rejects_text_without_implicits_line() {
        assert!(
            to_game_text(
                "Rarity: Rare\nGrim Coil\nSapphire Ring",
                &VariantAttrs::default()
            )
            .is_none()
        );
        assert!(
            to_game_text("Item Class: Rings\nRarity: Rare", &VariantAttrs::default()).is_none()
        );
        assert!(
            to_game_text("Rarity: RARE\nA\nB\nImplicits: x", &VariantAttrs::default()).is_none()
        );
    }
}
