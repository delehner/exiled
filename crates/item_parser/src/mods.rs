//! Modifier sections: advanced (`{ Prefix Modifier "Name" (Tier: 1) — Tags }`) and
//! simple (plain lines, optionally suffixed with "(implicit)", "(rune)"...).

use std::sync::LazyLock;

use regex::Regex;

use crate::model::{ModKind, ModLine, Modifier, Roll};

static ADVANCED_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^\{ (?P<kind>Implicit|Prefix|Suffix|Unique|Rune|Enchant)[^"}—]*?Modifier(?: "(?P<name>[^"]+)")?(?: \(Tier: (?P<tier>\d+)\))?(?: — (?P<tags>[^}]+))? \}$"#,
    )
    .expect("valid regex")
});

/// A number, optionally followed by its roll range: `173(170-179)`, `-5(-10--5)`, `1.5`.
static VALUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?P<v>-?\d+(?:\.\d+)?)(?:\((?P<min>-?\d+(?:\.\d+)?)-(?P<max>-?\d+(?:\.\d+)?)\))?")
        .expect("valid regex")
});

const MARKERS: [(&str, Marker); 6] = [
    ("(implicit)", Marker::Kind(ModKind::Implicit)),
    ("(rune)", Marker::Kind(ModKind::Rune)),
    ("(enchant)", Marker::Kind(ModKind::Enchant)),
    ("(crafted)", Marker::Ignored),
    ("(fractured)", Marker::Fractured),
    ("(desecrated)", Marker::Desecrated),
];

#[derive(Clone, Copy)]
enum Marker {
    Kind(ModKind),
    Fractured,
    Desecrated,
    Ignored,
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
    for line in section {
        if let Some(caps) = ADVANCED_HEADER.captures(line) {
            let kind = match &caps["kind"] {
                "Implicit" => ModKind::Implicit,
                "Prefix" => ModKind::Prefix,
                "Suffix" => ModKind::Suffix,
                "Unique" => ModKind::Unique,
                "Rune" => ModKind::Rune,
                _ => ModKind::Enchant,
            };
            mods.push(Modifier {
                kind,
                name: caps.name("name").map(|m| m.as_str().to_string()),
                tier: caps.name("tier").and_then(|m| m.as_str().parse().ok()),
                tags: caps
                    .name("tags")
                    .map(|m| m.as_str().split(", ").map(str::to_string).collect())
                    .unwrap_or_default(),
                fractured: false,
                desecrated: false,
                lines: Vec::new(),
            });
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

fn empty_mod(kind: ModKind) -> Modifier {
    Modifier {
        kind,
        name: None,
        tier: None,
        tags: Vec::new(),
        fractured: false,
        desecrated: false,
        lines: Vec::new(),
    }
}

fn apply_markers(m: &mut Modifier, markers: &[Marker]) {
    for marker in markers {
        match marker {
            Marker::Fractured => m.fractured = true,
            Marker::Desecrated => m.desecrated = true,
            Marker::Kind(_) | Marker::Ignored => {}
        }
    }
}

/// Strips trailing markers such as "(rune)" or "— Unscalable Value".
fn split_markers(line: &str) -> (&str, Vec<Marker>) {
    let mut text = line.trim();
    if let Some((before, _)) = text.split_once(" — Unscalable Value") {
        text = before.trim_end();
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
        values.push(Roll {
            value: v.parse().unwrap_or_default(),
            min: num("min"),
            max: num("max"),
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
