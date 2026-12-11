use item_parser::{GrantedSkill, ModKind, ParseError, Rarity, parse};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn rare_bow_advanced() {
    let item = parse(&fixture("rare_bow_advanced")).unwrap();
    assert_eq!(item.item_class.as_deref(), Some("Bows"));
    assert_eq!(item.rarity, Rarity::Rare);
    assert_eq!(item.name.as_deref(), Some("Gale Song"));
    assert_eq!(item.base_type, "Dualstring Bow");
    assert_eq!(item.item_level, Some(78));
    assert_eq!(item.quality, Some(12));
    assert_eq!(item.requirements.level, Some(60));
    assert_eq!(item.requirements.dex, Some(128));
    assert!(item.advanced);

    let phys = item
        .properties
        .iter()
        .find(|p| p.name == "Physical Damage")
        .unwrap();
    assert_eq!(phys.value, "41-77");
    assert!(phys.augmented);
    let ele = item
        .properties
        .iter()
        .find(|p| p.name == "Elemental Damage")
        .unwrap();
    assert_eq!(ele.value, "18-31 (fire), 4-66 (lightning)");

    let prefixes: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Prefix)
        .collect();
    let suffixes: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Suffix)
        .collect();
    assert_eq!(prefixes.len(), 3);
    assert_eq!(suffixes.len(), 2);

    // Hybrid prefix: two lines under one header.
    let robust = prefixes
        .iter()
        .find(|m| m.name.as_deref() == Some("Robust"))
        .unwrap();
    assert_eq!(robust.tier, Some(3));
    assert_eq!(robust.tags, ["Damage", "Physical", "Attack"]);
    assert_eq!(robust.lines.len(), 2);
    assert_eq!(robust.lines[0].template, "#% increased Physical Damage");
    assert_eq!(robust.lines[1].text, "+88 to Accuracy Rating");
    assert_eq!(robust.lines[1].values[0].min, Some(77.0));
}

#[test]
fn magic_item_advanced_splits_name_and_base() {
    let item = parse(&fixture("magic_mace_advanced")).unwrap();
    assert_eq!(item.rarity, Rarity::Magic);
    assert_eq!(item.name.as_deref(), Some("Humming Forge Maul of the Bear"));
    assert_eq!(item.base_type, "Forge Maul");
    assert_eq!(item.modifiers.len(), 2);
    assert_eq!(item.modifiers[1].lines[0].template, "+# to Strength");
}

/// The item of the bug report: a magic pair of gloves, prefix and suffix around the base.
#[test]
fn magic_gloves_advanced_have_their_base() {
    let item = parse(&fixture("magic_gloves_advanced")).unwrap();
    assert_eq!(item.rarity, Rarity::Magic);
    assert_eq!(item.item_class.as_deref(), Some("Gloves"));
    assert_eq!(item.name.as_deref(), Some("Glinting Gauze Wraps of Skill"));
    assert_eq!(item.base_type, "Gauze Wraps");
    assert_eq!(item.item_level, Some(5));
    let templates: Vec<&str> = item
        .modifiers
        .iter()
        .map(|m| m.lines[0].template.as_str())
        .collect();
    assert_eq!(
        templates,
        [
            "Adds # to # Physical Damage to Attacks",
            "#% increased Attack Speed"
        ]
    );
    assert_eq!(item.modifiers[0].tier, Some(9));
    assert_eq!(item.modifiers[1].tier, Some(4));
}

/// Simple text names no affixes: the line stays the base, nothing is guessed.
#[test]
fn magic_gloves_simple_keep_the_line() {
    let item = parse(&fixture("magic_gloves_simple")).unwrap();
    assert_eq!(item.rarity, Rarity::Magic);
    assert_eq!(item.name, None);
    assert_eq!(item.base_type, "Glinting Gauze Wraps of Skill");
    assert_eq!(item.modifiers.len(), 2);
}

#[test]
fn magic_items_with_one_affix() {
    let boots = parse(&fixture("magic_boots_prefix_only_advanced")).unwrap();
    assert_eq!(boots.base_type, "Runeforged Leather Shoes");
    assert_eq!(
        boots.name.as_deref(),
        Some("Runner's Runeforged Leather Shoes")
    );
    let ring = parse(&fixture("magic_ring_suffix_only_advanced")).unwrap();
    assert_eq!(ring.base_type, "Iron Ring");
    assert_eq!(ring.name.as_deref(), Some("Iron Ring of the Lynx"));
    // The implicit is not an affix: it never strips anything.
    assert_eq!(ring.modifiers[0].kind, ModKind::Implicit);
}

/// An affix name that is not at the edge of the line (or empty) strips nothing.
#[test]
fn magic_affix_names_only_strip_at_the_edges() {
    let text = "Item Class: Rings\nRarity: Magic\nIron Ring\n--------\nItem Level: 20\n--------\n{ Suffix Modifier \"of the Lynx\" (Tier: 7) — Attribute }\n+9(9-12) to Dexterity\n";
    let item = parse(text).unwrap();
    assert_eq!(item.base_type, "Iron Ring");
    assert_eq!(item.name, None);
    let tablet = parse(&fixture("magic_tablet_empty_affix_name")).unwrap();
    assert_eq!(tablet.base_type, "Temple Tablet");
    assert_eq!(tablet.name, None);
    // "Ring" inside "Iron Ring" is no prefix: only a whole word at the start is.
    let text = "Item Class: Rings\nRarity: Magic\nIronclad Ring\n--------\nItem Level: 20\n--------\n{ Prefix Modifier \"Iron\" (Tier: 7) — Defences }\n+9(9-12) to Armour\n";
    let item = parse(text).unwrap();
    assert_eq!(item.base_type, "Ironclad Ring");
    assert_eq!(item.name, None);
}

