//! The blocks exiled adds to a filter: the build's bases and item classes, price tiers
//! from poe2scout and, only when asked for, a conservative "hide useless".
//!
//! Every block is generated from data passed in (the build, the prices), carries a
//! `# exiled:` comment with its reason, and uses only the conditions and actions in
//! [`crate::CONDITIONS`] and [`crate::ACTIONS`]. No game rule, item name or price is baked into the code
//! except the PoE 2 item class names used to decide what the build does not wear.

use std::collections::BTreeSet;

use domain::{BuildProfile, SlotTarget};

use crate::classes::poe2_class;
use crate::known::Known;
use serde::{Deserialize, Serialize};

/// Prices of one league as poe2scout reports them, in its base unit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Prices {
    pub league: String,
    /// The base unit every price is in (e.g. "Exalted Orb").
    pub unit: String,
    /// Base units per Divine Orb.
    pub divine_price: Option<f64>,
    /// Currency and similar stackable items by name.
    pub currency: Vec<(String, f64)>,
    /// Uniques by name.
    pub uniques: Vec<(String, f64)>,
}

/// The price levels of the tiers, in the prices' base unit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Thresholds {
    /// From one Divine Orb: the top tier.
    pub top: f64,
    /// From 10 Exalted Orbs (a tenth of the top when the base unit is not Exalted Orb).
    pub mid: f64,
}

impl Prices {
    /// `None` without a usable Divine Orb price: the tiers are by value, never guessed.
    pub fn thresholds(&self) -> Option<Thresholds> {
        let top = self.divine_price.filter(|d| d.is_finite() && *d > 0.0)?;
        let mid = if self.unit == "Exalted Orb" {
            10.0_f64.min(top)
        } else {
            top / 10.0
        };
        Some(Thresholds { top, mid })
    }
}

/// What to generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Show and highlight the build's bases.
    pub highlight_bases: bool,
    /// Highlight rares of the item classes the build wears.
    pub highlight_classes: bool,
    /// Currency tiers and priced build uniques.
    pub price_tiers: bool,
    /// Hide Normal and Magic gear of classes the build does not wear (off by default).
    pub hide_useless: bool,
    /// Highlight only items at or above the lowest item level of the build's items.
    pub min_item_level: bool,
    /// Colour-blind-friendly colours for the exiled blocks.
    pub color_blind: bool,
    /// `hide_useless` applies from this area level (endgame starts at 65).
    pub hide_from_area_level: u32,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            highlight_bases: true,
            highlight_classes: true,
            price_tiers: true,
            hide_useless: false,
            min_item_level: false,
            color_blind: false,
            hide_from_area_level: 65,
        }
    }
}

impl Options {
    /// The options with every number inside its range.
    pub fn clamped(mut self) -> Self {
        self.hide_from_area_level = self.hide_from_area_level.clamp(1, 100);
        self
    }
}

/// Why a block exists (a code the UI translates; the English text is in the file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    BuildBases,
    BuildClasses,
    PriceTop,
    PriceMid,
    UniqueTop,
    UniqueMid,
    HideUseless,
}

impl Reason {
    fn english(self) -> &'static str {
        match self {
            Reason::BuildBases => "bases your build wears",
            Reason::BuildClasses => "rare items of the classes your build wears",
            Reason::PriceTop => "top-tier currency (from 1 Divine Orb)",
            Reason::PriceMid => "mid-tier currency (from 10 Exalted Orbs)",
            Reason::UniqueTop => "your build's unique bases worth a top-tier price",
            Reason::UniqueMid => "your build's unique bases worth a mid-tier price",
            Reason::HideUseless => "hide Normal and Magic gear of classes your build does not wear",
        }
    }
}

/// One generated block, as text and as a summary for the preview.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GeneratedBlock {
    pub reason: Reason,
    /// The block with its `# exiled:` comment, lines ending in `\n`.
    pub text: String,
    /// How many names (bases, classes) the block lists.
    pub entries: usize,
}

/// Why something was left out (a code the UI translates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningCode {
    /// A build-based block was asked for and no build is imported.
    NoBuild,
    /// Price tiers were asked for and there are no usable prices.
    NoPrices,
    /// Hide-useless was asked for and a weapon or armour slot has no known item class.
    UnknownClass,
    /// Hide-useless found nothing the build does not wear to hide.
    NothingToHide,
    /// Base types left out because no known base could be found in them (see
    /// [`Warning::names`]).
    DroppedBases,
    /// Item classes left out because they are not known classes.
    DroppedClasses,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub code: WarningCode,
    /// The slot, for [`WarningCode::UnknownClass`].
    pub detail: Option<String>,
    /// The names left out, for [`WarningCode::DroppedBases`] and
    /// [`WarningCode::DroppedClasses`].
    pub names: Vec<String>,
}

/// The result of [`generate`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Generated {
    pub blocks: Vec<GeneratedBlock>,
    pub warnings: Vec<Warning>,
    /// The item classes the build wears.
    pub build_classes: Vec<String>,
    /// The base types the build wears.
    pub build_bases: Vec<String>,
    pub thresholds: Option<Thresholds>,
}

