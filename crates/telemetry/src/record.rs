//! What a telemetry record holds: parsed fields only, never text from the clipboard.
//!
//! A record is built from an [`item_parser::Item`], field by field: item class, base type
//! (not for magic items, whose base line is the full magic name), item level, rarity and,
//! for each explicit mod, its key (the stat templates, numbers replaced by `#`), affix
//! (when the advanced text says it), tier (advanced text only) and the fractured flag.
//! Rare and unique names, mod values, notes, the clipboard text and anything else on the
//! item are left out. Anything that does not look like game text (digits in a template,
//! unexpected characters, too long) drops the whole record instead of being sent.

use item_parser::{Item, ModKind, Rarity};
use serde::{Deserialize, Serialize};

/// Payload schema; the backend refuses other versions.
pub const SCHEMA_VERSION: u32 = 1;
/// Explicit mods per record (rares have at most 6; room for future caps).
pub const MAX_MODS: usize = 12;
/// Stat lines per mod (hybrid mods have 2).
pub const MAX_LINES_PER_MOD: usize = 4;
/// Length of a mod key.
pub const MAX_KEY_LEN: usize = 200;
/// Length of an item class or base type.
pub const MAX_NAME_LEN: usize = 64;
/// Highest item level.
pub const MAX_ITEM_LEVEL: u32 = 100;
/// Highest mod tier accepted.
pub const MAX_TIER: u32 = 30;

/// Rarities telemetry looks at: the ones mods roll on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObsRarity {
    Normal,
    Magic,
    Rare,
}

impl ObsRarity {
    fn of(r: Rarity) -> Option<Self> {
        match r {
            Rarity::Normal => Some(Self::Normal),
            Rarity::Magic => Some(Self::Magic),
            Rarity::Rare => Some(Self::Rare),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Affix {
    Prefix,
    Suffix,
}

/// One explicit mod, without its values.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObsMod {
    /// Stat templates joined by ` / ` (e.g. `+# to maximum Life`). The key weights use.
    pub key: String,
    /// Known only from the advanced text (Ctrl+Alt+C).
    pub affix: Option<Affix>,
    /// Known only from the advanced text.
    pub tier: Option<u32>,
    pub fractured: bool,
}

/// A checked item, as sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemObservation {
    pub item_class: String,
    /// `None` for magic items (their base line is the full magic name).
    pub base: Option<String>,
    pub item_level: u32,
    pub rarity: ObsRarity,
    pub mods: Vec<ObsMod>,
}

/// One explanation of a detected craft, with its weight (the weights of a record add up
/// to 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub currency: Currency,
    pub weight: f64,
}

/// Currencies a craft can be put down to from a before/after diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Currency {
    Transmutation,
    Augmentation,
    Regal,
    Alchemy,
    Exalted,
    Chaos,
    Annulment,
    Essence,
}

/// A craft detected from two checks of the same item in a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftObservation {
    pub item_class: String,
    pub base: Option<String>,
    pub item_level: u32,
    pub before: ObsRarity,
    pub after: ObsRarity,
    pub candidates: Vec<Candidate>,
    pub added: Vec<ObsMod>,
    pub removed: Vec<ObsMod>,
}

/// One entry of a batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Record {
    Check(ItemObservation),
    Craft(CraftObservation),
}

/// What the app posts: records of one league, with the consent they were collected under.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub schema: u32,
    pub terms_version: u32,
    pub data_types: Vec<domain::TelemetryDataType>,
    pub install_id: String,
    pub app_version: String,
    pub league: String,
    pub records: Vec<Record>,
}

/// Item class, base type or league: letters, digits, spaces and `'-,:()`, 1 to
/// [`MAX_NAME_LEN`] characters.
pub fn valid_name(s: &str) -> bool {
    let len = s.chars().count();
    (1..=MAX_NAME_LEN).contains(&len)
        && s.trim() == s
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-' | ',' | ':' | '(' | ')'))
}

