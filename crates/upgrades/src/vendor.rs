//! The vendor helper: the search string the player pastes in the game's vendor search box,
//! and the "for your build" verdict on a checked vendor item.
//!
//! ## The game's search syntax (Path of Exile 2 stash and vendor search)
//!
//! What the string relies on, kept conservative (sources and confidence in
//! `docs/research/vendor-search.md`):
//!
//! - The text is matched case-insensitively against the item's text (name, base, the
//!   `Item Class:`, `Rarity:` and `Item Level:` lines, mod lines).
//! - A double-quoted group is one regular expression; inside it `|` means "or".
//! - Groups separated by a space must all match ("and").
//! - The whole box takes at most [`SEARCH_LIMIT`] characters.
//! - The `Item Class:` line is part of the text (`Item Class: Crossbows`), so `class: crossbow`
//!   matches that class only (never `bows` or `wands`): the "Upgrades" preset adds one such
//!   filter group, ANDed with the alternatives, so only the build's item classes light up.
//!
//! So a preset is one quoted group with the alternatives (`"movement speed|to fire.*resi"`)
//! followed by quoted filters every item must match (`"m level: (8[2-9]|9\d)"`). Terms
//! enter by priority while the string stays within the limit; the rest are reported as
//! left out, never cut in the middle.
//!
//! Pure: the build profile, the planner's item levels (as [`CraftBase`]s) and the checked
//! item come in; no I/O, no clipboard, nothing sent to the game.

use std::collections::BTreeMap;

use domain::{
    BuildProfile, BuildVerdict, CraftBase, CraftTarget, SlotTarget, TermRole, TermStatus, Text,
    VendorPreset, VendorSearch, VendorTerm, VerdictKind, slot,
};
use item_parser::{Item, Rarity};

use crate::compare::{compare, slots_for};
use crate::stats::{
    CHAOS, COLD, DEX, ENERGY_SHIELD, FIRE, INT, LIFE, LIGHTNING, MANA, STR, Wants, item_stats, keys,
};

/// Characters the game's search box accepts.
pub const SEARCH_LIMIT: usize = 250;

/// Longest text a generic stat term keeps (cut at a word boundary): a shorter substring
/// of a mod line still matches it and leaves room for more terms.
const MAX_STAT_PATTERN: usize = 30;

/// Priorities: movement speed first (boots are the classic vendor buy), then the
/// resistances the build needs, life, other defences, attributes, the slots' other mods
/// and last the base types.
const MOVEMENT_PRIORITY: f64 = 20.0;
const RESISTANCE_PRIORITY: f64 = 5.0;
const ELEMENTAL_PRIORITY: f64 = 4.0;
const LIFE_PRIORITY: f64 = 4.5;
const DEFENCE_PRIORITY: f64 = 2.5;
const ATTRIBUTE_PRIORITY: f64 = 1.5;
const STAT_PRIORITY: f64 = 1.0;
const BASE_PRIORITY: f64 = 0.5;
/// Filters (rarity, item level) always come before the alternatives.
const FILTER_PRIORITY: f64 = 100.0;
/// Each extra slot that wants a stat adds this fraction of its priority.
const EXTRA_SLOT_BONUS: f64 = 0.25;

/// The search for `preset`: every term the build gives, the player's `off` terms (by id)
/// left out, the rest by priority within `limit` characters ([`SEARCH_LIMIT`] in the game).
/// `bases` are the build's crafting bases with the planner's item levels
/// ([`crafting_bases`]); only the crafting preset reads them.
pub fn vendor_search(
    profile: Option<&BuildProfile>,
    preset: VendorPreset,
    bases: &[CraftBase],
    off: &[String],
    limit: usize,
) -> VendorSearch {
    let mut notes = Vec::new();
    let terms = match (profile, preset) {
        (None, _) => {
            notes.push(note("vendor_no_build", &[]));
            Vec::new()
        }
        (Some(profile), VendorPreset::Upgrades) => {
            let terms = upgrade_terms(profile, &mut notes);
            if terms.is_empty() {
                notes.push(note("vendor_no_stats", &[]));
            }
            terms
        }
        (Some(_), VendorPreset::CraftingBases) => {
            let terms = crafting_terms(bases, &mut notes);
            if terms.is_empty() {
                notes.push(note("vendor_no_bases", &[]));
            }
            terms
        }
    };
    assemble(preset, terms, off, limit, notes)
}