impl Generated {
    /// All blocks as one text, a blank line between them.
    pub fn text(&self) -> String {
        self.blocks
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// PoE 2 1.0 split "Shields" into these three classes and has no "Shields" class any more
/// (the 1.0 client's `ItemClasses`, [`crate::classes`]). A build item of the old class (an
/// earlier capture) stands for all three.
pub const SHIELD_CLASSES_1_0: &[&str] = &["Tower Shields", "Crest Shields", "Targes"];

/// Whether a class name may be written to a filter: only a class of the 1.0 client
/// ([`crate::classes::POE2_ITEM_CLASSES`]); the game may refuse a whole filter over a class
/// it does not know.
fn writable_class(class: &str) -> bool {
    poe2_class(class).is_some()
}

/// Weapon and armour classes of the PoE 2 client: the only classes "hide useless" may
/// hide (never jewellery, flasks, charms, jewels, gems, currency or maps).
pub const EQUIPMENT_CLASSES: &[&str] = &[
    "Claws",
    "Daggers",
    "Wands",
    "One Hand Swords",
    "One Hand Axes",
    "One Hand Maces",
    "Sceptres",
    "Spears",
    "Flails",
    "Bows",
    "Staves",
    "Two Hand Swords",
    "Two Hand Axes",
    "Two Hand Maces",
    "Quarterstaves",
    "Crossbows",
    "Traps",
    "Quivers",
    "Foci",
    "Tower Shields",
    "Crest Shields",
    "Targes",
    "Gloves",
    "Boots",
    "Body Armours",
    "Helmets",
];

const NAMES_PER_BLOCK: usize = 80;
const MAX_NAME_LEN: usize = 80;

/// Generates the blocks, in the order they go in the filter: priced uniques, currency
/// tiers, the build's bases and classes, then (if asked for) the hide block.
pub fn generate(
    build: Option<&BuildProfile>,
    prices: Option<&Prices>,
    options: &Options,
    known: &Known,
) -> Generated {
    let options = options.clamped();
    let mut out = Generated::default();
    let palette = Palette::new(options.color_blind);
    let mut dropped = Dropped::default();

    let bases = build
        .map(|b| bases_of(b, known, &mut dropped))
        .unwrap_or_default();
    let mut classes = build
        .map(|b| classes_of(b, known, &mut dropped))
        .unwrap_or_default();
    // Only classes of the 1.0 client are ever written.
    classes.retain(|c| writable_class(c));
    out.build_bases = bases.clone();
    out.build_classes = classes.clone();

    let needs_build = options.highlight_bases || options.highlight_classes || options.hide_useless;
    if needs_build && build.is_none() {
        out.warn(WarningCode::NoBuild, None);
    }

    if options.price_tiers {
        match prices.and_then(|p| p.thresholds().map(|t| (p, t))) {
            Some((p, t)) => {
                out.thresholds = Some(t);
                price_blocks(&mut out, p, t, build, &palette, known, &mut dropped);
            }
            None => out.warn(WarningCode::NoPrices, None),
        }
    }

    let min_level = options
        .min_item_level
        .then(|| build.and_then(min_item_level))
        .flatten();
    if let Some(build) = build {
        if options.highlight_bases && !bases.is_empty() {
            let mut rules = vec![format!("BaseType == {}", quoted(&bases))];
            rules.extend(min_level.map(|l| format!("ItemLevel >= {l}")));
            rules.extend(palette.build_style(40));
            out.push(Reason::BuildBases, "Show", rules, bases.len());
        }
        if options.highlight_classes && !classes.is_empty() {
            let mut rules = vec![
                format!("Class == {}", quoted(&classes)),
                "Rarity Rare".to_string(),
            ];
            rules.extend(min_level.map(|l| format!("ItemLevel >= {l}")));
            rules.push(format!("SetBorderColor {}", palette.build));
            rules.push(format!("MinimapIcon 2 {} Kite", palette.build_name));
            out.push(Reason::BuildClasses, "Show", rules, classes.len());
        }
        if options.hide_useless && dropped.classes.is_empty() {
            hide_block(&mut out, build, &classes, options.hide_from_area_level);
        }
    }
    dropped.report(&mut out);
    out
}

/// Names left out because they are not in the known lists, reported once each.
#[derive(Default)]
struct Dropped {
    bases: BTreeSet<String>,
    classes: BTreeSet<String>,
}

impl Dropped {
    fn report(self, out: &mut Generated) {
        for (code, names) in [
            (WarningCode::DroppedBases, self.bases),
            (WarningCode::DroppedClasses, self.classes),
        ] {
            if !names.is_empty() {
                out.warnings.push(Warning {
                    code,
                    detail: None,
                    names: names.into_iter().collect(),
                });
            }
        }
    }
}

impl Generated {
    fn warn(&mut self, code: WarningCode, detail: Option<String>) {
        self.warnings.push(Warning {
            code,
            detail,
            names: Vec::new(),
        });
    }

    fn push(&mut self, reason: Reason, kind: &str, rules: Vec<String>, entries: usize) {
        self.blocks.push(GeneratedBlock {
            reason,
            text: render(reason, kind, &rules),
            entries,
        });
    }
}

fn render(reason: Reason, kind: &str, rules: &[String]) -> String {
    let mut text = format!("# exiled: {}\n{kind}\n", reason.english());
    for r in rules {
        text.push_str("  ");
        text.push_str(r);
        text.push('\n');
    }
    text
}

fn price_blocks(
    out: &mut Generated,
    prices: &Prices,
    t: Thresholds,
    build: Option<&BuildProfile>,
    palette: &Palette,
    known: &Known,
    dropped: &mut Dropped,
) {
    // Priced uniques first: a unique base the build wears and that is worth money beats
    // the plain highlight of the same base.
    if let Some(build) = build {
        let mut top = BTreeSet::new();
        let mut mid = BTreeSet::new();
        for slot in build.slots.iter().filter(|s| is_unique(s)) {
            let (Some(name), Some(base)) = (
                slot.unique_name.as_deref(),
                safe_base(slot, known).map(str::to_string),
            ) else {
                continue;
            };
            let Some(price) = prices
                .uniques
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, p)| *p)
            else {
                continue;
            };
            if price >= t.top {
                top.insert(base);
            } else if price >= t.mid {
                mid.insert(base);
            }
        }
        for (set, reason, style) in [
            (top, Reason::UniqueTop, palette.top_style()),
            (mid, Reason::UniqueMid, palette.mid_style()),
        ] {
            let names: Vec<String> = set.into_iter().collect();
            if !names.is_empty() {
                let mut rules = vec![
                    "Rarity Unique".to_string(),
                    format!("BaseType == {}", quoted(&names)),
                ];
                rules.extend(style);
                out.push(reason, "Show", rules, names.len());
            }
        }
    }

