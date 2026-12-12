//! A parsed item (`item_parser::Item`, from the game's Ctrl+C text) into the engine's
//! [`Item`]: base name → base id, mod lines → mod ids.
//!
//! A modifier is matched on its lines' templates (numbers as `#`, sign ignored) against the
//! mods that can roll on the base, then narrowed by affix (advanced text), affix name, the
//! rolled values falling inside the mod's ranges, and the tier the game shows. What doesn't
//! match (implicits, runes, crafted or desecrated mods the engine doesn't model yet, a mod the
//! data lacks) is reported, never guessed.

use serde::Serialize;

use item_parser::{ModKind, Modifier};

use crate::data::{Affix, Rarity};
use crate::engine::{Engine, Error};
use crate::target::{Item, ItemMod};

/// The engine's item plus what could not be mapped.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mapped {
    pub item: Item,
    /// Explicit mod lines that matched no mod of the data (joined lines per modifier).
    pub unmatched: Vec<String>,
    /// Lines kept out on purpose: implicits, runes, enchants, crafted and desecrated mods.
    pub skipped: Vec<String>,
    /// Modifiers that matched several mods equally well (first one used), by id.
    pub ambiguous: Vec<Vec<String>>,
}

/// `"+68 to maximum Life"` and `"+# to maximum Life"` → `"# to maximum Life"`: numbers become
/// `#` and a sign before a number is dropped (the parser keeps it in the value).
pub fn normalize(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_number = |j: usize| {
            chars
                .get(j)
                .is_some_and(|c| c.is_ascii_digit() || *c == '#')
        };
        if (c == '+' || c == '-')
            && starts_number(i + 1)
            && (i == 0 || !chars[i - 1].is_alphanumeric())
        {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '#' {
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || chars[i] == '#'
                    || ((chars[i] == '.' || chars[i] == ',') && starts_number(i + 1)))
            {
                i += 1;
            }
            out.push('#');
            continue;
        }
        out.push(c);
        i += 1;
    }
    out.trim().to_string()
}

impl Engine {
    /// Maps a parsed item onto the data. Fails when the base, rarity or item level can't
    /// be told; unmatched mod lines are reported in [`Mapped`].
    pub fn from_parsed(&self, parsed: &item_parser::Item) -> Result<Mapped, Error> {
        let rarity = match parsed.rarity {
            item_parser::Rarity::Normal => Rarity::Normal,
            item_parser::Rarity::Magic => Rarity::Magic,
            item_parser::Rarity::Rare => Rarity::Rare,
            other => {
                return Err(Error::InvalidItem(format!(
                    "a {other:?} item is not crafted"
                )));
            }
        };
        let item_level = parsed
            .item_level
            .ok_or_else(|| Error::InvalidItem("no item level in the text".into()))?;
        let base = self.base_for(parsed).ok_or_else(|| Error::Unknown {
            kind: "base",
            id: parsed.base_type.clone(),
        })?;
        let base_id = self.data().bases[base].id.clone();
        let tags = self.base_tags_of(base);

        let mut out = Mapped {
            item: Item {
                base: base_id.clone(),
                item_level,
                rarity,
                mods: Vec::new(),
            },
            unmatched: Vec::new(),
            skipped: Vec::new(),
            ambiguous: Vec::new(),
        };
        for modifier in &parsed.modifiers {
            let text = modifier
                .lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            let explicit = matches!(
                modifier.kind,
                ModKind::Prefix | ModKind::Suffix | ModKind::Explicit
            );
            if !explicit || modifier.crafted || modifier.desecrated {
                out.skipped.push(text);
                continue;
            }
            match self.match_modifier(&base_id, &tags, modifier) {
                Matched::One(m, values) => out.item.mods.push(ItemMod {
                    id: self.data().mods[m].id.clone(),
                    values,
                    fractured: modifier.fractured,
                    desecrated: false,
                }),
                Matched::Many(ms, values) => {
                    out.ambiguous
                        .push(ms.iter().map(|m| self.data().mods[*m].id.clone()).collect());
                    out.item.mods.push(ItemMod {
                        id: self.data().mods[ms[0]].id.clone(),
                        values,
                        fractured: modifier.fractured,
                        desecrated: false,
                    });
                }
                Matched::None => out.unmatched.push(text),
            }
        }
        Ok(out)
    }

    /// Base by exact name, else the longest base name inside the item's name line (magic
    /// items show affixes around the base).
    fn base_for(&self, parsed: &item_parser::Item) -> Option<usize> {
        let hay = [Some(parsed.base_type.as_str()), parsed.name.as_deref()];
        hay.iter()
            .flatten()
            .find_map(|h| base_named(&self.data().bases, h))
    }