/// The build's crafting bases: one per non-unique slot with a base type, with the lowest
/// item level that rolls the wanted tiers as `min_item_level` says (the crafting planner's
/// `map_target`; `None` when it can't tell).
pub fn crafting_bases(
    profile: &BuildProfile,
    min_item_level: impl Fn(&CraftTarget) -> Option<u32>,
) -> Vec<CraftBase> {
    profile
        .slots
        .iter()
        .filter_map(|t| {
            let slot = t.slot()?.to_string();
            let base_type = t.base_type.clone().filter(|b| !b.trim().is_empty())?;
            let target = CraftTarget::from_slot(t)?;
            let min = if target.stats.is_empty() {
                None
            } else {
                min_item_level(&target)
            };
            Some(CraftBase {
                slot,
                base_type,
                item_class: t.item_class.clone(),
                min_item_level: min,
            })
        })
        .collect()
}

/// A term being collected (slots merged).
struct Draft {
    label: String,
    pattern: String,
    role: TermRole,
    priority: f64,
    slots: Vec<String>,
}

#[derive(Default)]
struct Drafts(BTreeMap<String, Draft>);

impl Drafts {
    fn add(&mut self, id: String, draft: Draft) {
        match self.0.get_mut(&id) {
            Some(d) => {
                for s in draft.slots {
                    if !d.slots.contains(&s) {
                        d.slots.push(s);
                    }
                }
                d.priority = d.priority.max(draft.priority);
            }
            None => {
                self.0.insert(id, draft);
            }
        }
    }

    fn into_terms(self, bonus: bool) -> Vec<VendorTerm> {
        self.0
            .into_iter()
            .map(|(id, d)| {
                let extra = d.slots.len().saturating_sub(1) as f64;
                let priority = if bonus {
                    d.priority * (1.0 + EXTRA_SLOT_BONUS * extra)
                } else {
                    d.priority
                };
                VendorTerm {
                    id,
                    label: d.label,
                    pattern: d.pattern,
                    role: d.role,
                    priority,
                    slots: d.slots,
                    status: TermStatus::Included,
                }
            })
            .collect()
    }
}

fn any(label: impl Into<String>, pattern: impl Into<String>, priority: f64, slot: &str) -> Draft {
    Draft {
        label: label.into(),
        pattern: pattern.into(),
        role: TermRole::Any,
        priority,
        slots: vec![slot.to_string()],
    }
}

/// "Upgrades for my build": the stats the build's items roll (prefix, suffix and explicit
/// lines; implicit, rune, enchant and unique lines are not what a vendor item rolls) and
/// the base types of its non-unique items.
fn upgrade_terms(profile: &BuildProfile, notes: &mut Vec<(String, Text)>) -> Vec<VendorTerm> {
    let mut drafts = Drafts::default();
    let mut classes: Vec<String> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for target in &profile.slots {
        let Some(slot) = target.slot() else { continue };
        let known = slot_classes(target);
        if known.is_empty() {
            unknown.push(slot.to_string());
        }
        for class in known {
            if !classes.iter().any(|c| c.eq_ignore_ascii_case(&class)) {
                classes.push(class);
            }
        }
        for stat in target.stats.iter().filter(|s| s.kind.is_craftable()) {
            for (id, draft) in stat_drafts(&stat.template, stat.weight, slot) {
                drafts.add(id, draft);
            }
        }
        if !target.is_unique()
            && let Some(base) = target.base_type.as_deref().filter(|b| !b.trim().is_empty())
        {
            drafts.add(
                format!("base:{}", base.to_lowercase()),
                any(base, escape(base), BASE_PRIORITY, slot),
            );
        }
    }
    // One slot of unknown class and the filter would hide its items: no filter at all.
    if unknown.is_empty() {
        if let Some(filter) = class_filter(&classes) {
            drafts.add("class".into(), filter);
        }
    } else {
        notes.push(note(
            "vendor_class_unknown",
            &[("slots", unknown.join(", "))],
        ));
    }
    sorted(drafts.into_terms(true))
}