/// A mod key: stat templates, so no digits (numbers became `#`) and only the punctuation
/// stat lines use.
pub fn valid_key(s: &str) -> bool {
    let len = s.chars().count();
    (1..=MAX_KEY_LEN).contains(&len)
        && s.trim() == s
        && s.chars().all(|c| {
            (c.is_alphabetic() && !c.is_numeric())
                || matches!(
                    c,
                    ' ' | '#' | '%' | '+' | '-' | '(' | ')' | ',' | '.' | '\'' | '/' | ':'
                )
        })
}

/// The key of a modifier: its templates joined by ` / `. `None` when it does not look
/// like stat text.
fn mod_key(lines: &[item_parser::ModLine]) -> Option<String> {
    if lines.is_empty() || lines.len() > MAX_LINES_PER_MOD {
        return None;
    }
    let key = lines
        .iter()
        .map(|l| l.template.trim())
        .collect::<Vec<_>>()
        .join(" / ");
    valid_key(&key).then_some(key)
}

/// Explicit mods a rarity can hold (total, prefixes, suffixes); the backend refuses a whole
/// batch with a record past them, so such an item is not recorded at all.
pub fn caps(rarity: ObsRarity) -> (usize, usize, usize) {
    match rarity {
        ObsRarity::Normal => (0, 0, 0),
        ObsRarity::Magic => (2, 1, 1),
        ObsRarity::Rare => (6, 3, 3),
    }
}

fn fits_caps(rarity: ObsRarity, mods: &[ObsMod]) -> bool {
    let (total, prefixes, suffixes) = caps(rarity);
    let count = |a| mods.iter().filter(|m| m.affix == Some(a)).count();
    mods.len() <= total && count(Affix::Prefix) <= prefixes && count(Affix::Suffix) <= suffixes
}