#[test]
fn normal_gloves_base_is_the_line() {
    let item = parse(&fixture("normal_gloves")).unwrap();
    assert_eq!(item.rarity, Rarity::Normal);
    assert_eq!(item.name, None);
    assert_eq!(item.base_type, "Gauze Wraps");
    assert!(item.modifiers.is_empty());
}

#[test]
fn unique_ignores_flavour_text() {
    let item = parse(&fixture("unique_focus_advanced")).unwrap();
    assert_eq!(item.rarity, Rarity::Unique);
    assert_eq!(item.name.as_deref(), Some("Whisper of the Tide"));
    assert_eq!(item.modifiers.len(), 3);
    assert!(item.modifiers.iter().all(|m| m.kind == ModKind::Unique));
    assert_eq!(item.modifiers[2].lines[0].values[0].min, None);
}

#[test]
fn simple_text_splits_implicit_and_explicit() {
    let item = parse(&fixture("rare_ring_simple")).unwrap();
    assert!(!item.advanced);
    assert_eq!(item.requirements.level, Some(52));

    let implicit: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Implicit)
        .collect();
    assert_eq!(implicit.len(), 1);
    assert_eq!(implicit[0].lines[0].text, "+24% to Cold Resistance");

    let explicit: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Explicit)
        .collect();
    assert_eq!(explicit.len(), 4);
    assert_eq!(explicit[0].lines[0].template, "+# to maximum Life");
    assert_eq!(explicit[0].lines[0].values[0].value, 68.0);
}

/// Denilson's Onslaught Core as simple text (Ctrl+C without Alt), the same lines his PoB
/// export gives: markers instead of headers, no tiers. Written from the real capture
/// `rare_crossbow_fractured_corrupted` (same item, same values).
#[test]
fn crossbow_simple_text_keeps_origins_and_both_values() {
    let item = parse(&fixture("rare_crossbow_fractured_corrupted_simple")).unwrap();
    assert!(!item.advanced);
    assert_eq!(item.base_type, "Gemini Crossbow");
    assert_eq!(item.item_level, Some(86));
    assert!(item.corrupted);
    assert!(item.fractured);
    let find = |text: &str| {
        item.modifiers
            .iter()
            .find(|m| m.lines[0].text.starts_with(text))
            .unwrap_or_else(|| panic!("{text}"))
    };
    let elemental = find("135% increased Elemental Damage with Attacks");
    assert!(elemental.fractured);
    assert_eq!(elemental.tier, None);
    let lightning = find("Adds 9 to 313 Lightning Damage");
    assert!(lightning.desecrated);
    assert_eq!(lightning.lines[0].template, "Adds # to # Lightning Damage");
    let values: Vec<f64> = lightning.lines[0].values.iter().map(|r| r.value).collect();
    assert_eq!(values, [9.0, 313.0]);
    assert!(find("24% chance to gain Onslaught").crafted);
    assert_eq!(
        item.modifiers
            .iter()
            .filter(|m| m.kind == ModKind::Rune)
            .count(),
        2
    );
    assert_eq!(find("Loads an additional bolt").kind, ModKind::Implicit);
}

#[test]
fn rune_desecrated_and_fractured_markers() {
    let item = parse(&fixture("crossbow_marked_advanced")).unwrap();
    assert_eq!(item.sockets.as_deref(), Some("S S"));
    assert_eq!(item.requirements.str, Some(81));
    assert_eq!(item.requirements.dex, Some(81));

    let rune = item
        .modifiers
        .iter()
        .find(|m| m.kind == ModKind::Rune)
        .unwrap();
    assert_eq!(rune.lines[0].text, "30% increased Physical Damage");

    let implicit = item
        .modifiers
        .iter()
        .find(|m| m.kind == ModKind::Implicit)
        .unwrap();
    assert_eq!(
        implicit.lines[0].text,
        "Grenade Skills Fire an additional Projectile"
    );

    let gleaming = item
        .modifiers
        .iter()
        .find(|m| m.name.as_deref() == Some("Gleaming"))
        .unwrap();
    assert!(gleaming.desecrated);
    assert_eq!(gleaming.lines[0].text, "Adds 21 to 39 Physical Damage");

    let celebration = item
        .modifiers
        .iter()
        .find(|m| m.name.as_deref() == Some("of Celebration"))
        .unwrap();
    assert!(celebration.fractured);
    assert_eq!(celebration.tier, None);
}

#[test]
fn corrupted_waystone_with_note() {
    let item = parse(&fixture("waystone_advanced")).unwrap();
    assert_eq!(item.waystone_tier, Some(15));
    assert!(item.corrupted);
    assert_eq!(item.note.as_deref(), Some("~price 3 exalted"));
    assert_eq!(item.modifiers.len(), 2);
    assert_eq!(
        item.modifiers[0].lines[0].text,
        "Area has patches of Ignited Ground"
    );
    let pack = item
        .properties
        .iter()
        .find(|p| p.name == "Pack Size")
        .unwrap();
    assert_eq!(pack.value, "+21%");
}