/// The item classes of a slot's item: its `Item Class:` line when it has one, else the
/// classes its base type's name tells (PoB items have no class line; the slot tells
/// armour and jewellery, only the base tells a weapon or off-hand). Empty when unknown.
fn slot_classes(target: &SlotTarget) -> Vec<String> {
    if let Some(class) = target
        .item_class
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        return vec![class.to_string()];
    }
    target
        .base_type
        .as_deref()
        .map(slot::item_classes_for_base)
        .unwrap_or_default()
        .iter()
        .map(|c| (*c).to_string())
        .collect()
}

/// The filter that keeps the highlights to the item classes the build uses (a crossbow
/// build lights no wand or spear): `class: (crossbows|rings|...)`, matched against the
/// `Item Class:` line. `None` when no slot knows its class.
fn class_filter(classes: &[String]) -> Option<Draft> {
    if classes.is_empty() {
        return None;
    }
    let alternatives: Vec<String> = classes.iter().map(|c| escape(c)).collect();
    let pattern = match alternatives.as_slice() {
        [one] => format!("class: {one}"),
        many => format!("class: ({})", many.join("|")),
    };
    Some(Draft {
        label: format!("Only your item classes: {}", classes.join(", ")),
        pattern,
        role: TermRole::All,
        priority: FILTER_PRIORITY,
        slots: Vec::new(),
    })
}

/// The terms one stat line adds: the pseudo stats it counts for (resistances, life,
/// attributes...) or, for any other line, the longest wording between its numbers.
fn stat_drafts(template: &str, weight: f64, slot: &str) -> Vec<(String, Draft)> {
    if template.to_lowercase().contains("movement speed") {
        return vec![(
            "stat:movement speed".into(),
            any("Movement speed", "movement speed", MOVEMENT_PRIORITY, slot),
        )];
    }
    let mut out = Vec::new();
    let mut elemental = false;
    for key in keys(template) {
        let (id, label, pattern, priority) = match key.as_str() {
            FIRE => (
                "res:fire",
                "Fire resistance",
                "to fire.*resi",
                RESISTANCE_PRIORITY,
            ),
            COLD => (
                "res:cold",
                "Cold resistance",
                "(to|and) cold.*resi",
                RESISTANCE_PRIORITY,
            ),
            LIGHTNING => (
                "res:lightning",
                "Lightning resistance",
                "(to|and) lightning resi",
                RESISTANCE_PRIORITY,
            ),
            CHAOS => (
                "res:chaos",
                "Chaos resistance",
                "to chaos resi",
                RESISTANCE_PRIORITY,
            ),
            LIFE => ("stat:life", "Maximum life", "maximum life", LIFE_PRIORITY),
            MANA => (
                "stat:mana",
                "Maximum mana",
                "maximum mana",
                DEFENCE_PRIORITY,
            ),
            ENERGY_SHIELD => (
                "stat:energy shield",
                "Maximum energy shield",
                "maximum energy shield",
                DEFENCE_PRIORITY,
            ),
            STR => ("attr:str", "Strength", "strength", ATTRIBUTE_PRIORITY),
            DEX => ("attr:dex", "Dexterity", "dexterity", ATTRIBUTE_PRIORITY),
            INT => (
                "attr:int",
                "Intelligence",
                "intelligence",
                ATTRIBUTE_PRIORITY,
            ),
            _ => {
                if let Some(pattern) = stat_pattern(template) {
                    out.push((
                        format!("stat:{pattern}"),
                        any(template, pattern, STAT_PRIORITY * weight.max(0.0), slot),
                    ));
                }
                continue;
            }
        };
        elemental |= matches!(key.as_str(), FIRE | COLD | LIGHTNING);
        out.push((id.into(), any(label, pattern, priority, slot)));
    }
    // "+#% to all Elemental Resistances" names no element: one more term for it.
    if elemental {
        out.push((
            "res:elemental".into(),
            any(
                "All elemental resistances",
                "all elemental resi",
                ELEMENTAL_PRIORITY,
                slot,
            ),
        ));
    }
    out
}

