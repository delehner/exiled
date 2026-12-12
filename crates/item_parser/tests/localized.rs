//! Item text from localized clients (synthetic fixtures, see `fixtures/localized/README.md`).

use item_parser::lang::{Detector, candidates};
use item_parser::{ClientLanguage, Dictionary, ModKind, ParseError, Rarity, parse_localized};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/localized/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn dictionaries() -> Vec<Dictionary> {
    ["pt-BR", "es", "ru", "ja", "ko", "zh-CN"]
        .iter()
        .map(|c| serde_json::from_str(&fixture(&format!("{c}.dictionary.json"))).unwrap())
        .collect()
}

const SUPPORTED: [&str; 5] = ["pt-BR", "es", "ru", "ja", "ko"];

#[test]
fn rare_ring_simple_text_in_every_language() {
    let dicts = dictionaries();
    for code in SUPPORTED {
        let item = parse_localized(&fixture(&format!("{code}_rare_ring_simple.txt")), &dicts)
            .unwrap_or_else(|e| panic!("{code}: {e}"));
        assert_eq!(item.language.code(), code);
        assert_eq!(item.rarity, Rarity::Rare, "{code}");
        assert_eq!(item.item_class.as_deref(), Some("Rings"), "{code}");
        assert_eq!(item.base_type, "Sapphire Ring", "{code}");
        assert_eq!(item.name.as_deref(), Some("Grim Coil"), "{code}");
        assert_eq!(item.item_level, Some(81), "{code}");
        let implicits: Vec<_> = item
            .modifiers
            .iter()
            .filter(|m| m.kind == ModKind::Implicit)
            .collect();
        assert_eq!(implicits.len(), 1, "{code}");
        assert_eq!(
            implicits[0].lines[0].template, "+#% to Cold Resistance",
            "{code}"
        );
        let explicit: Vec<&str> = item
            .modifiers
            .iter()
            .filter(|m| m.kind == ModKind::Explicit)
            .map(|m| m.lines[0].text.as_str())
            .collect();
        assert_eq!(
            explicit,
            [
                "+68 to maximum Life",
                "+31% to Fire Resistance",
                "+12% to Lightning Resistance",
                "+9 to Dexterity"
            ],
            "{code}"
        );
    }
}

const BOW_TEMPLATES: [&str; 4] = [
    "Adds # to # Fire Damage",
    "#% increased Physical Damage",
    "+# to Accuracy Rating",
    "#% increased Attack Speed",
];

fn templates(item: &item_parser::Item) -> Vec<&str> {
    item.modifiers
        .iter()
        .flat_map(|m| &m.lines)
        .map(|l| l.template.as_str())
        .collect()
}

#[test]
fn advanced_text_in_every_language() {
    let dicts = dictionaries();
    for code in SUPPORTED {
        let item = parse_localized(&fixture(&format!("{code}_rare_bow_advanced.txt")), &dicts)
            .unwrap_or_else(|e| panic!("{code}: {e}"));
        assert_eq!(item.base_type, "Dualstring Bow", "{code}");
        assert_eq!(item.item_class.as_deref(), Some("Bows"), "{code}");
        assert!(item.advanced, "{code}: the game's own header words");
        assert_eq!(templates(&item), BOW_TEMPLATES, "{code}");
        let kinds: Vec<_> = item.modifiers.iter().map(|m| m.kind).collect();
        assert_eq!(
            kinds,
            [ModKind::Prefix, ModKind::Prefix, ModKind::Suffix],
            "{code}"
        );
        let tiers: Vec<_> = item
            .modifiers
            .iter()
            .map(|m| (m.name.as_deref(), m.tier))
            .collect();
        assert_eq!(
            tiers,
            [
                (Some("Heated"), Some(6)),
                (Some("Robust"), Some(3)),
                (Some("of the Falcon"), Some(2))
            ],
            "{code}"
        );
        let fire = &item.modifiers[0].lines[0];
        assert_eq!(fire.values[1].value, 31.0);
        assert_eq!(fire.values[1].min, Some(26.0));
    }
}

#[test]
fn advanced_text_with_unknown_headers_reads_as_simple() {
    let dicts = dictionaries();
    for code in SUPPORTED {
        let text = fixture(&format!("{code}_rare_bow_unknown_headers.txt"));
        let item = parse_localized(&text, &dicts).unwrap_or_else(|e| panic!("{code}: {e}"));
        assert!(!item.advanced, "{code}: headers are dropped, never guessed");
        assert_eq!(templates(&item), BOW_TEMPLATES, "{code}");
        assert!(item.modifiers.iter().all(|m| m.kind == ModKind::Explicit));
    }
}

/// Stacks above the cap: thousands separators differ per client language (`.` in Spanish,
/// a no-break space in Russian), and a plain space or `,` must work too.
#[test]
fn overstacked_currency_with_localized_thousands_separators() {
    let dicts = dictionaries();
    for code in ["es", "ru"] {
        let item = parse_localized(
            &fixture(&format!("{code}_currency_overstacked.txt")),
            &dicts,
        )
        .unwrap_or_else(|e| panic!("{code}: {e}"));
        assert_eq!(item.rarity, Rarity::Currency, "{code}");
        assert_eq!(
            item.stack_size.map(|s| (s.current, s.max)),
            Some((1041, 40)),
            "{code}"
        );
    }
    let base = fixture("es_currency_overstacked.txt");
    for separator in [",", " ", "\u{a0}", "\u{202f}"] {
        let text = base.replace("1.041", &format!("1{separator}041"));
        let item = parse_localized(&text, &dicts).unwrap();
        assert_eq!(
            item.stack_size.map(|s| (s.current, s.max)),
            Some((1041, 40)),
            "{separator:?}"
        );
    }
}

