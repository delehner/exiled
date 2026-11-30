//! Crafts detected from two price checks of the same item in a row.
//!
//! No "craft mode" and no extra input: the player checks an item (F2), uses a currency on
//! it in the game, and checks it again. When the second check is the same item (same
//! class, item level and base; for rares, also the same name) and the change fits one
//! currency, the change becomes a [`CraftObservation`] with the currency deduced from the
//! diff. Changes no rule explains are dropped; changes more than one currency explains are
//! kept with a weight per candidate ([`RuleInference`]).
//!
//! The rare name and the mod values are used here, in memory, to tell whether two checks
//! are the same item; they never reach a record. Only the last check is kept.
//!
//! The rules are a fallback until the crafting engine has real league data: then the shell
//! plugs an [`Inference`] backed by `crafting::Engine::infer` ([`Detector::set_inference`],
//! `src-tauri/src/telemetry.rs`), which knows every method in the data and its likelihood,
//! and falls back to [`RuleInference`] for items the data can't map.

use item_parser::Item;

use crate::record::{
    Candidate, CraftObservation, Currency, ItemObservation, ObsMod, ObsRarity, observe,
};

/// A checked item with what is needed to match it against the next check. Memory only.
#[derive(Debug, Clone)]
pub struct Checked {
    pub obs: ItemObservation,
    /// Rare name, or the full magic name; never sent.
    name: String,
    /// Values of each mod in `obs.mods`, same order; never sent.
    values: Vec<Vec<f64>>,
    /// The parsed item, for an [`Inference`] that maps it onto league data; never sent.
    item: Item,
}

/// Same observation, name and values (the parsed item adds nothing to compare).
impl PartialEq for Checked {
    fn eq(&self, other: &Self) -> bool {
        self.obs == other.obs && self.name == other.name && self.values == other.values
    }
}

impl Checked {
    /// `None` when telemetry does not look at the item ([`observe`]).
    pub fn from_item(item: &Item) -> Option<Self> {
        let obs = observe(item)?;
        let name = match obs.rarity {
            ObsRarity::Rare => item.name.clone().unwrap_or_default(),
            ObsRarity::Magic | ObsRarity::Normal => item.base_type.clone(),
        };
        // Same filter as `observe`, so values line up with `obs.mods`.
        let values = item
            .modifiers
            .iter()
            .filter(|m| {
                matches!(
                    m.kind,
                    item_parser::ModKind::Prefix
                        | item_parser::ModKind::Suffix
                        | item_parser::ModKind::Explicit
                ) && !m.crafted
                    && !m.desecrated
            })
            .map(|m| {
                m.lines
                    .iter()
                    .flat_map(|l| l.values.iter().map(|r| r.value))
                    .collect()
            })
            .collect();
        Some(Self {
            obs,
            name,
            values,
            item: item.clone(),
        })
    }
}

/// The two checks of a detected craft, as an [`Inference`] sees them. Memory only.
pub struct Change<'a> {
    pub before: &'a ItemObservation,
    pub after: &'a ItemObservation,
    pub added: &'a [ObsMod],
    pub removed: &'a [ObsMod],
    /// The parsed items (never sent), for inferences that map them onto league data.
    pub before_item: &'a Item,
    pub after_item: &'a Item,
}

/// Explains a before/after change with currencies.
pub trait Inference: Send + Sync {
    /// Candidates with weights adding up to 1; empty when nothing explains the change.
    fn candidates(&self, change: &Change<'_>) -> Vec<Candidate>;
}

/// The basic currencies, by rarity change and number of mods added and removed. Omens,
/// desecration and other mechanics are not modelled: what they produce either matches a
/// rule (and is counted as that currency) or is dropped.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuleInference;

impl Inference for RuleInference {
    fn candidates(&self, change: &Change<'_>) -> Vec<Candidate> {
        let (before, after, added, removed) =
            (change.before, change.after, change.added, change.removed);
        use Currency::*;
        use ObsRarity::*;
        let c = |currency, weight| Candidate { currency, weight };
        match (before.rarity, after.rarity, added.len(), removed.len()) {
            (Normal, Magic, 1, 0) => vec![c(Transmutation, 1.0)],
            (Magic, Magic, 1, 0) => vec![c(Augmentation, 1.0)],
            // A normal essence also turns a magic item rare with one more mod.
            (Magic, Rare, 1, 0) => vec![c(Regal, 0.7), c(Essence, 0.3)],
            (Normal, Rare, 4, 0) => vec![c(Alchemy, 1.0)],
            (Rare, Rare, 1, 0) => vec![c(Exalted, 1.0)],
            // A perfect essence also removes one mod and adds one.
            (Rare, Rare, 1, 1) => vec![c(Chaos, 0.85), c(Essence, 0.15)],
            (Magic, Magic, 0, 1) | (Rare, Rare, 0, 1) => vec![c(Annulment, 1.0)],
            _ => Vec::new(),
        }
    }
}

/// What a new check means next to the previous one.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The same item checked again with nothing changed: not counted twice.
    Duplicate,
    /// A new observation, and a craft when the previous check was the same item before
    /// one currency.
    New(Option<CraftObservation>),
}