/// The record for a checked item, or `None` when telemetry does not look at it (not
/// normal/magic/rare, corrupted, unidentified, mirrored, no item class or level) or a
/// field does not look like game text.
pub fn observe(item: &Item) -> Option<ItemObservation> {
    let rarity = ObsRarity::of(item.rarity)?;
    if item.corrupted || item.unidentified || item.mirrored {
        return None;
    }
    let item_class = item.item_class.as_deref().map(str::trim)?;
    if !valid_name(item_class) {
        return None;
    }
    let item_level = item
        .item_level
        .filter(|l| (1..=MAX_ITEM_LEVEL).contains(l))?;
    let base = match rarity {
        ObsRarity::Magic => None,
        ObsRarity::Normal | ObsRarity::Rare => {
            let base = item.base_type.trim();
            if !valid_name(base) {
                return None;
            }
            Some(base.to_owned())
        }
    };
    let mut mods = Vec::new();
    for m in &item.modifiers {
        let affix = match m.kind {
            ModKind::Prefix => Some(Affix::Prefix),
            ModKind::Suffix => Some(Affix::Suffix),
            ModKind::Explicit => None,
            // Implicits, runes, enchants and unique mods do not roll from the pools.
            _ => continue,
        };
        // Crafted and desecrated mods do not follow the spawn weights.
        if m.crafted || m.desecrated {
            continue;
        }
        let key = mod_key(&m.lines)?;
        let tier = match m.tier {
            Some(t) if (1..=MAX_TIER).contains(&t) => Some(t),
            Some(_) => return None,
            None => None,
        };
        mods.push(ObsMod {
            key,
            affix,
            tier,
            fractured: m.fractured,
        });
    }
    if mods.len() > MAX_MODS || !fits_caps(rarity, &mods) {
        return None;
    }
    Some(ItemObservation {
        item_class: item_class.to_owned(),
        base,
        item_level,
        rarity,
        mods,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RARE: &str = "Item Class: Rings
Rarity: Rare
Doom Loop
Ruby Ring
--------
Requirements:
Level: 40
--------
Item Level: 75
--------
+25% to Fire Resistance (implicit)
--------
+52 to maximum Life
+31% to Cold Resistance
12% increased Rarity of Items found
";

    #[test]
    fn rare_record_has_no_name_and_no_values() {
        let item = item_parser::parse(RARE).unwrap();
        let obs = observe(&item).unwrap();
        assert_eq!(obs.item_class, "Rings");
        assert_eq!(obs.base.as_deref(), Some("Ruby Ring"));
        assert_eq!(obs.item_level, 75);
        assert_eq!(obs.rarity, ObsRarity::Rare);
        let keys: Vec<&str> = obs.mods.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "+# to maximum Life",
                "+#% to Cold Resistance",
                "#% increased Rarity of Items found"
            ]
        );
        let json = serde_json::to_string(&Record::Check(obs)).unwrap();
        assert!(!json.contains("Doom Loop"), "{json}");
        assert!(!json.contains("52"), "{json}");
        assert!(!json.contains("implicit"), "{json}");
    }

    #[test]
    fn magic_items_send_no_base_line() {
        let text = "Item Class: Rings
Rarity: Magic
Ruby Ring of the Whelpling
--------
Item Level: 12
--------
+8% to Fire Resistance (implicit)
--------
+11 to maximum Life
";
        let obs = observe(&item_parser::parse(text).unwrap()).unwrap();
        assert_eq!(obs.base, None);
        assert_eq!(obs.mods.len(), 1);
    }

    #[test]
    fn uniques_corrupted_and_currency_are_left_out() {
        let unique = RARE.replace("Rarity: Rare", "Rarity: Unique");
        assert_eq!(observe(&item_parser::parse(&unique).unwrap()), None);
        let corrupted = format!("{RARE}--------\nCorrupted\n");
        assert_eq!(observe(&item_parser::parse(&corrupted).unwrap()), None);
        let currency = "Item Class: Stackable Currency
Rarity: Currency
Chaos Orb
--------
Stack Size: 3/20
";
        assert_eq!(observe(&item_parser::parse(currency).unwrap()), None);
    }

    #[test]
    fn odd_text_drops_the_record() {
        assert!(!valid_key("+52 to maximum Life"));
        assert!(!valid_key("<script>"));
        assert!(valid_key("Adds # to # Physical Damage to Attacks"));
        assert!(!valid_name("Ruby Ring\nDoom"));
        assert!(!valid_name(""));
        assert!(valid_name("Conquerors of Wraeclast"));
        let seven = RARE.replace(
            "12% increased Rarity of Items found",
            "12% increased Rarity of Items found\n+5 to Strength\n+6 to Dexterity\n+7 to Intelligence\n+8 to Armour",
        );
        assert_eq!(
            observe(&item_parser::parse(&seven).unwrap()),
            None,
            "past the rare caps"
        );
        let no_level = RARE.replace("Item Level: 75", "Item Level: 0");
        assert_eq!(observe(&item_parser::parse(&no_level).unwrap()), None);
    }

    #[test]
    fn batch_shape() {
        let batch = Batch {
            schema: SCHEMA_VERSION,
            terms_version: 1,
            data_types: vec![domain::TelemetryDataType::CraftingOutcomes],
            install_id: "0123456789abcdef0123456789abcdef".into(),
            app_version: "0.3.0".into(),
            league: "Standard".into(),
            records: vec![Record::Craft(CraftObservation {
                item_class: "Rings".into(),
                base: Some("Ruby Ring".into()),
                item_level: 75,
                before: ObsRarity::Rare,
                after: ObsRarity::Rare,
                candidates: vec![Candidate {
                    currency: Currency::Exalted,
                    weight: 1.0,
                }],
                added: vec![ObsMod {
                    key: "+# to maximum Life".into(),
                    affix: None,
                    tier: None,
                    fractured: false,
                }],
                removed: vec![],
            })],
        };
        let json = serde_json::to_value(&batch).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "schema": 1,
                "terms_version": 1,
                "data_types": ["crafting_outcomes"],
                "install_id": "0123456789abcdef0123456789abcdef",
                "app_version": "0.3.0",
                "league": "Standard",
                "records": [{
                    "type": "craft",
                    "item_class": "Rings",
                    "base": "Ruby Ring",
                    "item_level": 75,
                    "before": "rare",
                    "after": "rare",
                    "candidates": [{"currency": "exalted", "weight": 1.0}],
                    "added": [{"key": "+# to maximum Life", "affix": null, "tier": null, "fractured": false}],
                    "removed": []
                }]
            })
        );
        let back: Batch = serde_json::from_value(json).unwrap();
        assert_eq!(back, batch);
    }
}