#[test]
fn currency_by_name() {
    let dicts = dictionaries();
    for code in SUPPORTED {
        let item = parse_localized(&fixture(&format!("{code}_currency_exalted.txt")), &dicts)
            .unwrap_or_else(|e| panic!("{code}: {e}"));
        assert_eq!(item.rarity, Rarity::Currency, "{code}");
        assert_eq!(item.base_type, "Exalted Orb", "{code}");
        assert_eq!(
            item.stack_size.map(|s| (s.current, s.max)),
            Some((3, 5000)),
            "{code}"
        );
    }
}

#[test]
fn tencent_client_is_recognised_and_refused() {
    let err = parse_localized(&fixture("zh-CN_rare_ring_simple.txt"), &dictionaries());
    assert_eq!(
        err,
        Err(ParseError::UnsupportedLanguage(
            ClientLanguage::ChineseSimplified
        ))
    );
}

#[test]
fn unknown_language_without_dictionaries() {
    let err = parse_localized(&fixture("ru_rare_ring_simple.txt"), &[]);
    assert_eq!(err, Err(ParseError::UnknownLanguage));
    assert_eq!(
        parse_localized("gg wp", &[]),
        Err(ParseError::MissingRarity)
    );
}

#[test]
fn portuguese_and_spanish_share_rarity_words() {
    let detectors: Vec<Detector> = dictionaries().iter().map(Dictionary::detector).collect();
    let text = fixture("pt-BR_rare_ring_simple.txt");
    let found = candidates(&text, &detectors);
    assert!(
        found.contains(&ClientLanguage::Portuguese) && found.contains(&ClientLanguage::Spanish)
    );
    // The full dictionaries tell them apart by the lines they know.
    let item = parse_localized(&text, &dictionaries()).unwrap();
    assert_eq!(item.language, ClientLanguage::Portuguese);
    let item = parse_localized(&fixture("es_rare_ring_simple.txt"), &dictionaries()).unwrap();
    assert_eq!(item.language, ClientLanguage::Spanish);
}

#[test]
fn english_text_needs_no_dictionary() {
    let path = format!(
        "{}/tests/fixtures/rare_ring_simple.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let item = parse_localized(&std::fs::read_to_string(path).unwrap(), &[]).unwrap();
    assert_eq!(item.language, ClientLanguage::English);
    assert_eq!(item.base_type, "Sapphire Ring");
}

/// The full generated dictionaries: `EXILED_ITEM_TEXT=<dir of cargo xtask item-text>`.
#[test]
#[ignore = "needs the generated dictionaries (cargo xtask item-text)"]
fn generated_dictionaries_read_their_own_text() {
    // Real dictionaries (`cargo xtask item-text --out <dir>`), never committed: each one reads
    // a rare ring written with its own words.
    let dir = std::env::var("EXILED_ITEM_TEXT").expect("EXILED_ITEM_TEXT");
    let mut dicts: Vec<Dictionary> = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        for file in std::fs::read_dir(entry.path()).unwrap().flatten() {
            let v: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(file.path()).unwrap()).unwrap();
            dicts.push(serde_json::from_value(v["dictionary"].clone()).unwrap());
        }
    }
    for code in SUPPORTED {
        let d = dicts
            .iter()
            .find(|d| d.language.code() == code)
            .unwrap_or_else(|| panic!("{code}: no dictionary"));
        let rare = d
            .rarities
            .iter()
            .find(|(_, r)| **r == Rarity::Rare)
            .map(|(w, _)| w.clone())
            .unwrap();
        let ring = d
            .names
            .iter()
            .find(|(_, n)| n.en == "Sapphire Ring")
            .map(|(k, _)| k.clone())
            .unwrap();
        let class = d
            .classes
            .iter()
            .find(|(_, c)| c.as_str() == "Rings")
            .map(|(k, _)| k.clone())
            .unwrap();
        let stat = |en: &str, value: &str| {
            let local = d
                .stats
                .iter()
                .filter(|(_, e)| e.as_str() == en)
                .map(|(k, _)| k.as_str())
                .min_by_key(|k| k.len())
                .unwrap_or_else(|| panic!("{code}: no `{en}`"));
            local.replacen('#', value, 1)
        };
        let text = format!(
            "Klasse: {class}\nRaritet: {rare}\nGrim Coil\n{ring}\n--------\n{}: 81\n--------\n{}\n{}\n",
            d.labels.item_level[0],
            stat("# to maximum Life", "+68"),
            stat("#% to Fire Resistance", "+31"),
        );
        let item = parse_localized(&text, &dicts).unwrap_or_else(|e| panic!("{code}: {e}\n{text}"));
        assert_eq!(
            item.base_type, "Sapphire Ring",
            "{code}: {:?} {text}",
            item.language
        );
        assert_eq!(item.modifiers.len(), 2, "{code}");
    }
}