#[test]
fn currency_stack() {
    let item = parse(&fixture("currency_stack")).unwrap();
    assert_eq!(item.rarity, Rarity::Currency);
    assert_eq!(item.base_type, "Exalted Orb");
    let stack = item.stack_size.unwrap();
    assert_eq!((stack.current, stack.max), (7, 20));
    assert!(item.modifiers.is_empty());
}

#[test]
fn normal_item() {
    let item = parse(&fixture("normal_helmet")).unwrap();
    assert_eq!(item.rarity, Rarity::Normal);
    assert_eq!(item.base_type, "Expert Warrior Greathelm");
    assert_eq!(item.quality, Some(7));
    assert_eq!(item.requirements.str, Some(151));
    assert!(item.modifiers.is_empty());
}

#[test]
fn unidentified_rare_has_no_mods() {
    let item = parse(&fixture("unidentified_rare")).unwrap();
    assert!(item.unidentified);
    assert_eq!(item.name, None);
    assert_eq!(item.base_type, "Expert Hexer's Robe");
    assert!(item.modifiers.is_empty());
}

#[test]
fn legacy_requirements_block() {
    let item = parse(&fixture("legacy_requirements")).unwrap();
    assert_eq!(item.requirements.level, Some(45));
    assert_eq!(item.requirements.str, Some(78));
    assert_eq!(item.modifiers.len(), 2);
}

#[test]
fn windows_line_endings() {
    let crlf = fixture("rare_bow_advanced").replace('\n', "\r\n");
    let lf = parse(&fixture("rare_bow_advanced")).unwrap();
    assert_eq!(parse(&crlf).unwrap(), lf);
}

#[test]
fn rejects_non_item_text() {
    assert_eq!(parse(""), Err(ParseError::Empty));
    assert_eq!(parse("   \n\n"), Err(ParseError::Empty));
    assert_eq!(parse("hunter2"), Err(ParseError::MissingRarity));
    assert_eq!(
        parse("Rarity: Rare\n--------\nItem Level: 3"),
        Err(ParseError::MissingBaseType)
    );
}

#[test]
fn serializes_to_json() {
    let item = parse(&fixture("rare_ring_simple")).unwrap();
    let json = serde_json::to_value(&item).unwrap();
    assert_eq!(json["rarity"], "rare");
    assert_eq!(json["modifiers"][0]["kind"], "implicit");
}

// ---------------------------------------------------------------------------
// Real in-game captures (Ctrl+C / Ctrl+Alt+C, English client), one row per fixture.
// ---------------------------------------------------------------------------

/// Expected `(kind, tier, line count)` of one modifier.
type ModSig = (ModKind, Option<u32>, usize);

const IMPLICIT: ModKind = ModKind::Implicit;
const PREFIX: ModKind = ModKind::Prefix;
const SUFFIX: ModKind = ModKind::Suffix;
const UNIQUE: ModKind = ModKind::Unique;
const RUNE: ModKind = ModKind::Rune;

#[derive(Default)]
struct Flags {
    corrupted: bool,
    unidentified: bool,
    mirrored: bool,
    fractured: bool,
}

struct Case {
    file: &'static str,
    class: &'static str,
    rarity: Rarity,
    name: Option<&'static str>,
    base: &'static str,
    item_level: Option<u32>,
    quality: Option<u32>,
    stack: Option<(u32, u32)>,
    flags: Flags,
    mods: Vec<ModSig>,
}

impl Case {
    fn new(file: &'static str, class: &'static str, rarity: Rarity, base: &'static str) -> Self {
        Self {
            file,
            class,
            rarity,
            name: None,
            base,
            item_level: None,
            quality: None,
            stack: None,
            flags: Flags::default(),
            mods: Vec::new(),
        }
    }
    fn name(mut self, name: &'static str) -> Self {
        self.name = Some(name);
        self
    }
    fn ilvl(mut self, level: u32) -> Self {
        self.item_level = Some(level);
        self
    }
    fn quality(mut self, quality: u32) -> Self {
        self.quality = Some(quality);
        self
    }
    fn stack(mut self, current: u32, max: u32) -> Self {
        self.stack = Some((current, max));
        self
    }
    fn corrupted(mut self) -> Self {
        self.flags.corrupted = true;
        self
    }
    fn unidentified(mut self) -> Self {
        self.flags.unidentified = true;
        self
    }
    fn mirrored(mut self) -> Self {
        self.flags.mirrored = true;
        self
    }
    fn fractured(mut self) -> Self {
        self.flags.fractured = true;
        self
    }
    fn mods(mut self, mods: &[ModSig]) -> Self {
        self.mods = mods.to_vec();
        self
    }
}

fn currency(file: &'static str, base: &'static str, current: u32, max: u32) -> Case {
    Case::new(file, "Stackable Currency", Rarity::Currency, base).stack(current, max)
}

fn omen(file: &'static str, base: &'static str, current: u32) -> Case {
    Case::new(file, "Omen", Rarity::Currency, base).stack(current, 10)
}

