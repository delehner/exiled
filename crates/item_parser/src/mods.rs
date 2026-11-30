//! Modifier sections: advanced (`{ Prefix Modifier "Name" (Tier: 1) - Tags }`) and
//! simple (plain lines, optionally suffixed with "(implicit)", "(rune)"...).
//!
//! The game separates the tags with " - " (older captures and hand-written fixtures use
//! " — "); both are accepted. Headers may start with state words ("Fractured",
//! "Desecrated", "Crafted"...) and end with a quality boost ("- 20% Increased").

use std::sync::LazyLock;

use regex::Regex;

use crate::model::{ModKind, ModLine, Modifier, Roll};

static ADVANCED_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^\{ (?P<flags>(?:[A-Z][a-z]+ )*?)(?P<kind>Implicit|Prefix|Suffix|Unique|Rune|Enchant)[^"}—]*?Modifier(?: "(?P<name>[^"]*)")?(?: \(Tier: (?P<tier>\d+)\))?(?: (?:—|-) (?P<tags>[^}]+))? \}$"#,
    )
    .expect("valid regex")
});

/// A number, optionally followed by its roll range: `173(170-179)`, `-5(-10--5)`, `1.5`.
static VALUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?P<v>-?\d+(?:\.\d+)?)(?:\((?P<min>-?\d+(?:\.\d+)?)-(?P<max>-?\d+(?:\.\d+)?)\))?")
        .expect("valid regex")
});

/// Header tag segment with the quality boost of a "Quality (X Modifiers)" item.
static QUALITY_BOOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+% Increased$").expect("valid regex"));

const MARKERS: [(&str, Marker); 6] = [
    ("(implicit)", Marker::Kind(ModKind::Implicit)),
    ("(rune)", Marker::Kind(ModKind::Rune)),
    ("(enchant)", Marker::Kind(ModKind::Enchant)),
    ("(crafted)", Marker::Crafted),
    ("(fractured)", Marker::Fractured),
    ("(desecrated)", Marker::Desecrated),
];

#[derive(Clone, Copy)]
enum Marker {
    Kind(ModKind),
    Fractured,
    Desecrated,
    Crafted,
}

pub(crate) fn is_advanced_section(section: &[&str]) -> bool {
    ADVANCED_HEADER.is_match(section[0])
}

/// Kind of a simple section where every line carries the same `(implicit)`, `(rune)` or
/// `(enchant)` marker.
pub(crate) fn annotated_section_kind(section: &[&str]) -> Option<ModKind> {
    let kind_of = |line: &str| {
        let (_, markers) = split_markers(line);
        markers.into_iter().find_map(|m| match m {
            Marker::Kind(k) => Some(k),
            _ => None,
        })
    };
    let first = kind_of(section[0])?;
    section
        .iter()
        .all(|l| kind_of(l) == Some(first))
        .then_some(first)
}

pub(crate) fn parse_advanced(section: &[&str]) -> Vec<Modifier> {
    let mut mods: Vec<Modifier> = Vec::new();
    // Inside the body of a `{ ... }` header we don't recognise: its lines are dropped
    // rather than appended to the previous modifier.
    let mut skipping = false;
    for line in section {
        if let Some(caps) = ADVANCED_HEADER.captures(line) {
            skipping = false;
            let kind = match &caps["kind"] {
                "Implicit" => ModKind::Implicit,
                "Prefix" => ModKind::Prefix,
                "Suffix" => ModKind::Suffix,
                "Unique" => ModKind::Unique,
                "Rune" => ModKind::Rune,
                _ => ModKind::Enchant,
            };
            let flags = caps.name("flags").map_or("", |m| m.as_str());
            let has_flag = |flag: &str| flags.split_whitespace().any(|w| w == flag);
            mods.push(Modifier {
                kind,
                name: caps
                    .name("name")
                    .map(|m| m.as_str())
                    .filter(|n| !n.is_empty())
                    .map(str::to_string),
                tier: caps.name("tier").and_then(|m| m.as_str().parse().ok()),
                tags: caps
                    .name("tags")
                    .map(|m| parse_tags(m.as_str()))
                    .unwrap_or_default(),
                fractured: has_flag("Fractured"),
                desecrated: has_flag("Desecrated"),
                crafted: has_flag("Crafted"),
                lines: Vec::new(),
            });
            continue;
        }

        if is_header_like(line) {
            skipping = true;
            continue;
        }
        if skipping {
            continue;
        }

        let (text, markers) = split_markers(line);
        // A line before any header (rare, defensive) becomes an explicit mod of its own.
        if mods.is_empty() {
            mods.push(empty_mod(ModKind::Explicit));
        }
        let current = mods.last_mut().expect("pushed above");
        apply_markers(current, &markers);
        current.lines.push(parse_line(text));
    }
    mods
}