/// The search fragment for a mod line without a pseudo stat: its longest wording between
/// numbers ("Adds # to # Fire Damage to Attacks" → `fire damage to attacks`), without a
/// leading "to", cut to [`MAX_STAT_PATTERN`] at a word boundary and escaped. `None` when
/// too short to mean anything.
fn stat_pattern(template: &str) -> Option<String> {
    let longest = template
        .split('#')
        .map(|part| part.trim_matches(|c: char| !c.is_alphanumeric()))
        .max_by_key(|part| part.chars().count())?;
    let lower = longest.to_lowercase();
    let text = lower.strip_prefix("to ").unwrap_or(&lower).trim();
    let mut cut = String::new();
    for word in text.split_whitespace() {
        let next = if cut.is_empty() {
            word.chars().count()
        } else {
            cut.chars().count() + 1 + word.chars().count()
        };
        if next > MAX_STAT_PATTERN {
            break;
        }
        if !cut.is_empty() {
            cut.push(' ');
        }
        cut.push_str(word);
    }
    (cut.chars().count() >= 5).then(|| escape(&cut))
}

/// "Good crafting bases": the build's non-unique bases, only normal or magic items, at
/// the lowest item level any of them needs (the hover check tells each base apart).
fn crafting_terms(bases: &[CraftBase], notes: &mut Vec<(String, Text)>) -> Vec<VendorTerm> {
    let mut drafts = Drafts::default();
    for base in bases {
        // Slot order: earlier slots first, at equal priority otherwise.
        let rank = slot::slot_rank(&base.slot) as f64;
        drafts.add(
            format!("base:{}", base.base_type.to_lowercase()),
            any(
                format!("{} ({})", base.base_type, base.slot),
                escape(&base.base_type),
                2.0 - rank * 0.01,
                &base.slot,
            ),
        );
    }
    if drafts.0.is_empty() {
        return Vec::new();
    }
    drafts.add(
        "rarity:normal-magic".into(),
        Draft {
            label: "Normal or magic only".into(),
            pattern: "y: (n|m)".into(),
            role: TermRole::All,
            priority: FILTER_PRIORITY,
            slots: Vec::new(),
        },
    );
    let levels: Vec<u32> = bases.iter().filter_map(|b| b.min_item_level).collect();
    match levels.iter().min() {
        Some(&min) => {
            if let Some(pattern) = item_level_at_least(min) {
                drafts.add(
                    "ilvl".into(),
                    Draft {
                        label: format!("Item level {min}+"),
                        pattern,
                        role: TermRole::All,
                        priority: FILTER_PRIORITY - 1.0,
                        slots: Vec::new(),
                    },
                );
            }
            if levels.len() < bases.len() || levels.iter().any(|l| *l != min) {
                notes.push(note("vendor_lowest_level", &[("min", min.to_string())]));
            }
        }
        None => notes.push(note("vendor_level_not_filtered", &[])),
    }
    sorted(drafts.into_terms(false))
}

fn sorted(mut terms: Vec<VendorTerm>) -> Vec<VendorTerm> {
    terms.sort_by(|a, b| {
        b.priority
            .total_cmp(&a.priority)
            .then_with(|| a.id.cmp(&b.id))
    });
    terms
}