fn real_captures() -> Vec<Case> {
    use Rarity::*;
    vec![
        // Weapons
        Case::new(
            "rare_crossbow_fractured_corrupted",
            "Crossbows",
            Rare,
            "Gemini Crossbow",
        )
        .name("Onslaught Core")
        .ilvl(86)
        .quality(20)
        .corrupted()
        .fractured()
        .mods(&[
            (RUNE, None, 1),
            (RUNE, None, 1),
            (IMPLICIT, None, 1),
            (PREFIX, Some(1), 1),
            (PREFIX, Some(1), 1),
            (PREFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
            (SUFFIX, None, 1),
        ]),
        Case::new(
            "rare_crossbow_fractured",
            "Crossbows",
            Rare,
            "Gemini Crossbow",
        )
        .name("Beast Core")
        .ilvl(82)
        .quality(20)
        .fractured()
        .mods(&[
            (RUNE, None, 1),
            (IMPLICIT, None, 1),
            (PREFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
        ]),
        Case::new("normal_crossbow", "Crossbows", Normal, "Gemini Crossbow")
            .ilvl(81)
            .mods(&[(IMPLICIT, None, 1)]),
        // Armour
        Case::new("rare_gloves_fractured", "Gloves", Rare, "Stalking Bracers")
            .name("Blood Talons")
            .ilvl(81)
            .quality(25)
            .fractured()
            .mods(&[
                (RUNE, None, 1),
                (RUNE, None, 1),
                (PREFIX, Some(1), 2),
                (PREFIX, Some(1), 1),
                (PREFIX, Some(1), 1),
                (SUFFIX, Some(1), 1),
                (SUFFIX, Some(1), 1),
                (SUFFIX, Some(2), 1),
                (SUFFIX, Some(5), 1),
            ]),
        Case::new("unique_helmet", "Helmets", Unique, "Runemastered Viper Cap")
            .name("Constricting Command")
            .ilvl(80)
            .quality(20)
            .mods(&[(UNIQUE, None, 1); 4]),
        Case::new(
            "unique_helmet_corrupted",
            "Helmets",
            Unique,
            "Runemastered Viper Cap",
        )
        .name("Constricting Command")
        .ilvl(80)
        .quality(20)
        .corrupted()
        .mods(&[
            (RUNE, None, 1),
            (UNIQUE, None, 1),
            (UNIQUE, None, 1),
            (UNIQUE, None, 1),
            (UNIQUE, None, 1),
        ]),
        // Jewellery
        Case::new("rare_ring_quality_type", "Rings", Rare, "Gold Ring")
            .name("Behemoth Spiral")
            .ilvl(83)
            .quality(20)
            .fractured()
            .mods(&[
                (IMPLICIT, None, 1),
                (PREFIX, Some(1), 1),
                (PREFIX, Some(1), 1),
                (PREFIX, Some(1), 1),
                (SUFFIX, Some(1), 1),
                (SUFFIX, Some(1), 1),
                (SUFFIX, Some(2), 1),
            ]),
        Case::new(
            "rare_amulet_granted_skill",
            "Amulets",
            Rare,
            "Absent Amulet",
        )
        .name("Agony Idol")
        .ilvl(79)
        .quality(20)
        .fractured()
        .mods(&[
            (IMPLICIT, None, 2),
            (PREFIX, Some(3), 1),
            (PREFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
            (SUFFIX, Some(5), 1),
        ]),
        Case::new("unique_ring_mirrored", "Rings", Unique, "Ring")
            .name("Kalandra's Touch")
            .ilvl(82)
            .mirrored()
            .mods(&[(UNIQUE, None, 1)]),
        Case::new("unique_belt_implicits", "Belts", Unique, "Heavy Belt")
            .name("Headhunter")
            .ilvl(84)
            .mods(&[
                (IMPLICIT, None, 1),
                (IMPLICIT, None, 1),
                (UNIQUE, None, 1),
                (UNIQUE, None, 1),
                (UNIQUE, None, 1),
                (UNIQUE, None, 1),
            ]),
        // Flasks and charms
        Case::new(
            "magic_life_flask",
            "Life Flasks",
            Magic,
            "Ultimate Life Flask",
        )
        .name("Bubbling Ultimate Life Flask of the Bottomless")
        .ilvl(80)
        .quality(20)
        .mods(&[(PREFIX, Some(1), 1), (SUFFIX, Some(3), 1)]),
        Case::new(
            "unique_mana_flask",
            "Mana Flasks",
            Unique,
            "Gargantuan Mana Flask",
        )
        .name("Lavianga's Spirits")
        .ilvl(79)
        .quality(20)
        .mods(&[(UNIQUE, None, 1), (UNIQUE, None, 1)]),
        Case::new("unique_charm", "Charms", Unique, "Golden Charm")
            .name("Rite of Passage")
            .ilvl(80)
            .mods(&[(IMPLICIT, None, 1), (UNIQUE, None, 1)]),
        // Jewels
        Case::new("magic_jewel_sapphire", "Jewels", Magic, "Sapphire")
            .name("Mystic Sapphire")
            .ilvl(82)
            .mods(&[(PREFIX, Some(1), 1)]),
        Case::new("magic_jewel_ruby", "Jewels", Magic, "Ruby")
            .name("Haemorrhaging Ruby")
            .ilvl(81)
            .mods(&[(PREFIX, Some(1), 1)]),
        Case::new("rare_jewel_corrupted", "Jewels", Rare, "Ruby")
            .name("Blight Splinter")
            .ilvl(84)
            .corrupted()
            .mods(&[
                (PREFIX, Some(1), 1),
                (PREFIX, Some(1), 1),
                (SUFFIX, Some(1), 1),
                (SUFFIX, Some(1), 1),
            ]),
        // Endgame
        Case::new(
            "rare_waystone_tier_6",
            "Waystones",
            Rare,
            "Waystone (Tier 6)",
        )
        .name("Iron Determination")
        .ilvl(75)
        .mods(&[
            (PREFIX, Some(1), 1),
            (PREFIX, Some(1), 2),
            (PREFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
            (SUFFIX, Some(1), 1),
        ]),
        Case::new(
            "rare_waystone_tier_16_corrupted",
            "Waystones",
            Rare,
            "Waystone (Tier 16)",
        )
        .name("Haunted Charge")
        .ilvl(81)
        .corrupted()
        .mods(&[
            (PREFIX, None, 1),
            (PREFIX, None, 1),
            (PREFIX, None, 1),
            (SUFFIX, None, 1),
            (SUFFIX, None, 1),
            (SUFFIX, None, 2),
        ]),
        Case::new("magic_waystone", "Waystones", Magic, "Waystone (Tier 6)")
            .name("Waystone (Tier 6) of Erosion")
            .ilvl(81)
            .mods(&[(SUFFIX, Some(1), 1)]),
        Case::new("normal_tablet", "Tablet", Normal, "Irradiated Tablet")
            .ilvl(79)
            .mods(&[(IMPLICIT, None, 2)]),
        Case::new(
            "magic_tablet_empty_affix_name",
            "Tablet",
            Magic,
            "Temple Tablet",
        )
        .ilvl(79)
        .mods(&[(IMPLICIT, None, 2), (SUFFIX, Some(1), 1)]),
        Case::new("unique_tablet", "Tablet", Unique, "Overseer Tablet")
            .name("Season of the Hunt")
            .ilvl(82)
            .mods(&[(IMPLICIT, None, 2), (UNIQUE, None, 1)]),
        Case::new(
            "unique_tablet_unidentified",
            "Tablet",
            Unique,
            "Overseer Tablet",
        )
        .ilvl(84)
        .unidentified()
        .mods(&[(IMPLICIT, None, 2)]),
        Case::new(
            "normal_map_fragment",
            "Map Fragments",
            Normal,
            "Head of the King",
        ),
        Case::new(
            "pinnacle_key",
            "Pinnacle Keys",
            Currency,
            "Call of the Shadows",
        )
        .stack(2, 5),
        Case::new("trial_coin", "Trial Coins", Currency, "Djinn Barya").ilvl(81),
        Case::new(
            "inscribed_ultimatum",
            "Inscribed Ultimatum",
            Currency,
            "Inscribed Ultimatum",
        )
        .ilvl(81),
        Case::new(
            "vault_key",
            "Vault Keys",
            Currency,
            "Twilight Reliquary Key",
        ),
        // Currency
        currency("currency_overstacked", "Orb of Transmutation", 1041, 40),
        currency(
            "currency_perfect_augmentation",
            "Perfect Orb of Augmentation",
            2,
            30,
        ),
        currency("currency_divine_orb", "Divine Orb", 135, 10),
        currency("currency_shard", "Artificer's Shard", 4, 10),
        currency("currency_chaos_orb", "Chaos Orb", 27, 20),
        currency("currency_liquid_emotion", "Liquid Disgust", 7, 10),
        currency("currency_abyssal_bone", "Preserved Jawbone", 21, 20),
        currency(
            "currency_verisium_crest",
            "Vorana's Crest of the Scythe",
            14,
            10,
        ),
        currency("currency_void_flux", "Void Flux", 1, 10),
        currency("currency_catalyst", "Necrotic Catalyst", 16, 20),
        currency(
            "currency_perfect_essence",
            "Perfect Essence of Opulence",
            5,
            10,
        ),
        currency(
            "currency_greater_essence_resistance",
            "Greater Essence of Insulation",
            15,
            10,
        ),
        currency(
            "currency_greater_essence_two_lines",
            "Greater Essence of Electricity",
            16,
            10,
        ),
        currency("currency_gem_flux", "Thaumaturgic Flux (Level 15)", 2, 20),
        omen("omen_liege", "Omen of the Liege", 22),
        omen("omen_refreshment", "Omen of Refreshment", 2),
        omen("omen_greater_exaltation", "Omen of Greater Exaltation", 2),
        omen("omen_logbook", "Olroth's Saga", 3),
        Case::new(
            "augment_rune",
            "Augment",
            Currency,
            "Farrul's Rune of the Hunt",
        )
        .stack(2, 10),
        // Gems
        Case::new(
            "gem_skill_max_level",
            "Skill Gems",
            Gem,
            "Powered by Verisium",
        ),
        Case::new("gem_skill_quality_unmet", "Skill Gems", Gem, "Trinity").quality(20),
        Case::new(
            "gem_skill_secondary_sections",
            "Skill Gems",
            Gem,
            "Explosive Shot",
        ),
        Case::new(
            "uncut_spirit_gem",
            "Uncut Spirit Gems",
            Currency,
            "Uncut Spirit Gem (Level 18)",
        ),
        Case::new(
            "uncut_skill_gem",
            "Uncut Skill Gems",
            Currency,
            "Uncut Skill Gem (Level 19)",
        ),
    ]
}

#[test]
fn real_captures_table() {
    let cases = real_captures();
    assert_eq!(cases.len(), 52, "one row per real capture");
    for case in cases {
        let file = case.file;
        let item = parse(&fixture(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(
            item.item_class.as_deref(),
            Some(case.class),
            "{file}: class"
        );
        assert_eq!(item.rarity, case.rarity, "{file}: rarity");
        assert_eq!(item.name.as_deref(), case.name, "{file}: name");
        assert_eq!(item.base_type, case.base, "{file}: base type");
        assert_eq!(item.item_level, case.item_level, "{file}: item level");
        assert_eq!(item.quality, case.quality, "{file}: quality");
        assert_eq!(
            item.stack_size.map(|s| (s.current, s.max)),
            case.stack,
            "{file}: stack size"
        );
        assert_eq!(item.corrupted, case.flags.corrupted, "{file}: corrupted");
        assert_eq!(
            item.unidentified, case.flags.unidentified,
            "{file}: unidentified"
        );
        assert_eq!(item.mirrored, case.flags.mirrored, "{file}: mirrored");
        assert_eq!(item.fractured, case.flags.fractured, "{file}: fractured");
        let mods: Vec<ModSig> = item
            .modifiers
            .iter()
            .map(|m| (m.kind, m.tier, m.lines.len()))
            .collect();
        assert_eq!(mods, case.mods, "{file}: modifiers");
        // Every real capture with affix headers is advanced text; none of them may leak a
        // header line into a modifier.
        for m in &item.modifiers {
            for line in &m.lines {
                assert!(!line.text.starts_with('{'), "{file}: header as mod line");
                assert!(
                    !line.text.contains("Unscalable Value"),
                    "{file}: marker kept in {:?}",
                    line.text
                );
            }
        }
    }
}

fn find_mod<'a>(item: &'a item_parser::Item, name: &str) -> &'a item_parser::Modifier {
    item.modifiers
        .iter()
        .find(|m| m.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no mod {name}"))
}

#[test]
fn real_header_state_words_and_hyphen_tags() {
    let item = parse(&fixture("rare_crossbow_fractured_corrupted")).unwrap();
    assert!(item.advanced);
    let devastating = find_mod(&item, "Devastating");
    assert!(devastating.fractured);
    assert_eq!(
        devastating.tags,
        ["Damage", "Elemental", "Fire", "Cold", "Lightning"]
    );
    assert_eq!(
        devastating.lines[0].template,
        "#% increased Elemental Damage with Attacks"
    );
    let vapourising = find_mod(&item, "Vapourising");
    assert!(vapourising.desecrated);
    assert_eq!(vapourising.lines[0].values[1].value, 313.0);
    let essence = find_mod(&item, "of the Essence");
    assert!(essence.crafted);
    assert_eq!(essence.tier, None);
    assert_eq!(essence.tags, ["Speed"]);
    let implicit = item
        .modifiers
        .iter()
        .find(|m| m.kind == ModKind::Implicit)
        .unwrap();
    assert_eq!(implicit.tags, ["Attack"]);
    assert_eq!(implicit.lines[0].text, "Loads an additional bolt");
    assert_eq!(item.sockets.as_deref(), Some("S S S"));
}

#[test]
fn real_quality_type_and_boosted_tags() {
    let item = parse(&fixture("rare_ring_quality_type")).unwrap();
    assert_eq!(item.quality, Some(20));
    assert!(
        item.properties
            .iter()
            .any(|p| p.name == "Quality (Lightning Modifiers)" && p.value == "+20%")
    );
    // "- 20% Increased" is the quality boost, not a tag.
    assert_eq!(
        find_mod(&item, "Electrocuting").tags,
        ["Damage", "Elemental", "Lightning", "Attack"]
    );
    let archaeology = find_mod(&item, "of Archaeology");
    assert!(archaeology.fractured && archaeology.crafted);
    assert!(archaeology.tags.is_empty());
}

#[test]
fn real_empty_affix_name_is_none() {
    let item = parse(&fixture("magic_tablet_empty_affix_name")).unwrap();
    let suffix = item
        .modifiers
        .iter()
        .find(|m| m.kind == ModKind::Suffix)
        .unwrap();
    assert_eq!(suffix.name, None);
    assert_eq!(suffix.tier, Some(1));
}

#[test]
fn real_reversed_ranges_and_decimals() {
    let flask = parse(&fixture("unique_mana_flask")).unwrap();
    let reduced = &flask.modifiers[1].lines[0];
    assert_eq!(reduced.template, "#% reduced Amount Recovered");
    assert_eq!(reduced.values[0].value, 79.0);
    assert_eq!(
        (reduced.values[0].min, reduced.values[0].max),
        (Some(70.0), Some(80.0))
    );
    assert_eq!(
        flask.modifiers[0].lines[0].text,
        "This Flask cannot be Used but applies its Effect constantly"
    );

    let helmet = parse(&fixture("unique_helmet_corrupted")).unwrap();
    let regen = &helmet.modifiers[3].lines[0];
    assert_eq!(regen.template, "# Life Regeneration per second");
    assert_eq!(regen.values[0].value, 9.4);
    let surrounded = &helmet.modifiers[4].lines[0];
    assert_eq!(
        (surrounded.values[0].min, surrounded.values[0].max),
        (Some(2.0), Some(4.0))
    );
}

#[test]
fn real_unscalable_value_marker() {
    let ring = parse(&fixture("unique_ring_mirrored")).unwrap();
    assert_eq!(ring.modifiers[0].lines[0].text, "Reflects opposite Ring");
    let charm = parse(&fixture("unique_charm")).unwrap();
    assert_eq!(
        charm.modifiers[0].lines[0].text,
        "Used when you kill a Rare or Unique enemy"
    );
    let waystone = parse(&fixture("magic_waystone")).unwrap();
    assert_eq!(waystone.waystone_tier, Some(6));
    assert_eq!(
        waystone.modifiers[0].lines[0].text,
        "Players are periodically Cursed with Elemental Weakness"
    );
}

#[test]
fn real_property_sections_with_free_text() {
    // Flask: "Quality" first, then free text lines.
    let flask = parse(&fixture("magic_life_flask")).unwrap();
    assert_eq!(flask.quality, Some(20));
    // Rune: "Stack Size", then a bare "Rune" line.
    let rune = parse(&fixture("augment_rune")).unwrap();
    assert_eq!(rune.requirements.level, Some(50));
    assert!(rune.properties.iter().any(|p| p.name == "Limited to"));
    // Description with "Ruby: ..." lines is not a property section.
    let liquid = parse(&fixture("currency_liquid_emotion")).unwrap();
    assert!(liquid.properties.iter().all(|p| p.name == "Stack Size"));
    let essence = parse(&fixture("currency_greater_essence_two_lines")).unwrap();
    assert!(essence.properties.iter().all(|p| p.name == "Stack Size"));
}

#[test]
fn real_gems() {
    let max = parse(&fixture("gem_skill_max_level")).unwrap();
    assert_eq!(max.gem_level, Some(20));
    assert_eq!(max.requirements.level, Some(90));
    assert_eq!(max.sockets.as_deref(), Some("G G"));
    assert!(max.modifiers.is_empty());

    let trinity = parse(&fixture("gem_skill_quality_unmet")).unwrap();
    assert_eq!(trinity.gem_level, Some(18));
    assert_eq!(trinity.quality, Some(20));
    assert_eq!(trinity.requirements.dex, Some(75));
    assert_eq!(trinity.requirements.int, Some(75));

    // Secondary skill sections ("Cost: 0 Mana", "Attack Damage: 249%") are not gem
    // properties.
    let shot = parse(&fixture("gem_skill_secondary_sections")).unwrap();
    assert_eq!(shot.gem_level, Some(10));
    assert_eq!(shot.requirements.str, Some(37));
    let names: Vec<_> = shot.properties.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Level", "Cost"]);
    assert_eq!(shot.properties[1].value, "27 Mana");
}

#[test]
fn unknown_advanced_header_is_not_a_mod() {
    let item = parse(
        "Item Class: Rings\nRarity: Rare\nX\nRuby Ring\n--------\nItem Level: 80\n--------\n\
         { Made Up Modifier Format }\n+30 to maximum Life",
    )
    .unwrap();
    assert!(item.modifiers.is_empty());
}

#[test]
fn gem_with_legacy_requirements_block() {
    let item = parse(
        "Item Class: Skill Gems\nRarity: Gem\nTrinity\n--------\n\
         Buff, Persistent, Lightning, Cold, Fire\nLevel: 18\n--------\n\
         Requirements:\nLevel: 78\nDex: 75\nInt: 75 (unmet)\n--------\n\
         Become attuned to all Elements.",
    )
    .unwrap();
    assert_eq!(item.gem_level, Some(18));
    assert_eq!(item.requirements.level, Some(78));
    assert_eq!(item.requirements.dex, Some(75));
    assert_eq!(item.requirements.int, Some(75));
}

#[test]
fn real_granted_skill_is_kept() {
    let item = parse(&fixture("rare_amulet_granted_skill")).unwrap();
    assert_eq!(
        item.granted_skills,
        [GrantedSkill {
            name: "Eternal Rage".into(),
            level: Some(18),
        }]
    );
    assert!(
        item.modifiers
            .iter()
            .flat_map(|m| &m.lines)
            .all(|l| !l.text.starts_with("Grants Skill"))
    );
}

/// Simple Ctrl+C text of the real `rare_amulet_granted_skill` capture (hand-converted):
/// the `Grants Skill:` section comes first after the item level and must not be taken as
/// the explicit block, which would drop the real explicits after it.
#[test]
fn simple_granted_skill_does_not_swallow_explicits() {
    let item = parse(&fixture("rare_amulet_granted_skill_simple")).unwrap();
    assert!(!item.advanced);
    assert_eq!(item.granted_skills.len(), 1);
    assert_eq!(item.granted_skills[0].name, "Eternal Rage");
    assert_eq!(item.granted_skills[0].level, Some(18));

    let explicit: Vec<_> = item
        .modifiers
        .iter()
        .filter(|m| m.kind == ModKind::Explicit)
        .collect();
    let texts: Vec<_> = explicit.iter().map(|m| m.lines[0].text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "33% increased Armour",
            "+50 to Spirit",
            "+3 to Level of all Projectile Skills",
            "+25% to Fire Resistance",
        ]
    );
    assert!(explicit[0].fractured);
    assert!(explicit[1].desecrated);
    assert_eq!(
        item.modifiers
            .iter()
            .filter(|m| m.kind == ModKind::Implicit)
            .count(),
        2
    );
}

#[test]
fn granted_skill_in_property_section_and_without_level() {
    let item = parse(
        "Item Class: Sceptres\nRarity: Rare\nX\nRattling Sceptre\n--------\n\
         Spirit: 100\nGrants Skill: Level 11 Purity of Fire\n--------\n\
         Item Level: 80\n--------\nGrants Skill: Made Up Skill\n--------\n\
         +30 to maximum Life",
    )
    .unwrap();
    assert_eq!(
        item.granted_skills,
        [
            GrantedSkill {
                name: "Purity of Fire".into(),
                level: Some(11),
            },
            GrantedSkill {
                name: "Made Up Skill".into(),
                level: None,
            },
        ]
    );
    let names: Vec<_> = item.properties.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Spirit"]);
    assert_eq!(item.modifiers.len(), 1);
    assert_eq!(item.modifiers[0].lines[0].text, "+30 to maximum Life");
}

/// The stack the Wealth update reads: essences, omens and overstacked stacks (current
/// above the usual maximum, thousands separator) all give their current count.
#[test]
fn stack_counts_for_wealth() {
    for (file, base, current) in [
        (
            "currency_greater_essence_resistance",
            "Greater Essence of Insulation",
            15,
        ),
        ("omen_liege", "Omen of the Liege", 22),
        ("currency_overstacked", "Orb of Transmutation", 1041),
        ("currency_stack", "Exalted Orb", 7),
    ] {
        let item = parse(&fixture(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(item.rarity, Rarity::Currency, "{file}");
        assert_eq!(item.base_type, base, "{file}");
        assert_eq!(item.stack_size.map(|s| s.current), Some(current), "{file}");
    }
}

/// Gear has no `Stack Size` line: nothing for Wealth to read.
#[test]
fn equipment_has_no_stack() {
    let item = parse(&fixture("rare_ring_simple")).unwrap();
    assert!(item.stack_size.is_none());
}

#[test]
fn simple_magic_base_is_the_longest_known_base_in_the_line() {
    let known = [
        "Gauze Wraps",
        "Runeforged Gauze Wraps",
        "Ruby",
        "Ruby Charm",
    ];
    let is_base = |b: &str| known.contains(&b);

    let mut gloves = parse(&fixture("magic_gloves_simple")).unwrap();
    assert!(item_parser::resolve_magic_base(&mut gloves, is_base));
    assert_eq!(gloves.base_type, "Gauze Wraps");
    assert_eq!(
        gloves.name.as_deref(),
        Some("Glinting Gauze Wraps of Skill")
    );

    let text = "Item Class: Gloves\nRarity: Magic\nGlinting Runeforged Gauze Wraps\n--------\nItem Level: 5\n--------\nAdds 2 to 3 Physical Damage to Attacks\n";
    let mut longer = parse(text).unwrap();
    assert!(item_parser::resolve_magic_base(&mut longer, is_base));
    assert_eq!(longer.base_type, "Runeforged Gauze Wraps");

    // Unknown base, or a base already split from advanced text: nothing changes.
    let text = "Item Class: Gloves\nRarity: Magic\nGlinting Made Up Wraps\n--------\nItem Level: 5\n--------\nAdds 2 to 3 Physical Damage to Attacks\n";
    let mut unknown = parse(text).unwrap();
    assert!(!item_parser::resolve_magic_base(&mut unknown, is_base));
    assert_eq!(unknown.base_type, "Glinting Made Up Wraps");
    assert_eq!(unknown.name, None);
    let mut advanced = parse(&fixture("magic_gloves_advanced")).unwrap();
    let before = advanced.clone();
    assert!(!item_parser::resolve_magic_base(&mut advanced, |_| true));
    assert_eq!(advanced, before);
    // Only magic items.
    let mut normal = parse(&fixture("normal_gloves")).unwrap();
    assert!(!item_parser::resolve_magic_base(&mut normal, is_base));
}

/// PoE 2 1.0 split shields into three item classes (patch notes: "Tower Shields, Crest
/// Shields, and Targes"). Synthetic captures: to confirm against real item text on launch
/// day (`docs/launch-day.md`).
#[test]
fn the_three_shield_classes_of_1_0() {
    for (file, class, base) in [
        (
            "rare_tower_shield_1_0",
            "Tower Shields",
            "Tawhoan Tower Shield",
        ),
        (
            "rare_crest_shield_1_0",
            "Crest Shields",
            "Sigil Crest Shield",
        ),
        ("rare_targe_1_0", "Targes", "Painted Targe"),
    ] {
        let item = parse(&fixture(file)).unwrap();
        assert_eq!(item.item_class.as_deref(), Some(class), "{file}");
        assert_eq!(item.rarity, Rarity::Rare, "{file}");
        assert_eq!(item.base_type, base, "{file}");
        assert!(!item.modifiers.is_empty(), "{file}");
    }
}