/// Keeps the last check and compares the next one with it.
pub struct Detector {
    last: Option<Checked>,
    inference: Box<dyn Inference>,
}

impl Default for Detector {
    fn default() -> Self {
        Self::new(Box::new(RuleInference))
    }
}

impl std::fmt::Debug for Detector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Detector")
            .field("has_last", &self.last.is_some())
            .finish()
    }
}

impl Detector {
    pub fn new(inference: Box<dyn Inference>) -> Self {
        Self {
            last: None,
            inference,
        }
    }

    /// Compares `checked` with the previous check and keeps it as the new previous one.
    pub fn on_check(&mut self, checked: Checked) -> Outcome {
        let outcome = match &self.last {
            Some(prev) if *prev == checked => Outcome::Duplicate,
            Some(prev) => Outcome::New(self.craft(prev, &checked)),
            None => Outcome::New(None),
        };
        self.last = Some(checked);
        outcome
    }

    /// Explains crafts with `inference` from now on (the crafting engine's, once real league
    /// data is loaded).
    pub fn set_inference(&mut self, inference: Box<dyn Inference>) {
        self.inference = inference;
    }

    /// Forgets the previous check (telemetry turned off, league changed).
    pub fn reset(&mut self) {
        self.last = None;
    }

    fn craft(&self, b: &Checked, a: &Checked) -> Option<CraftObservation> {
        if !same_item(b, a) {
            return None;
        }
        let (added, removed, kept_values_equal) = diff(b, a);
        // A kept mod with other values is another item (or a Divine Orb, which tells
        // nothing about weights); a removed fractured mod is impossible.
        if !kept_values_equal || removed.iter().any(|m| m.fractured) {
            return None;
        }
        let candidates = self.inference.candidates(&Change {
            before: &b.obs,
            after: &a.obs,
            added: &added,
            removed: &removed,
            before_item: &b.item,
            after_item: &a.item,
        });
        let top = candidates.iter().map(|c| c.weight).fold(0.0, f64::max);
        if top < 0.5 {
            return None;
        }
        Some(CraftObservation {
            item_class: a.obs.item_class.clone(),
            base: a.obs.base.clone().or_else(|| b.obs.base.clone()),
            item_level: a.obs.item_level,
            before: b.obs.rarity,
            after: a.obs.rarity,
            candidates,
            added,
            removed,
        })
    }
}

/// Same class and item level, and the same base: equal base lines, or (with a magic item
/// on either side) one name inside the other; rare to rare also keeps its name.
fn same_item(b: &Checked, a: &Checked) -> bool {
    use ObsRarity::*;
    if b.obs.item_class != a.obs.item_class || b.obs.item_level != a.obs.item_level {
        return false;
    }
    match (b.obs.rarity, a.obs.rarity) {
        (Rare, Rare) => b.name == a.name && b.obs.base == a.obs.base,
        (Normal, Normal) | (Normal, Rare) => b.obs.base == a.obs.base,
        (Magic, Rare) => a
            .obs
            .base
            .as_deref()
            .is_some_and(|base| b.name.contains(base)),
        (Normal, Magic) => b
            .obs
            .base
            .as_deref()
            .is_some_and(|base| a.name.contains(base)),
        (Magic, Magic) => b.name.contains(&a.name) || a.name.contains(&b.name),
        _ => false,
    }
}

