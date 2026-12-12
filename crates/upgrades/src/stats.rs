//! Stats as the upgrades compare them: every mod line reduced to a key (a pseudo total
//! for resistances, life, mana, energy shield and attributes, else the line's template)
//! and a number, and the v1 value rule.
//!
//! ## Value rule (v1)
//!
//! A slot's value is the sum, over the stats the build wants there, of
//! `weight × min(have / want, cap)`:
//!
//! - `want` is what the PoB item has (the [`StatTarget::min`]s, summed per key, so an
//!   implicit and an explicit cold resistance make one "total cold resistance").
//! - `weight` is [`StatTarget::weight`] (1.0 today) times [`LIFE_WEIGHT`] for life.
//! - `cap` is [`OVER_TARGET_CAP`] (a better roll is worth a bit more, not without limit),
//!   except for resistances and attributes, which count only up to what the build wants:
//!   on one item up to the slot's value, across the build up to the build's total (the
//!   resistance cap and the attribute requirements the PoB gear was made for). That
//!   pooled part is what [`crate::optimize`] treats as a constraint.
//! - A line without a number counts as fully there or not there.
//!
//! Compares stats and weights, never simulated damage (plan, section 8).

use std::collections::BTreeMap;

use domain::{SlotTarget, StatKind};
use item_parser::Item;

/// Life is worth more than other stats (v1 weights).
pub const LIFE_WEIGHT: f64 = 1.5;
/// A stat above what the build wants counts up to this fraction of it.
pub const OVER_TARGET_CAP: f64 = 1.25;

pub(crate) const FIRE: &str = "+#% total to Fire Resistance";
pub(crate) const COLD: &str = "+#% total to Cold Resistance";
pub(crate) const LIGHTNING: &str = "+#% total to Lightning Resistance";
pub(crate) const CHAOS: &str = "+#% total to Chaos Resistance";
pub(crate) const LIFE: &str = "+# total maximum Life";
pub(crate) const MANA: &str = "+# total maximum Mana";
pub(crate) const ENERGY_SHIELD: &str = "+# total maximum Energy Shield";
pub(crate) const STR: &str = "+# total to Strength";
pub(crate) const DEX: &str = "+# total to Dexterity";
pub(crate) const INT: &str = "+# total to Intelligence";

/// Stats that count up to the build's total rather than per slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pool {
    /// Adds up per slot.
    None,
    /// Resistances: the build needs a total (the cap), more is wasted.
    Resistance,
    /// Attributes: the build needs a total (gem and item requirements), more is wasted.
    Attribute,
}

/// The pseudo totals a line adds to, or `None` when it is not one of them.
fn pseudo_keys(template: &str) -> Option<&'static [&'static str]> {
    let normalized = template.trim().trim_start_matches('+').to_lowercase();
    Some(match normalized.as_str() {
        "#% to fire resistance" => &[FIRE],
        "#% to cold resistance" => &[COLD],
        "#% to lightning resistance" => &[LIGHTNING],
        "#% to chaos resistance" => &[CHAOS],
        "#% to all elemental resistances" => &[FIRE, COLD, LIGHTNING],
        "#% to fire and cold resistances" => &[FIRE, COLD],
        "#% to fire and lightning resistances" => &[FIRE, LIGHTNING],
        "#% to cold and lightning resistances" => &[COLD, LIGHTNING],
        "# to maximum life" => &[LIFE],
        "# to maximum mana" => &[MANA],
        "# to maximum energy shield" => &[ENERGY_SHIELD],
        "# to strength" => &[STR],
        "# to dexterity" => &[DEX],
        "# to intelligence" => &[INT],
        "# to all attributes" => &[STR, DEX, INT],
        "# to strength and dexterity" => &[STR, DEX],
        "# to strength and intelligence" => &[STR, INT],
        "# to dexterity and intelligence" => &[DEX, INT],
        _ => return None,
    })
}

pub(crate) fn is_pseudo(key: &str) -> bool {
    matches!(
        key,
        FIRE | COLD | LIGHTNING | CHAOS | LIFE | MANA | ENERGY_SHIELD | STR | DEX | INT
    )
}

pub(crate) fn pool(key: &str) -> Pool {
    match key {
        FIRE | COLD | LIGHTNING | CHAOS => Pool::Resistance,
        STR | DEX | INT => Pool::Attribute,
        _ => Pool::None,
    }
}

/// v1 weight multiplier of a key.
fn weight_multiplier(key: &str) -> f64 {
    let lower = key.to_lowercase();
    if key == LIFE || lower.contains("maximum life") {
        LIFE_WEIGHT
    } else {
        1.0
    }
}

/// Keys a line counts for: its pseudo totals, else its own template.
pub(crate) fn keys(template: &str) -> Vec<String> {
    match pseudo_keys(template) {
        Some(keys) => keys.iter().map(|k| k.to_string()).collect(),
        None => vec![template.to_string()],
    }
}

/// Numbers per key (a line without a number counts 1.0: "it is there").
pub(crate) type StatVec = BTreeMap<String, f64>;

/// An item's stats by key: every line with a template (implicit, explicit, rune,
/// enchant), first number of each line.
pub(crate) fn item_stats(item: &Item) -> StatVec {
    let mut out = StatVec::new();
    for line in item.modifiers.iter().flat_map(|m| m.lines.iter()) {
        if line.template.is_empty() {
            continue;
        }
        let value = line.values.first().map(|r| r.value).unwrap_or(1.0);
        for key in keys(&line.template) {
            *out.entry(key).or_insert(0.0) += value;
        }
    }
    out
}