/// Builds the string: filters (`All`) and alternatives (`Any`) by priority, each added
/// only when the result stays within `limit` characters; `off` terms are skipped.
fn assemble(
    preset: VendorPreset,
    mut terms: Vec<VendorTerm>,
    off: &[String],
    limit: usize,
    notes: Vec<(String, Text)>,
) -> VendorSearch {
    // Filters first: an alternative without its filters would highlight the wrong items.
    terms.sort_by_key(|t| t.role != TermRole::All);
    let mut any_parts: Vec<String> = Vec::new();
    let mut all_parts: Vec<String> = Vec::new();
    // A filter that does not fit means no alternative may be added either: without it they
    // would highlight items the filter was there to hide.
    let mut filter_left_out = false;
    for term in &mut terms {
        if off.contains(&term.id) {
            term.status = TermStatus::Off;
            continue;
        }
        if term.role == TermRole::Any && filter_left_out {
            term.status = TermStatus::OverLimit;
            continue;
        }
        let parts = match term.role {
            TermRole::Any => &mut any_parts,
            TermRole::All => &mut all_parts,
        };
        parts.push(term.pattern.clone());
        if render(&any_parts, &all_parts).chars().count() <= limit {
            term.status = TermStatus::Included;
        } else {
            let parts = match term.role {
                TermRole::Any => &mut any_parts,
                TermRole::All => &mut all_parts,
            };
            parts.pop();
            term.status = TermStatus::OverLimit;
            filter_left_out |= term.role == TermRole::All;
        }
    }
    let mut notes = notes;
    // Filters alone would highlight every normal or magic item: no search at all instead.
    let text = if any_parts.is_empty() && !all_parts.is_empty() {
        notes.push(note(
            match preset {
                VendorPreset::Upgrades => "vendor_all_terms_off",
                VendorPreset::CraftingBases => "vendor_all_bases_off",
            },
            &[],
        ));
        String::new()
    } else {
        render(&any_parts, &all_parts)
    };
    if terms.iter().any(|t| t.status == TermStatus::OverLimit) {
        notes.push(note("vendor_over_limit", &[("limit", limit.to_string())]));
    }
    let (notes, note_texts) = notes.into_iter().unzip();
    VendorSearch {
        preset,
        length: text.chars().count(),
        text,
        limit,
        terms: sorted(terms),
        notes,
        note_texts,
    }
}

/// `"a|b|c" "filter1" "filter2"`, or an empty string.
fn render(any_parts: &[String], all_parts: &[String]) -> String {
    let mut groups = Vec::new();
    if !any_parts.is_empty() {
        groups.push(format!("\"{}\"", any_parts.join("|")));
    }
    groups.extend(all_parts.iter().map(|p| format!("\"{p}\"")));
    groups.join(" ")
}