pub(crate) fn parse_simple(section: &[&str], default_kind: ModKind) -> Vec<Modifier> {
    section
        .iter()
        .map(|line| {
            let (text, markers) = split_markers(line);
            let mut m = empty_mod(default_kind);
            apply_markers(&mut m, &markers);
            m.lines.push(parse_line(text));
            m
        })
        .collect()
}

/// A `{ ... }` line, whether or not [`ADVANCED_HEADER`] recognises it.
pub(crate) fn is_header_like(line: &str) -> bool {
    line.starts_with("{ ") && line.ends_with(" }")
}

/// "Damage, Elemental - 20% Increased" → ["Damage", "Elemental"]; the quality boost
/// segment is dropped.
fn parse_tags(raw: &str) -> Vec<String> {
    raw.split(" - ")
        .flat_map(|segment| segment.split(" — "))
        .map(str::trim)
        .filter(|segment| !QUALITY_BOOST.is_match(segment))
        .flat_map(|segment| segment.split(", "))
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

fn empty_mod(kind: ModKind) -> Modifier {
    Modifier {
        kind,
        name: None,
        tier: None,
        tags: Vec::new(),
        fractured: false,
        desecrated: false,
        crafted: false,
        lines: Vec::new(),
    }
}

fn apply_markers(m: &mut Modifier, markers: &[Marker]) {
    for marker in markers {
        match marker {
            Marker::Fractured => m.fractured = true,
            Marker::Desecrated => m.desecrated = true,
            Marker::Crafted => m.crafted = true,
            Marker::Kind(_) => {}
        }
    }
}

/// Strips trailing markers such as "(rune)" or "- Unscalable Value".
fn split_markers(line: &str) -> (&str, Vec<Marker>) {
    let mut text = line.trim();
    for separator in [" - Unscalable Value", " — Unscalable Value"] {
        if let Some((before, _)) = text.split_once(separator) {
            text = before.trim_end();
        }
    }
    let mut found = Vec::new();
    while let Some((suffix, marker)) = MARKERS.iter().find(|(s, _)| text.ends_with(s)) {
        found.push(*marker);
        text = text[..text.len() - suffix.len()].trim_end();
    }
    (text, found)
}

fn parse_line(raw: &str) -> ModLine {
    let mut values = Vec::new();
    let mut text = String::with_capacity(raw.len());
    let mut template = String::with_capacity(raw.len());
    let mut last = 0;

    for caps in VALUE.captures_iter(raw) {
        let whole = caps.get(0).expect("match");
        let v = &caps["v"];
        text.push_str(&raw[last..whole.start()]);
        template.push_str(&raw[last..whole.start()]);
        text.push_str(v);
        template.push('#');
        last = whole.end();

        let num = |name: &str| caps.name(name).and_then(|m| m.as_str().parse::<f64>().ok());
        // "reduced"/"fewer" mods show their range high-to-low, e.g. `79(80-70)`.
        let (min, max) = match (num("min"), num("max")) {
            (Some(a), Some(b)) if a > b => (Some(b), Some(a)),
            range => range,
        };
        values.push(Roll {
            value: v.parse().unwrap_or_default(),
            min,
            max,
        });
    }
    text.push_str(&raw[last..]);
    template.push_str(&raw[last..]);

    ModLine {
        text,
        template,
        values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_with_ranges() {
        let line = parse_line("Adds 1(1-4) to 50(46-66) Lightning Damage");
        assert_eq!(line.text, "Adds 1 to 50 Lightning Damage");
        assert_eq!(line.template, "Adds # to # Lightning Damage");
        assert_eq!(line.values[1].value, 50.0);
        assert_eq!(line.values[1].min, Some(46.0));
        assert_eq!(line.values[1].max, Some(66.0));
    }

    #[test]
    fn negative_range() {
        let line = parse_line("-5(-10--5)% to Fire Resistance");
        assert_eq!(line.template, "#% to Fire Resistance");
        assert_eq!(line.values[0].value, -5.0);
        assert_eq!(line.values[0].min, Some(-10.0));
        assert_eq!(line.values[0].max, Some(-5.0));
    }

    #[test]
    fn markers_are_stripped() {
        let (text, markers) = split_markers("25(23-25)% increased Attack Speed (fractured)");
        assert_eq!(text, "25(23-25)% increased Attack Speed");
        assert!(matches!(markers[..], [Marker::Fractured]));

        let (text, _) = split_markers("Area has patches of Shocked Ground — Unscalable Value");
        assert_eq!(text, "Area has patches of Shocked Ground");
        let (text, _) = split_markers("Reflects opposite Ring - Unscalable Value");
        assert_eq!(text, "Reflects opposite Ring");

        let (text, markers) = split_markers("+30 to maximum Life (crafted)");
        assert_eq!(text, "+30 to maximum Life");
        assert!(matches!(markers[..], [Marker::Crafted]));
    }

    #[test]
    fn unknown_header_inside_section_is_dropped_with_its_lines() {
        let mods = parse_advanced(&[
            r#"{ Prefix Modifier "Stag's" (Tier: 1) - Life }"#,
            "+47(42-49) to maximum Life",
            "{ Made Up Modifier Format }",
            "+30 to Made Up Stat",
            r#"{ Suffix Modifier "of Renown" (Tier: 1) - Attack, Speed }"#,
            "15(14-16)% increased Attack Speed",
        ]);
        assert_eq!(mods.len(), 2);
        assert_eq!(mods[0].lines.len(), 1);
        assert_eq!(mods[0].lines[0].text, "+47 to maximum Life");
        assert_eq!(mods[1].name.as_deref(), Some("of Renown"));
        assert!(
            mods.iter()
                .flat_map(|m| &m.lines)
                .all(|l| !l.text.starts_with('{') && !l.text.contains("Made Up"))
        );
    }

    #[test]
    fn reversed_range_is_normalized() {
        let line = parse_line("79(80-70)% reduced Amount Recovered");
        assert_eq!(line.values[0].min, Some(70.0));
        assert_eq!(line.values[0].max, Some(80.0));
    }

    #[test]
    fn tags_drop_quality_boost() {
        assert_eq!(
            parse_tags("Damage, Elemental, Lightning - 20% Increased"),
            ["Damage", "Elemental", "Lightning"]
        );
        assert_eq!(parse_tags("Attack, Speed"), ["Attack", "Speed"]);
        assert!(parse_tags("20% Increased").is_empty());
    }

    #[test]
    fn header_variants() {
        for (line, kind, name, tier) in [
            (
                r#"{ Prefix Modifier "Merciless" (Tier: 1) — Damage, Physical, Attack }"#,
                "Prefix",
                Some("Merciless"),
                Some("1"),
            ),
            (
                r#"{ Suffix Modifier "of Infamy" — Attack, Speed }"#,
                "Suffix",
                Some("of Infamy"),
                None,
            ),
            ("{ Implicit Modifier }", "Implicit", None, None),
            ("{ Unique Modifier — Mana }", "Unique", None, None),
            // Real captures: " - " separator, state words, quality boost, empty name.
            (
                r#"{ Fractured Crafted Suffix Modifier "of Archaeology" (Tier: 1) }"#,
                "Suffix",
                Some("of Archaeology"),
                Some("1"),
            ),
            (
                r#"{ Prefix Modifier "Smiting" (Tier: 1) - Damage, Elemental, Lightning - 20% Increased }"#,
                "Prefix",
                Some("Smiting"),
                Some("1"),
            ),
            ("{ Implicit Modifier - Attack }", "Implicit", None, None),
            (
                r#"{ Suffix Modifier "" (Tier: 1) }"#,
                "Suffix",
                Some(""),
                Some("1"),
            ),
        ] {
            let caps = ADVANCED_HEADER
                .captures(line)
                .unwrap_or_else(|| panic!("no match: {line}"));
            assert_eq!(&caps["kind"], kind);
            assert_eq!(caps.name("name").map(|m| m.as_str()), name);
            assert_eq!(caps.name("tier").map(|m| m.as_str()), tier);
        }
    }
}