/// One wanted stat of a slot, after merging lines into keys.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Want {
    pub key: String,
    /// What the build has there (summed); 1.0 for lines without a number.
    pub amount: f64,
    pub weight: f64,
    /// Comes (at least in part) from a line a craft rolls or the base brings (implicit).
    pub craftable: bool,
    /// Comes (at least in part) from an explicit line (what the budget tier keeps).
    pub explicit: bool,
}

/// What a slot wants, key by key, in the order the PoB item lists them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wants(pub Vec<Want>);

impl Wants {
    pub fn of(target: &SlotTarget) -> Self {
        let mut wants: Vec<Want> = Vec::new();
        for stat in &target.stats {
            let amount = stat.min.unwrap_or(1.0);
            let craftable = stat.kind.is_craftable() || stat.kind == StatKind::Implicit;
            let explicit = stat.kind.is_craftable();
            for key in keys(&stat.template) {
                let weight = stat.weight * weight_multiplier(&key);
                match wants.iter_mut().find(|w| w.key == key) {
                    Some(w) => {
                        w.amount += amount;
                        w.weight = w.weight.max(weight);
                        w.craftable |= craftable;
                        w.explicit |= explicit;
                    }
                    None => wants.push(Want {
                        key,
                        amount,
                        weight,
                        craftable,
                        explicit,
                    }),
                }
            }
        }
        Self(wants)
    }

    /// The slot's own item (the PoB item) as stats.
    pub fn as_stats(&self) -> StatVec {
        self.0.iter().map(|w| (w.key.clone(), w.amount)).collect()
    }

    /// Every wanted stat at `fraction` of the build's value.
    pub fn scaled(&self, fraction: f64, keep: impl Fn(&Want) -> bool) -> StatVec {
        self.0
            .iter()
            .filter(|w| keep(w))
            .map(|w| (w.key.clone(), w.amount * fraction))
            .collect()
    }

    /// Value of `stats` in this slot on its own: pooled stats capped at the slot's want.
    pub fn value(&self, stats: &StatVec) -> f64 {
        self.0
            .iter()
            .map(|w| w.contribution(stats.get(&w.key)))
            .sum()
    }

    /// The part of [`Wants::value`] that adds up (non-pooled stats).
    pub fn additive_value(&self, stats: &StatVec) -> f64 {
        self.0
            .iter()
            .filter(|w| pool(&w.key) == Pool::None)
            .map(|w| w.contribution(stats.get(&w.key)))
            .sum()
    }

    /// Value when every wanted stat is met exactly.
    #[cfg(test)]
    pub fn full_value(&self) -> f64 {
        self.0.iter().map(|w| w.weight).sum()
    }
}

impl Want {
    fn contribution(&self, have: Option<&f64>) -> f64 {
        let Some(&have) = have else {
            return 0.0;
        };
        let ratio = if self.amount > 0.0 {
            (have / self.amount).max(0.0)
        } else {
            // "Reduced" wordings and lines without a number: there or not.
            1.0
        };
        let cap = match pool(&self.key) {
            Pool::None => OVER_TARGET_CAP,
            _ => 1.0,
        };
        self.weight * ratio.min(cap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: &str = "\
Item Class: Rings
Rarity: Rare
Grim Coil
Sapphire Ring
--------
Item Level: 81
--------
+24% to Cold Resistance (implicit)
--------
+68 to maximum Life
+31% to Fire Resistance
+12% to Cold Resistance
+10% to all Elemental Resistances
+9 to Dexterity
";

    #[test]
    fn lines_add_up_to_pseudo_totals() {
        let item = item_parser::parse(RING).unwrap();
        let stats = item_stats(&item);
        assert_eq!(stats[COLD], 46.0);
        assert_eq!(stats[FIRE], 41.0);
        assert_eq!(stats[LIGHTNING], 10.0);
        assert_eq!(stats[LIFE], 68.0);
        assert_eq!(stats[DEX], 9.0);
    }

    #[test]
    fn wants_merge_lines_and_weigh_life_higher() {
        let item = item_parser::parse(RING).unwrap();
        let target = SlotTarget::from_item(vec!["Ring 1".into()], &item);
        let wants = Wants::of(&target);
        let life = wants.0.iter().find(|w| w.key == LIFE).unwrap();
        assert_eq!(life.weight, LIFE_WEIGHT);
        let cold = wants.0.iter().find(|w| w.key == COLD).unwrap();
        assert_eq!(cold.amount, 46.0);
        assert!(cold.craftable && cold.explicit);
        // The PoB item itself is worth exactly the full value.
        assert_eq!(wants.value(&wants.as_stats()), wants.full_value());
    }

    #[test]
    fn resistances_stop_at_the_want_and_others_at_the_cap() {
        let item = item_parser::parse(RING).unwrap();
        let wants = Wants::of(&SlotTarget::from_item(vec!["Ring 1".into()], &item));
        let double = wants.scaled(2.0, |_| true);
        let expected: f64 = wants
            .0
            .iter()
            .map(|w| match pool(&w.key) {
                Pool::None => w.weight * OVER_TARGET_CAP,
                _ => w.weight,
            })
            .sum();
        assert!((wants.value(&double) - expected).abs() < 1e-9);
    }
}