    let mut priced: Vec<(&str, f64)> = prices
        .currency
        .iter()
        .filter(|(n, p)| p.is_finite() && *p >= t.mid && safe(n).is_some())
        .filter(|(n, _)| {
            let ok = known.is_base(n);
            if !ok {
                dropped.bases.insert(n.clone());
            }
            ok
        })
        .map(|(n, p)| (n.as_str(), *p))
        .collect();
    priced.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    priced.dedup_by(|a, b| a.0 == b.0);
    for (reason, is_top, style) in [
        (Reason::PriceTop, true, palette.top_style()),
        (Reason::PriceMid, false, palette.mid_style()),
    ] {
        let names: Vec<String> = priced
            .iter()
            .filter(|(_, p)| (*p >= t.top) == is_top)
            .map(|(n, _)| (*n).to_string())
            .collect();
        for chunk in names.chunks(NAMES_PER_BLOCK) {
            let mut rules = vec![format!("BaseType == {}", quoted(chunk))];
            rules.extend(style.iter().cloned());
            out.push(reason, "Show", rules, chunk.len());
        }
    }
}

fn hide_block(out: &mut Generated, build: &BuildProfile, classes: &[String], from_area: u32) {
    // What the build wears: the item classes it names, and for a gear slot without one (PoB
    // items carry none) every class its base type can have (`item_classes_for_base`).
    let mut worn: Vec<String> = classes.to_vec();
    for slot in build
        .slots
        .iter()
        .filter(|s| s.item_class.is_none() && wears_gear(s))
    {
        let guessed = slot
            .base_type
            .as_deref()
            .map(domain::slot::item_classes_for_base)
            .unwrap_or_default();
        if guessed.is_empty() {
            out.warn(WarningCode::UnknownClass, slot.slots.first().cloned());
            return;
        }
        worn.extend(guessed.iter().map(|c| (*c).to_string()));
    }
    let hidden: Vec<String> = EQUIPMENT_CLASSES
        .iter()
        .copied()
        .filter(|c| writable_class(c))
        .filter(|c| {
            // A shield of any of 1.0's three classes keeps them all (one off-hand slot).
            let shield = domain::slot::is_shield_class(c);
            !worn
                .iter()
                .any(|k| k.eq_ignore_ascii_case(c) || (shield && domain::slot::is_shield_class(k)))
        })
        .map(str::to_string)
        .collect();
    if hidden.is_empty() {
        out.warn(WarningCode::NothingToHide, None);
        return;
    }
    let rules = vec![
        "Rarity Normal Magic".to_string(),
        format!("Class == {}", quoted(&hidden)),
        format!("AreaLevel >= {from_area}"),
    ];
    out.push(Reason::HideUseless, "Hide", rules, hidden.len());
}

/// A weapon or armour slot (the ones whose class decides what the build wears).
fn wears_gear(slot: &SlotTarget) -> bool {
    !slot.slots.iter().all(|s| {
        ["Ring", "Amulet", "Belt", "Flask", "Charm", "Jewel"]
            .iter()
            .any(|p| s.starts_with(p))
    })
}

fn is_unique(slot: &SlotTarget) -> bool {
    slot.rarity
        .as_deref()
        .is_some_and(|r| r.eq_ignore_ascii_case("unique"))
}