/// Mods added and removed (by key, as multisets) and whether the mods on both kept their
/// values.
fn diff(b: &Checked, a: &Checked) -> (Vec<ObsMod>, Vec<ObsMod>, bool) {
    let mut unmatched: Vec<usize> = (0..a.obs.mods.len()).collect();
    let mut removed = Vec::new();
    let mut values_equal = true;
    for (bi, bm) in b.obs.mods.iter().enumerate() {
        match unmatched
            .iter()
            .position(|&ai| a.obs.mods[ai].key == bm.key)
        {
            Some(pos) => {
                let ai = unmatched.remove(pos);
                if a.values.get(ai) != b.values.get(bi) {
                    values_equal = false;
                }
            }
            None => removed.push(bm.clone()),
        }
    }
    let added = unmatched.iter().map(|&ai| a.obs.mods[ai].clone()).collect();
    (added, removed, values_equal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rare(name: &str, mods: &[&str]) -> Checked {
        let text = format!(
            "Item Class: Rings\nRarity: Rare\n{name}\nRuby Ring\n--------\nItem Level: 75\n--------\n{}\n",
            mods.join("\n")
        );
        Checked::from_item(&item_parser::parse(&text).unwrap()).unwrap()
    }

    fn magic(name: &str, mods: &[&str]) -> Checked {
        let text = format!(
            "Item Class: Rings\nRarity: Magic\n{name}\n--------\nItem Level: 75\n--------\n{}\n",
            mods.join("\n")
        );
        Checked::from_item(&item_parser::parse(&text).unwrap()).unwrap()
    }

    fn currencies(o: &Outcome) -> Vec<Currency> {
        match o {
            Outcome::New(Some(c)) => c.candidates.iter().map(|c| c.currency).collect(),
            other => panic!("no craft: {other:?}"),
        }
    }

    #[test]
    fn exalt_on_the_same_rare() {
        let mut d = Detector::default();
        assert_eq!(
            d.on_check(rare("Doom Loop", &["+52 to maximum Life"])),
            Outcome::New(None)
        );
        let o = d.on_check(rare(
            "Doom Loop",
            &["+52 to maximum Life", "+31% to Cold Resistance"],
        ));
        assert_eq!(currencies(&o), [Currency::Exalted]);
        let Outcome::New(Some(craft)) = o else {
            unreachable!()
        };
        assert_eq!(craft.added[0].key, "+#% to Cold Resistance");
        assert!(craft.removed.is_empty());
    }

    /// An inference plugged in later (the crafting engine's) explains the next crafts and
    /// sees the parsed items.
    #[test]
    fn a_plugged_inference_replaces_the_rules() {
        struct Fixed;
        impl Inference for Fixed {
            fn candidates(&self, change: &Change<'_>) -> Vec<Candidate> {
                assert_eq!(change.after_item.name.as_deref(), Some("Doom Loop"));
                vec![Candidate {
                    currency: Currency::Essence,
                    weight: 1.0,
                }]
            }
        }
        let mut d = Detector::default();
        d.set_inference(Box::new(Fixed));
        d.on_check(rare("Doom Loop", &["+52 to maximum Life"]));
        let o = d.on_check(rare(
            "Doom Loop",
            &["+52 to maximum Life", "+31% to Cold Resistance"],
        ));
        assert_eq!(currencies(&o), [Currency::Essence]);
    }

    #[test]
    fn chaos_is_weighted_against_a_perfect_essence() {
        let mut d = Detector::default();
        d.on_check(rare(
            "Doom Loop",
            &["+52 to maximum Life", "+10 to Strength"],
        ));
        let o = d.on_check(rare(
            "Doom Loop",
            &["+52 to maximum Life", "+31% to Cold Resistance"],
        ));
        assert_eq!(currencies(&o), [Currency::Chaos, Currency::Essence]);
    }

    #[test]
    fn checking_again_is_not_counted_twice() {
        let mut d = Detector::default();
        d.on_check(rare("Doom Loop", &["+52 to maximum Life"]));
        assert_eq!(
            d.on_check(rare("Doom Loop", &["+52 to maximum Life"])),
            Outcome::Duplicate
        );
    }

    #[test]
    fn other_items_and_value_changes_are_not_crafts() {
        let mut d = Detector::default();
        d.on_check(rare("Doom Loop", &["+52 to maximum Life"]));
        // Another rare of the same base.
        assert_eq!(
            d.on_check(rare(
                "Storm Band",
                &["+52 to maximum Life", "+10 to Strength"]
            )),
            Outcome::New(None)
        );
        // Same name, a kept mod with another value: not the same item (or a Divine Orb).
        assert_eq!(
            d.on_check(rare(
                "Storm Band",
                &["+40 to maximum Life", "+10 to Strength", "+5 to Dexterity"]
            )),
            Outcome::New(None)
        );
        // Two mods added at once on a rare: no rule.
        d.reset();
        d.on_check(rare("Doom Loop", &["+52 to maximum Life"]));
        assert_eq!(
            d.on_check(rare(
                "Doom Loop",
                &["+52 to maximum Life", "+10 to Strength", "+5 to Dexterity"]
            )),
            Outcome::New(None)
        );
    }

    #[test]
    fn magic_chain_transmute_augment_regal() {
        let mut d = Detector::default();
        let normal = Checked::from_item(
            &item_parser::parse(
                "Item Class: Rings\nRarity: Normal\nRuby Ring\n--------\nItem Level: 75\n",
            )
            .unwrap(),
        )
        .unwrap();
        d.on_check(normal);
        let o = d.on_check(magic(
            "Ruby Ring of the Whelpling",
            &["+11 to maximum Life"],
        ));
        assert_eq!(currencies(&o), [Currency::Transmutation]);
        let o = d.on_check(magic(
            "Glinting Ruby Ring of the Whelpling",
            &["+11 to maximum Life", "+4 to Strength"],
        ));
        assert_eq!(currencies(&o), [Currency::Augmentation]);
        let o = d.on_check(rare(
            "Doom Loop",
            &[
                "+11 to maximum Life",
                "+4 to Strength",
                "+20% to Cold Resistance",
            ],
        ));
        assert_eq!(currencies(&o), [Currency::Regal, Currency::Essence]);
        let Outcome::New(Some(craft)) = o else {
            unreachable!()
        };
        assert_eq!(craft.base.as_deref(), Some("Ruby Ring"));
    }
}