/// Text as a literal inside a quoted group: lower case, regex characters escaped, quotes
/// (which would end the group) and `!` (negation) dropped.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.trim().to_lowercase().chars() {
        match c {
            '"' | '!' => {}
            '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '^' | '$' | '|' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

/// A pattern matching the `Item Level: N` line for every N from `min` to 99 (`m level: `
/// as poe2.re writes it), or `None` when `min` filters nothing (1 or less).
pub fn item_level_at_least(min: u32) -> Option<String> {
    if min <= 1 {
        return None;
    }
    let min = min.min(99);
    let alternatives = if min < 10 {
        let ones = if min == 9 {
            "9".to_string()
        } else {
            format!("[{min}-9]")
        };
        format!("{ones}|\\d\\d")
    } else {
        let (tens, ones) = (min / 10, min % 10);
        let first = match ones {
            0 => format!("{tens}\\d"),
            9 => format!("{tens}9"),
            o => format!("{tens}[{o}-9]"),
        };
        match tens {
            9 => first,
            8 => format!("{first}|9\\d"),
            t => format!("{first}|[{}-9]\\d", t + 1),
        }
    };
    Some(format!("m level: ({alternatives})"))
}

/// "For your build" on a checked item: an upgrade for a slot (better than the build's item
/// by the stat comparison), a good crafting base (the build's base, normal or magic, at the
/// item level the planner needs), useful (most of a slot's stats), or not useful, each
/// with a one-line reason. `None` when the item is not gear (currency, gems...).
pub fn verdict(profile: &BuildProfile, item: &Item, bases: &[CraftBase]) -> Option<BuildVerdict> {
    if matches!(
        item.rarity,
        Rarity::Currency | Rarity::Gem | Rarity::QuestItem | Rarity::Other
    ) {
        return None;
    }
    let fits = slots_for(&profile.slots, item.item_class.as_deref());
    if fits.is_empty() {
        return Some(not_useful(
            None,
            match &item.item_class {
                Some(class) => reason("verdict_no_slot", &[("class", class.clone())]),
                None => reason("verdict_not_gear", &[]),
            },
        ));
    }

    // The best slot by score, with how much of the slot's value it brings.
    let candidate = item_stats(item);
    let mut best: Option<(&str, &SlotTarget, f64, usize, usize, f64)> = None;
    for slot in &fits {
        let Some(target) = profile.slot(slot) else {
            continue;
        };
        let comparison = compare(target, Some(slot), item);
        let wants = Wants::of(target);
        let full = wants.value(&wants.as_stats());
        let fraction = if full > 0.0 {
            wants.value(&candidate) / full
        } else {
            0.0
        };
        let have = comparison
            .deltas
            .iter()
            .filter(|d| d.candidate.is_some())
            .count();
        let entry = (
            *slot,
            target,
            comparison.score,
            have,
            comparison.deltas.len(),
            fraction,
        );
        if best.is_none_or(|b| entry.2 > b.2) {
            best = Some(entry);
        }
    }

    if let Some((slot, target, score, _, _, _)) = best
        && score > 1e-9
    {
        return Some(make_verdict(
            VerdictKind::Upgrade,
            Some(slot),
            reason(
                "verdict_upgrade",
                &[
                    ("slot", slot.to_string()),
                    ("item", target.name.clone()),
                    ("score", format!("{score:.2}")),
                ],
            ),
        ));
    }

    if let Some(v) = crafting_verdict(item, bases, &fits) {
        return Some(v);
    }

    if let Some((slot, _, _, have, total, fraction)) = best {
        let enough = have >= 2;
        if enough && fraction >= 0.4 {
            return Some(make_verdict(
                VerdictKind::Useful,
                Some(slot),
                reason(
                    "verdict_useful",
                    &[
                        ("slot", slot.to_string()),
                        ("have", have.to_string()),
                        ("total", total.to_string()),
                        ("percent", format!("{:.0}", fraction * 100.0)),
                    ],
                ),
            ));
        }
        return Some(not_useful(
            Some(slot),
            if have == 0 {
                reason("verdict_no_stats", &[("slot", slot.to_string())])
            } else {
                reason(
                    "verdict_few_stats",
                    &[
                        ("slot", slot.to_string()),
                        ("have", have.to_string()),
                        ("total", total.to_string()),
                        ("percent", format!("{:.0}", fraction * 100.0)),
                    ],
                )
            },
        ));
    }
    Some(not_useful(None, reason("verdict_not_gear", &[])))
}

/// The crafting-base verdict, when the item is one of the build's bases in a slot it fits:
/// good when normal or magic, not corrupted and at the planner's item level (or the level is
/// unknown), else not useful with the reason.
fn crafting_verdict(item: &Item, bases: &[CraftBase], fits: &[&str]) -> Option<BuildVerdict> {
    let base = bases.iter().find(|b| {
        b.base_type.eq_ignore_ascii_case(&item.base_type) && fits.contains(&b.slot.as_str())
    })?;
    let slot = Some(base.slot.clone());
    if !matches!(item.rarity, Rarity::Normal | Rarity::Magic) {
        return None;
    }
    if item.corrupted {
        return Some(make_verdict(
            VerdictKind::NotUseful,
            slot.as_deref(),
            reason("verdict_base_corrupted", &[("slot", base.slot.clone())]),
        ));
    }
    let level = item.item_level;
    let reason = match (base.min_item_level, level) {
        (Some(min), Some(level)) if level < min => {
            return Some(make_verdict(
                VerdictKind::NotUseful,
                slot.as_deref(),
                reason(
                    "verdict_base_low_level",
                    &[
                        ("slot", base.slot.clone()),
                        ("level", level.to_string()),
                        ("min", min.to_string()),
                    ],
                ),
            ));
        }
        (Some(min), Some(level)) => reason(
            "verdict_good_base",
            &[
                ("slot", base.slot.clone()),
                ("base", base.base_type.clone()),
                ("level", level.to_string()),
                ("min", min.to_string()),
            ],
        ),
        (Some(min), None) => reason(
            "verdict_base_level_unknown",
            &[
                ("slot", base.slot.clone()),
                ("base", base.base_type.clone()),
                ("min", min.to_string()),
            ],
        ),
        (None, Some(level)) => reason(
            "verdict_base_unchecked_level",
            &[
                ("slot", base.slot.clone()),
                ("base", base.base_type.clone()),
                ("level", level.to_string()),
            ],
        ),
        (None, None) => reason(
            "verdict_base_unchecked",
            &[
                ("slot", base.slot.clone()),
                ("base", base.base_type.clone()),
            ],
        ),
    };
    Some(make_verdict(
        VerdictKind::CraftingBase,
        slot.as_deref(),
        reason,
    ))
}

fn not_useful(slot: Option<&str>, reason: (String, Text)) -> BuildVerdict {
    make_verdict(VerdictKind::NotUseful, slot, reason)
}

fn make_verdict(
    kind: VerdictKind,
    slot: Option<&str>,
    (reason, text): (String, Text),
) -> BuildVerdict {
    BuildVerdict {
        kind,
        slot: slot.map(str::to_string),
        reason,
        reason_text: Some(text),
    }
}

/// A verdict reason: the English line and its code for the UI's language.
fn reason(code: &str, params: &[(&str, String)]) -> (String, Text) {
    let p = |k: &str| {
        params
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or_default()
    };
    let english = match code {
        "verdict_no_slot" => format!("Your build has no slot for {}.", p("class")),
        "verdict_not_gear" => "Not gear for your build's slots.".to_string(),
        "verdict_upgrade" => format!(
            "Upgrade for {}: better than the build's {} by stats (+{}).",
            p("slot"),
            p("item"),
            p("score")
        ),
        "verdict_useful" => format!(
            "Useful for {}: {} of the {} stats the build wants there ({}% of its item).",
            p("slot"),
            p("have"),
            p("total"),
            p("percent")
        ),
        "verdict_no_stats" => format!("None of the stats the build wants in {}.", p("slot")),
        "verdict_few_stats" => format!(
            "Only {} of the {} stats the build wants in {} ({}% of its item).",
            p("have"),
            p("total"),
            p("slot"),
            p("percent")
        ),
        "verdict_base_corrupted" => format!(
            "The build's {} base, but corrupted: it can't be crafted.",
            p("slot")
        ),
        "verdict_base_low_level" => format!(
            "The build's {} base, but item level {} is below the {} its tiers need.",
            p("slot"),
            p("level"),
            p("min")
        ),
        "verdict_good_base" => format!(
            "Good crafting base for {}: {}, item level {} (the build's tiers need {}).",
            p("slot"),
            p("base"),
            p("level"),
            p("min")
        ),
        "verdict_base_level_unknown" => format!(
            "Crafting base for {}: {} (item level unknown; the build's tiers need {}).",
            p("slot"),
            p("base"),
            p("min")
        ),
        "verdict_base_unchecked_level" => format!(
            "Crafting base for {}: {}, item level {} (item level not checked: crafting data \
             not loaded).",
            p("slot"),
            p("base"),
            p("level")
        ),
        "verdict_base_unchecked" => format!(
            "Crafting base for {}: {} (item level not checked: crafting data not loaded).",
            p("slot"),
            p("base")
        ),
        _ => code.to_string(),
    };
    (english, Text::new(code, params))
}

/// A note of the vendor search: the English line and its code for the UI's language.
fn note(code: &str, params: &[(&str, String)]) -> (String, Text) {
    let p = |k: &str| {
        params
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or_default()
    };
    let english = match code {
        "vendor_no_build" => "Import a build first: the search is made from its items.".to_string(),
        "vendor_no_stats" => {
            "The build's items have no stats to search for (only uniques?).".to_string()
        }
        "vendor_no_bases" => "The build has no non-unique base to craft on.".to_string(),
        "vendor_lowest_level" => format!(
            "Item level {}+ is the lowest any base needs; price-check a base to see if it fits \
             its slot.",
            p("min")
        ),
        "vendor_level_not_filtered" => "Item level not filtered: the crafting data is not loaded \
             yet (open the Upgrades or Craft view once)."
            .to_string(),
        "vendor_all_bases_off" => {
            "Every base is turned off or left out: turn one on to get a search.".to_string()
        }
        "vendor_class_unknown" => format!(
            "The item class of {} is not known, so the search is not limited to your build's \
             item classes.",
            p("slots")
        ),
        "vendor_all_terms_off" => {
            "Every search term is turned off or left out: turn one on to get a search.".to_string()
        }
        "vendor_over_limit" => format!(
            "Some terms are left out to stay within the game's {}-character limit; turn others \
             off to make room.",
            p("limit")
        ),
        _ => code.to_string(),
    };
    (english, Text::new(code, params))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_regex_characters_quotes_and_negation() {
        assert_eq!(escape("Adds (1-2) Fire"), "adds \\(1-2\\) fire");
        assert_eq!(
            escape("a.b+c*d?e|f^g$h[i]{j}\\"),
            "a\\.b\\+c\\*d\\?e\\|f\\^g\\$h\\[i\\]\\{j\\}\\\\"
        );
        assert_eq!(escape("\"Quoted\" !not"), "quoted not");
    }

    #[test]
    fn stat_pattern_keeps_the_longest_wording() {
        assert_eq!(
            stat_pattern("Adds # to # Fire Damage to Attacks").as_deref(),
            Some("fire damage to attacks")
        );
        assert_eq!(
            stat_pattern("#% increased Spell Damage").as_deref(),
            Some("increased spell damage")
        );
        assert_eq!(
            stat_pattern("+# to Level of all Spell Skills").as_deref(),
            Some("level of all spell skills")
        );
        // Cut at a word boundary within the cap.
        let long = stat_pattern(
            "#% increased Critical Damage Bonus for Attack Damage with One Handed Weapons",
        )
        .unwrap();
        assert!(long.chars().count() <= MAX_STAT_PATTERN, "{long}");
        assert!(long.starts_with("increased critical damage"));
        assert_eq!(stat_pattern("+# to Str"), None);
    }

    #[test]
    fn item_level_patterns() {
        assert_eq!(item_level_at_least(0), None);
        assert_eq!(item_level_at_least(1), None);
        assert_eq!(
            item_level_at_least(5).as_deref(),
            Some("m level: ([5-9]|\\d\\d)")
        );
        assert_eq!(
            item_level_at_least(9).as_deref(),
            Some("m level: (9|\\d\\d)")
        );
        assert_eq!(
            item_level_at_least(60).as_deref(),
            Some("m level: (6\\d|[7-9]\\d)")
        );
        assert_eq!(
            item_level_at_least(75).as_deref(),
            Some("m level: (7[5-9]|[8-9]\\d)")
        );
        assert_eq!(
            item_level_at_least(82).as_deref(),
            Some("m level: (8[2-9]|9\\d)")
        );
        assert_eq!(
            item_level_at_least(89).as_deref(),
            Some("m level: (89|9\\d)")
        );
        assert_eq!(
            item_level_at_least(95).as_deref(),
            Some("m level: (9[5-9])")
        );
        assert_eq!(item_level_at_least(120).as_deref(), Some("m level: (99)"));
    }

    /// The patterns, read as the game reads them (a regex over each line), match exactly
    /// the levels at or above the minimum. Checked by hand-expanding the alternatives.
    #[test]
    fn item_level_patterns_cover_exactly_the_range() {
        for min in 2..=99 {
            let pattern = item_level_at_least(min).unwrap();
            for level in 1..=99u32 {
                let line = format!("item level: {level}");
                assert_eq!(
                    matches_level(&pattern, &line),
                    level >= min,
                    "min {min}, level {level}: {pattern}"
                );
            }
        }
    }

    /// A tiny matcher for the shapes `item_level_at_least` emits: `m level: (alt|alt)`,
    /// each alternative made of digits, `\d` and `[a-b]`, anchored after the prefix and
    /// followed by the end of the line (the line holds nothing after the number).
    fn matches_level(pattern: &str, line: &str) -> bool {
        let inner = pattern
            .strip_prefix("m level: (")
            .and_then(|p| p.strip_suffix(')'))
            .unwrap();
        let Some(number) = line.split("m level: ").nth(1) else {
            return false;
        };
        inner.split('|').any(|alt| {
            // An unanchored regex matches a prefix of the number too: "[5-9]" matches
            // "5x"; so compare the alternative with every prefix of the number.
            let atoms = atoms(alt);
            number.len() >= atoms.len()
                && atoms
                    .iter()
                    .zip(number.chars())
                    .all(|(atom, c)| atom.contains(&c))
        })
    }

    fn atoms(alt: &str) -> Vec<Vec<char>> {
        let mut out = Vec::new();
        let mut chars = alt.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                    out.push(('0'..='9').collect());
                }
                '[' => {
                    let a = chars.next().unwrap();
                    chars.next();
                    let b = chars.next().unwrap();
                    chars.next();
                    out.push((a..=b).collect());
                }
                d => out.push(vec![d]),
            }
        }
        out
    }
}