/// The slot's base type as the game names it: the slot's name line may be a magic item's
/// (`Bright Thawing Charm of the Surgeon`), so the real base is found in the known list.
fn safe_base<'k>(slot: &SlotTarget, known: &'k Known) -> Option<&'k str> {
    let base = known.resolve_base(slot.base_type.as_deref()?)?;
    safe(base).map(|_| base)
}

fn bases_of(build: &BuildProfile, known: &Known, dropped: &mut Dropped) -> Vec<String> {
    let mut set = BTreeSet::new();
    for slot in &build.slots {
        match safe_base(slot, known) {
            Some(base) => {
                set.insert(base.to_string());
            }
            None => {
                if let Some(name) = slot
                    .base_type
                    .as_deref()
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                {
                    dropped.bases.insert(name.to_string());
                }
            }
        }
    }
    set.into_iter().collect()
}

fn classes_of(build: &BuildProfile, known: &Known, dropped: &mut Dropped) -> Vec<String> {
    let mut set = BTreeSet::new();
    for class in build.slots.iter().filter_map(|s| s.item_class.as_deref()) {
        // Pre-1.0 "Shields": the three classes 1.0 split it into.
        if class.trim().eq_ignore_ascii_case("Shields") {
            set.extend(SHIELD_CLASSES_1_0.iter().map(|c| (*c).to_string()));
            continue;
        }
        match known.resolve_class(class).and_then(poe2_class) {
            Some(c) => {
                set.insert(c.to_string());
            }
            None if !class.trim().is_empty() => {
                dropped.classes.insert(class.trim().to_string());
            }
            None => {}
        }
    }
    set.into_iter().collect()
}

fn min_item_level(build: &BuildProfile) -> Option<u32> {
    build
        .slots
        .iter()
        .filter_map(|s| s.item_level)
        .filter(|l| (1..=100).contains(l))
        .min()
}

/// A name fit to sit between double quotes: no quote, line break or `#`, not empty, not
/// long. Anything else is left out rather than written into a rule.
fn safe(name: &str) -> Option<String> {
    let name = name.trim();
    let ok = !name.is_empty()
        && name.chars().count() <= MAX_NAME_LEN
        && !name.chars().any(|c| c == '"' || c == '#' || c.is_control());
    ok.then(|| name.to_string())
}