    fn base_tags_of(&self, base: usize) -> Vec<String> {
        let b = &self.data().bases[base];
        let mut tags = self
            .data()
            .classes
            .iter()
            .find(|c| c.id == b.class)
            .map(|c| c.tags.clone())
            .unwrap_or_default();
        tags.extend(b.tags.iter().cloned());
        tags
    }

    fn match_modifier(&self, base: &str, tags: &[String], modifier: &Modifier) -> Matched {
        let key: Vec<String> = modifier
            .lines
            .iter()
            .map(|l| normalize(&l.template))
            .collect();
        let affix = match modifier.kind {
            ModKind::Prefix => Some(Affix::Prefix),
            ModKind::Suffix => Some(Affix::Suffix),
            _ => None,
        };
        let data = self.data();
        let rolls_here = |m: usize| {
            data.mods[m]
                .weights
                .iter()
                .find(|w| w.tag == "default" || tags.contains(&w.tag))
                .is_some_and(|w| w.weight > 0)
        };
        let mut candidates: Vec<usize> = (0..data.mods.len())
            .filter(|&m| {
                let d = &data.mods[m];
                affix.is_none_or(|a| a == d.affix)
                    && d.text.split('\n').map(normalize).collect::<Vec<_>>() == key
            })
            .collect();
        // Prefer mods that can roll on this base (local vs global variants share text).
        if candidates.iter().any(|&m| rolls_here(m)) {
            candidates.retain(|&m| rolls_here(m));
        }
        if let Some(name) = &modifier.name {
            let named: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|&m| data.mods[m].name.as_deref() == Some(name.as_str()))
                .collect();
            if !named.is_empty() {
                candidates = named;
            }
        }
        let values: Vec<f64> = modifier
            .lines
            .iter()
            .flat_map(|l| l.values.iter().map(|r| r.value))
            .collect();
        let fits = |m: usize| -> Option<Vec<i32>> {
            let stats = &data.mods[m].stats;
            if values.len() != stats.len() {
                return None;
            }
            let ints: Vec<i32> = values.iter().map(|v| v.round() as i32).collect();
            ints.iter()
                .zip(stats)
                .all(|(v, s)| *v >= s.min && *v <= s.max)
                .then_some(ints)
        };
        let fitting: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|&m| fits(m).is_some())
            .collect();
        if !fitting.is_empty() {
            candidates = fitting;
        }
        if let Some(tier) = modifier.tier
            && candidates.len() > 1
        {
            let same: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|&m| self.tier(base, &data.mods[m].id).ok() == Some(tier))
                .collect();
            if !same.is_empty() {
                candidates = same;
            }
        }
        let values_of = |m: usize| fits(m).unwrap_or_default();
        match candidates.as_slice() {
            [] => Matched::None,
            [m] => Matched::One(*m, values_of(*m)),
            many => Matched::Many(many.to_vec(), values_of(many[0])),
        }
    }
}

enum Matched {
    None,
    One(usize, Vec<i32>),
    Many(Vec<usize>, Vec<i32>),
}

/// The base a name line is about: the base with exactly that name, else the longest base
/// name inside it on word boundaries (a magic item's name line is `Bubbling Ultimate Life
/// Flask of the Bottomless`: affixes around the base).
pub(crate) fn base_named(bases: &[crate::data::Base], name: &str) -> Option<usize> {
    if let Some(i) = bases.iter().position(|b| b.name == name) {
        return Some(i);
    }
    bases
        .iter()
        .enumerate()
        .filter(|(_, b)| contains_word(name, &b.name))
        .max_by_key(|(_, b)| b.name.len())
        .map(|(i, _)| i)
}

/// `needle` appears in `hay` on word boundaries.
fn contains_word(hay: &str, needle: &str) -> bool {
    hay.match_indices(needle).any(|(i, _)| {
        let before = hay[..i].chars().last();
        let after = hay[i + needle.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
    })
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn normalizes_numbers_and_signs() {
        assert_eq!(normalize("+68 to maximum Life"), "# to maximum Life");
        assert_eq!(normalize("+# to maximum Life"), "# to maximum Life");
        assert_eq!(normalize("#% to Fire Resistance"), "#% to Fire Resistance");
        assert_eq!(
            normalize("Adds 2 to 31 Lightning Damage"),
            "Adds # to # Lightning Damage"
        );
        assert_eq!(normalize("1.5% of Damage Leeched"), "#% of Damage Leeched");
        assert_eq!(
            normalize("-10% to Chaos Resistance"),
            "#% to Chaos Resistance"
        );
        assert_eq!(normalize("Level-Up"), "Level-Up");
    }
}