fn quoted(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Colours and icons of the exiled blocks, as `R G B` triples (and `A` for backgrounds).
struct Palette {
    build: &'static str,
    build_name: &'static str,
    build_bg: &'static str,
    top: &'static str,
    top_name: &'static str,
    mid: &'static str,
    mid_name: &'static str,
}

impl Palette {
    fn new(color_blind: bool) -> Self {
        if color_blind {
            // Okabe-Ito: sky blue, orange, yellow.
            Palette {
                build: "86 180 233",
                build_name: "Cyan",
                build_bg: "0 40 70 235",
                top: "230 159 0",
                top_name: "Orange",
                mid: "240 228 66",
                mid_name: "Yellow",
            }
        } else {
            Palette {
                build: "0 220 255",
                build_name: "Cyan",
                build_bg: "0 50 80 235",
                top: "255 60 60",
                top_name: "Red",
                mid: "255 210 0",
                mid_name: "Yellow",
            }
        }
    }

    fn build_style(&self, font: u32) -> Vec<String> {
        vec![
            format!("SetFontSize {font}"),
            "SetTextColor 255 255 255 255".to_string(),
            format!("SetBorderColor {}", self.build),
            format!("SetBackgroundColor {}", self.build_bg),
            format!("PlayEffect {}", self.build_name),
            format!("MinimapIcon 1 {} Kite", self.build_name),
        ]
    }

    fn top_style(&self) -> Vec<String> {
        vec![
            "SetFontSize 45".to_string(),
            "SetTextColor 255 255 255 255".to_string(),
            format!("SetBorderColor {}", self.top),
            format!("SetBackgroundColor {} 235", self.top_dark()),
            format!("PlayEffect {}", self.top_name),
            format!("MinimapIcon 0 {} Star", self.top_name),
        ]
    }

    fn mid_style(&self) -> Vec<String> {
        vec![
            "SetFontSize 40".to_string(),
            format!("SetTextColor {} 255", self.mid),
            format!("SetBorderColor {}", self.mid),
            "SetBackgroundColor 30 30 30 235".to_string(),
            format!("MinimapIcon 1 {} Circle", self.mid_name),
        ]
    }

    fn top_dark(&self) -> &'static str {
        if self.top == "230 159 0" {
            "90 55 0"
        } else {
            "110 0 0"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::POE2_ITEM_CLASSES;
    use crate::{Document, validate};

    fn known() -> Known {
        let mut bases: Vec<String> = [
            "Dualstring Bow",
            "Broadhead Quiver",
            "Hunter Hood",
            "Gold Ring",
            "Thawing Charm",
            "Ultimate Life Flask",
            "Gargantuan Mana Flask",
            "Plate Vest",
            "Some Base",
            "Stout Mace",
            "Divine Orb",
            "Mirror of Kalandra",
            "Chaos Orb",
            "Transmutation Shard",
        ]
        .map(String::from)
        .into();
        bases.extend((0..200).map(|i| format!("Currency {i:03}")));
        Known::new(bases, [])
    }

    fn slot(name: &str, class: &str, base: &str, rarity: &str, unique: Option<&str>) -> SlotTarget {
        SlotTarget {
            slots: vec![name.to_string()],
            name: unique.unwrap_or(base).to_string(),
            item_class: Some(class.to_string()),
            base_type: Some(base.to_string()),
            rarity: Some(rarity.to_string()),
            unique_name: unique.map(str::to_string),
            stats: Vec::new(),
            item_level: Some(80),
            corrupted: false,
            effects: Vec::new(),
        }
    }

    fn build() -> BuildProfile {
        BuildProfile {
            class_name: Some("Ranger".into()),
            slots: vec![
                slot("Weapon 1", "Bows", "Dualstring Bow", "Rare", None),
                slot("Offhand", "Quivers", "Broadhead Quiver", "Rare", None),
                slot(
                    "Helmet",
                    "Helmets",
                    "Hunter Hood",
                    "Unique",
                    Some("Fake Hood"),
                ),
                slot("Ring 1", "Rings", "Gold Ring", "Rare", None),
            ],
            ..BuildProfile::default()
        }
    }

    fn prices() -> Prices {
        Prices {
            league: "Test".into(),
            unit: "Exalted Orb".into(),
            divine_price: Some(100.0),
            currency: vec![
                ("Divine Orb".into(), 100.0),
                ("Mirror of Kalandra".into(), 90_000.0),
                ("Chaos Orb".into(), 12.0),
                ("Transmutation Shard".into(), 0.1),
                ("Bad \"Name\"".into(), 500.0),
            ],
            uniques: vec![("Fake Hood".into(), 40.0)],
        }
    }

    #[test]
    fn generates_every_kind_of_block() {
        let g = generate(
            Some(&build()),
            Some(&prices()),
            &Options::default(),
            &known(),
        );
        let reasons: Vec<_> = g.blocks.iter().map(|b| b.reason).collect();
        assert_eq!(
            reasons,
            [
                Reason::UniqueMid,
                Reason::PriceTop,
                Reason::PriceMid,
                Reason::BuildBases,
                Reason::BuildClasses
            ]
        );
        assert!(g.warnings.is_empty());
        let text = g.text();
        assert!(text.contains("BaseType == \"Mirror of Kalandra\" \"Divine Orb\""));
        assert!(text.contains("BaseType == \"Chaos Orb\""));
        assert!(!text.contains("Transmutation Shard"), "below the mid tier");
        assert!(!text.contains("Bad"), "names with quotes are left out");
        assert!(text.contains("BaseType == \"Hunter Hood\""));
        assert!(text.contains("Class == \"Bows\" \"Helmets\" \"Quivers\" \"Rings\""));
        assert_eq!(g.thresholds.unwrap().mid, 10.0);
    }

    #[test]
    fn price_tiers_survive_when_the_league_bases_have_no_currency() {
        // The real league data's `bases` are gear bases only (no "Divine Orb").
        let gear_only = Known::new(["Dualstring Bow".to_string()], []);
        let without = generate(None, Some(&prices()), &Options::default(), &gear_only);
        assert!(!without.text().contains("Divine Orb"));
        let currency = prices().currency.into_iter().map(|(n, _)| n);
        let with = generate(
            None,
            Some(&prices()),
            &Options::default(),
            &gear_only.with_currency(currency),
        );
        let text = with.text();
        assert!(
            text.contains("BaseType == \"Mirror of Kalandra\" \"Divine Orb\""),
            "{text}"
        );
        assert!(text.contains("BaseType == \"Chaos Orb\""));
    }

    #[test]
    fn output_parses_and_passes_the_allow_list() {
        let g = generate(
            Some(&build()),
            Some(&prices()),
            &Options {
                hide_useless: true,
                ..Options::default()
            },
            &known(),
        );
        let doc = Document::parse(&g.text()).unwrap();
        assert_eq!(doc.blocks().count(), g.blocks.len());
        assert_eq!(doc.to_text(), g.text());
        assert!(validate(&doc).is_empty(), "{:?}", validate(&doc));
    }

    #[test]
    fn hide_useless_is_off_by_default_and_conservative() {
        let off = generate(Some(&build()), None, &Options::default(), &known());
        assert!(off.blocks.iter().all(|b| b.reason != Reason::HideUseless));

        let g = generate(
            Some(&build()),
            None,
            &Options {
                hide_useless: true,
                price_tiers: false,
                ..Options::default()
            },
            &known(),
        );
        let hide = g.blocks.last().unwrap();
        assert_eq!(hide.reason, Reason::HideUseless);
        assert!(
            hide.text
                .starts_with("# exiled: hide Normal and Magic gear")
        );
        assert!(hide.text.contains("\nHide\n"));
        assert!(hide.text.contains("Rarity Normal Magic"));
        assert!(hide.text.contains("AreaLevel >= 65"));
        let class_line = hide
            .text
            .lines()
            .find(|l| l.trim_start().starts_with("Class"))
            .unwrap();
        // What the build wears stays out; nothing but gear classes goes in.
        for worn in ["\"Bows\"", "\"Quivers\"", "\"Helmets\""] {
            assert!(!class_line.contains(worn), "{worn}");
        }
        // 1.0's three shield classes, never the pre-1.0 "Shields" (unknown to the game).
        for name in SHIELD_CLASSES_1_0 {
            assert!(class_line.contains(&format!("\"{name}\"")), "{name}");
        }
        assert!(!hide.text.contains("\"Shields\""));
        for never in [
            "Currency",
            "Gems",
            "Maps",
            "Waystones",
            "Rings",
            "Amulets",
            "Jewels",
        ] {
            assert!(!hide.text.contains(never), "{never}");
        }
        assert!(!hide.text.contains("Rare") && !hide.text.contains("Unique"));
    }

    #[test]
    fn hide_useless_refuses_when_a_gear_class_is_unknown() {
        let mut b = build();
        b.slots[0].item_class = None;
        b.slots[0].base_type = Some("Mystery Thing".into());
        let g = generate(
            Some(&b),
            None,
            &Options {
                hide_useless: true,
                price_tiers: false,
                ..Options::default()
            },
            &known(),
        );
        assert!(g.blocks.iter().all(|x| x.reason != Reason::HideUseless));
        assert!(g.warnings.contains(&Warning {
            code: WarningCode::UnknownClass,
            detail: Some("Weapon 1".into()),
            names: Vec::new(),
        }));
        // A ring without a class does not matter.
        let mut b = build();
        b.slots[3].item_class = None;
        let g = generate(
            Some(&b),
            None,
            &Options {
                hide_useless: true,
                ..Options::default()
            },
            &known(),
        );
        assert!(g.blocks.iter().any(|x| x.reason == Reason::HideUseless));
    }

    #[test]
    fn a_pob_weapon_without_a_class_is_read_from_its_base() {
        let mut b = build();
        b.slots[0].item_class = None; // "Dualstring Bow"
        let g = generate(
            Some(&b),
            None,
            &Options {
                hide_useless: true,
                price_tiers: false,
                ..Options::default()
            },
            &known(),
        );
        let hide = g
            .blocks
            .iter()
            .find(|x| x.reason == Reason::HideUseless)
            .expect("hide block");
        let class_line = hide
            .text
            .lines()
            .find(|l| l.trim_start().starts_with("Class"))
            .unwrap();
        assert!(!class_line.contains("\"Bows\""));
        // An ambiguous base keeps every class it could be.
        b.slots[0].base_type = Some("Stout Mace".into());
        let g = generate(
            Some(&b),
            None,
            &Options {
                hide_useless: true,
                price_tiers: false,
                ..Options::default()
            },
            &known(),
        );
        let text = g.text();
        assert!(!text.contains("One Hand Maces") && !text.contains("Two Hand Maces"));
    }

    /// Every `Class ==` value of a generated filter.
    fn written_classes(g: &Generated) -> Vec<String> {
        g.text()
            .lines()
            .filter(|l| l.trim_start().starts_with("Class"))
            .flat_map(|l| {
                l.split('"')
                    .skip(1)
                    .step_by(2)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The game may refuse a filter over an unknown class: every class written is one of
    /// the 1.0 client's, whatever the build wears (pre-1.0 "Shields", the three new shield
    /// classes, a PoB base with no class line, a class 1.0 does not have).
    #[test]
    fn every_written_class_is_a_1_0_class() {
        for c in EQUIPMENT_CLASSES.iter().chain(crate::BUILTIN_CLASSES) {
            assert!(POE2_ITEM_CLASSES.contains(c), "{c} is not a 1.0 class");
        }
        let wears: [&[(&str, &str, &str)]; 4] = [
            &[
                ("Weapon 2", "Shields", "Some Shield"),
                ("Weapon 1", "Bows", "Dualstring Bow"),
            ],
            &[
                ("Weapon 2", "Targes", "Painted Targe"),
                ("Weapon 2 Swap", "Tower Shields", "Tawhoan Tower Shield"),
            ],
            &[
                ("Weapon 2", "Crest Shields", "Blazon Crest Shield"),
                ("Helmet", "Helmets", "Some Helm"),
            ],
            &[
                ("Weapon 1", "Wombats", "Some Wombat"),
                ("Weapon 2", "Foci", "Some Focus"),
            ],
        ];
        for slots in wears {
            let mut b = build();
            b.slots = slots
                .iter()
                .map(|(s, c, base)| slot(s, c, base, "Rare", None))
                .collect();
            for hide_useless in [false, true] {
                let g = generate(
                    Some(&b),
                    None,
                    &Options {
                        hide_useless,
                        highlight_classes: true,
                        price_tiers: false,
                        ..Options::default()
                    },
                    &known(),
                );
                let written = written_classes(&g);
                for c in &written {
                    assert!(
                        POE2_ITEM_CLASSES.contains(&c.as_str()),
                        "{c} in:\n{}",
                        g.text()
                    );
                }
                assert!(!written.iter().any(|c| c == "Shields"));
            }
        }
    }

    /// A build item of the pre-1.0 "Shields" class highlights the three 1.0 shield classes.
    #[test]
    fn a_pre_1_0_shield_highlights_the_three_shield_classes() {
        let mut b = build();
        b.slots = vec![slot("Weapon 2", "Shields", "Some Shield", "Rare", None)];
        let g = generate(
            Some(&b),
            None,
            &Options {
                highlight_classes: true,
                price_tiers: false,
                ..Options::default()
            },
            &known(),
        );
        let written = written_classes(&g);
        for c in SHIELD_CLASSES_1_0 {
            assert!(written.iter().any(|w| w == c), "{c}: {written:?}");
        }
    }

    #[test]
    fn the_hide_block_never_lists_a_class_outside_the_equipment_list() {
        for classes in [vec!["Bows"], vec![], vec!["Wands", "Staves", "Targes"]] {
            let mut b = build();
            b.slots = classes
                .iter()
                .map(|c| slot("Weapon 1", c, "Some Base", "Rare", None))
                .collect();
            let g = generate(
                Some(&b),
                None,
                &Options {
                    hide_useless: true,
                    price_tiers: false,
                    ..Options::default()
                },
                &known(),
            );
            for block in g.blocks.iter().filter(|x| x.reason == Reason::HideUseless) {
                let line = block
                    .text
                    .lines()
                    .find(|l| l.trim_start().starts_with("Class"))
                    .unwrap();
                for name in line.split('"').skip(1).step_by(2) {
                    assert!(EQUIPMENT_CLASSES.contains(&name), "{name}");
                }
            }
        }
    }

    #[test]
    fn nothing_to_hide_when_the_build_wears_every_class() {
        let mut b = build();
        b.slots = EQUIPMENT_CLASSES
            .iter()
            .map(|c| slot("Weapon 1", c, "Some Base", "Rare", None))
            .collect();
        let g = generate(
            Some(&b),
            None,
            &Options {
                hide_useless: true,
                ..Options::default()
            },
            &known(),
        );
        assert!(
            g.warnings
                .iter()
                .any(|w| w.code == WarningCode::NothingToHide)
        );
    }

    #[test]
    fn without_a_build_or_prices_it_says_so() {
        let g = generate(None, None, &Options::default(), &known());
        assert!(g.blocks.is_empty());
        let codes: Vec<_> = g.warnings.iter().map(|w| w.code).collect();
        assert_eq!(codes, [WarningCode::NoBuild, WarningCode::NoPrices]);

        // Prices alone still give the currency tiers.
        let g = generate(None, Some(&prices()), &Options::default(), &known());
        assert!(g.blocks.iter().any(|b| b.reason == Reason::PriceTop));
    }

    #[test]
    fn tiers_need_a_divine_price() {
        let mut p = prices();
        p.divine_price = None;
        let g = generate(
            None,
            Some(&p),
            &Options {
                highlight_bases: false,
                highlight_classes: false,
                ..Options::default()
            },
            &known(),
        );
        assert!(g.blocks.is_empty());
        assert_eq!(g.warnings[0].code, WarningCode::NoPrices);
        // Another base unit: the mid tier is a tenth of the top.
        p.unit = "Divine Orb".into();
        p.divine_price = Some(1.0);
        assert_eq!(p.thresholds().unwrap().mid, 0.1);
    }

    #[test]
    fn item_level_gate_uses_the_lowest_item_level() {
        let mut b = build();
        b.slots[1].item_level = Some(65);
        let g = generate(
            Some(&b),
            None,
            &Options {
                min_item_level: true,
                ..Options::default()
            },
            &known(),
        );
        assert!(g.text().contains("ItemLevel >= 65"));
        let g = generate(Some(&b), None, &Options::default(), &known());
        assert!(!g.text().contains("ItemLevel"));
    }

    #[test]
    fn long_lists_are_split_and_colour_blind_palette_differs() {
        let mut p = prices();
        p.currency = (0..200)
            .map(|i| (format!("Currency {i:03}"), 1000.0 + f64::from(i)))
            .collect();
        let g = generate(None, Some(&p), &Options::default(), &known());
        let top: Vec<_> = g
            .blocks
            .iter()
            .filter(|b| b.reason == Reason::PriceTop)
            .collect();
        assert_eq!(
            top.iter().map(|b| b.entries).collect::<Vec<_>>(),
            [80, 80, 40]
        );
        let cb = generate(
            None,
            Some(&p),
            &Options {
                color_blind: true,
                ..Options::default()
            },
            &known(),
        );
        assert_ne!(g.text(), cb.text());
        assert!(cb.text().contains("230 159 0"));
    }

    #[test]
    fn options_are_clamped() {
        let o = Options {
            hide_from_area_level: 9999,
            ..Options::default()
        }
        .clamped();
        assert_eq!(o.hide_from_area_level, 100);
    }

    fn text_of(build: &BuildProfile, prices: Option<&Prices>) -> Generated {
        generate(Some(build), prices, &Options::default(), &known())
    }

    #[test]
    fn a_magic_name_line_becomes_its_real_base() {
        let mut b = build();
        b.slots = vec![
            slot(
                "Charm 1",
                "Charms",
                "Bright Thawing Charm of the Surgeon",
                "Magic",
                None,
            ),
            slot(
                "Flask 1",
                "Life Flasks",
                "Bubbling Ultimate Life Flask of the Bottomless",
                "Magic",
                None,
            ),
            slot(
                "Flask 2",
                "Mana Flasks",
                "Gargantuan Mana Flask",
                "Normal",
                None,
            ),
        ];
        let g = text_of(&b, None);
        let text = g.text();
        assert!(text.contains(
            "BaseType == \"Gargantuan Mana Flask\" \"Thawing Charm\" \"Ultimate Life Flask\""
        ));
        assert!(
            !text.contains("Bright")
                && !text.contains("Bubbling")
                && !text.contains("Surgeon")
                && !text.contains("Bottomless")
        );
        assert!(g.warnings.iter().all(|w| w.code == WarningCode::NoPrices));
    }

    #[test]
    fn rare_gear_and_pob_shapes_resolve_too() {
        let mut b = build();
        // Rare: the item's own name is the first line, the base the second; PoB gives the
        // base alone, with no item class (the class falls back from the slot).
        b.slots = vec![
            slot("Body Armour", "Body Armours", "Plate Vest", "Rare", None),
            slot("Ring 1", "Rings", "Gold Ring", "Magic", None),
        ];
        b.slots[0].name = "Doom Carapace".into();
        b.slots[1].base_type = Some("Sapphire Gold Ring of the Whale".into());
        b.slots[1].item_class = None;
        let text = text_of(&b, None).text();
        assert!(text.contains("BaseType == \"Gold Ring\" \"Plate Vest\""));
        assert!(!text.contains("Doom Carapace") && !text.contains("Whale"));
    }

    #[test]
    fn unresolvable_bases_are_dropped_and_reported() {
        let mut b = build();
        b.slots = vec![
            slot(
                "Charm 1",
                "Charms",
                "Springing Charm of Nothing",
                "Magic",
                None,
            ),
            slot("Ring 1", "Rings", "Gold Ring", "Rare", None),
        ];
        let g = text_of(&b, None);
        let text = g.text();
        assert!(text.contains("BaseType == \"Gold Ring\"\n"));
        assert!(!text.contains("Springing"));
        let w = g
            .warnings
            .iter()
            .find(|w| w.code == WarningCode::DroppedBases)
            .expect("reported");
        assert_eq!(w.names, ["Springing Charm of Nothing"]);
    }

    #[test]
    fn unknown_classes_are_dropped_reported_and_never_hide_gear() {
        let mut b = build();
        b.slots[0].item_class = Some("Wombats".into());
        let g = generate(
            Some(&b),
            None,
            &Options {
                hide_useless: true,
                price_tiers: false,
                ..Options::default()
            },
            &known(),
        );
        assert!(!g.text().contains("Wombats"));
        assert!(g.blocks.iter().all(|x| x.reason != Reason::HideUseless));
        let w = g
            .warnings
            .iter()
            .find(|w| w.code == WarningCode::DroppedClasses)
            .expect("reported");
        assert_eq!(w.names, ["Wombats"]);
    }

    #[test]
    fn a_unique_is_filtered_by_its_base_never_its_name() {
        let g = text_of(&build(), Some(&prices()));
        let text = g.text();
        assert!(text.contains("Rarity Unique\n  BaseType == \"Hunter Hood\""));
        assert!(!text.contains("Fake Hood"));
        // A unique whose base cannot be resolved is dropped, not written under its name.
        let mut b = build();
        b.slots[2].base_type = Some("Fake Hood".into());
        let g = text_of(&b, Some(&prices()));
        assert!(!g.text().contains("Fake Hood"));
        assert!(g.blocks.iter().all(|x| x.reason != Reason::UniqueMid));
    }

    #[test]
    fn priced_names_the_game_does_not_know_are_dropped() {
        let mut p = prices();
        p.currency.push(("Brand New Orb".into(), 5_000.0));
        let g = text_of(&build(), Some(&p));
        assert!(!g.text().contains("Brand New Orb"));
        let w = g
            .warnings
            .iter()
            .find(|w| w.code == WarningCode::DroppedBases)
            .unwrap();
        assert_eq!(w.names, ["Brand New Orb"]);
    }

    #[test]
    fn everything_generated_passes_the_text_guard() {
        let mut b = build();
        b.slots.push(slot(
            "Charm 1",
            "Charms",
            "Bright Thawing Charm of the Surgeon",
            "Magic",
            None,
        ));
        let g = generate(
            Some(&b),
            Some(&prices()),
            &Options {
                hide_useless: true,
                ..Options::default()
            },
            &known(),
        );
        assert_eq!(crate::check_text(&g.text(), &known()), []);
    }
}
