//! Items being crafted and the item the player wants.

use serde::{Deserialize, Serialize};

use crate::data::Rarity;

/// An item as the engine sees it: a base, an item level, a rarity and modifiers from the data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// [`crate::data::Base::id`].
    pub base: String,
    pub item_level: u32,
    pub rarity: Rarity,
    #[serde(default)]
    pub mods: Vec<ItemMod>,
}

impl Item {
    /// A fresh normal item, what a crafting attempt usually starts from.
    pub fn normal(base: impl Into<String>, item_level: u32) -> Self {
        Self {
            base: base.into(),
            item_level,
            rarity: Rarity::Normal,
            mods: Vec::new(),
        }
    }
}

/// A modifier on an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemMod {
    /// [`crate::data::ModDef::id`].
    pub id: String,
    /// Rolled values, one per stat of the mod. Empty = the lowest roll of each stat.
    #[serde(default)]
    pub values: Vec<i32>,
    /// Fractured mods are never removed.
    #[serde(default)]
    pub fractured: bool,
    /// Added by desecration (counts toward the desecrated limit whatever the mod is).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desecrated: bool,
}

/// The item the player wants: a base and the modifiers it must have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// [`crate::data::Base::id`].
    pub base: String,
    /// All must be met, each by a modifier on the item.
    pub requirements: Vec<Requirement>,
}

/// One slot of the wanted item: a mod of `group`, optionally with a minimum tier and value,
/// or of any of the `or` alternatives (a broadened target: "any elemental resistance").
/// A requirement without `or` is the plain single mod; "at least N of these" is N identical
/// requirements, and each mod of the item fills at most one of them (a matching, never
/// counted twice).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    /// Exclusivity group of the mod (any tier of it, unless `max_tier` is set).
    pub group: String,
    /// Tier 1 is the best: `Some(2)` accepts tiers 1 and 2.
    #[serde(default)]
    pub max_tier: Option<u32>,
    /// Stat `min_value` applies to; `None` = the mod's first stat.
    #[serde(default)]
    pub stat: Option<String>,
    /// Lowest acceptable rolled value of `stat`.
    #[serde(default)]
    pub min_value: Option<i32>,
    /// How the guide names it; `None` = built from the mod text in the data.
    #[serde(default)]
    pub label: Option<String>,
    /// Other mods that fill the same slot (each with its own tier and value limits).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub or: Vec<Alternative>,
    /// The slot comes from a broadened group (even one that kept a single alternative): the
    /// target then counts every mod for one slot only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grouped: bool,
}

/// A mod that may fill a [`Requirement`] besides its own `group`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub group: String,
    #[serde(default)]
    pub max_tier: Option<u32>,
    #[serde(default)]
    pub stat: Option<String>,
    #[serde(default)]
    pub min_value: Option<i32>,
}

impl Requirement {
    /// Every mod that fills the slot: the requirement's own, then the `or` ones.
    pub fn alternatives(&self) -> impl Iterator<Item = Alternative> + '_ {
        std::iter::once(Alternative {
            group: self.group.clone(),
            max_tier: self.max_tier,
            stat: self.stat.clone(),
            min_value: self.min_value,
        })
        .chain(self.or.iter().cloned())
    }

    /// A slot any of `alternatives` fills (the first is the requirement's own).
    pub fn any_of(alternatives: Vec<Alternative>, label: Option<String>) -> Option<Self> {
        let mut it = alternatives.into_iter();
        let first = it.next()?;
        Some(Self {
            group: first.group,
            max_tier: first.max_tier,
            stat: first.stat,
            min_value: first.min_value,
            label,
            or: it.collect(),
            grouped: false,
        })
    }

    /// True when more than one mod fills the slot.
    pub fn is_broad(&self) -> bool {
        !self.or.is_empty()
    }

    pub fn group(group: impl Into<String>) -> Self {
        Self {
            group: group.into(),
            max_tier: None,
            stat: None,
            min_value: None,
            label: None,
            or: Vec::new(),
            grouped: false,
        }
    }

    pub fn max_tier(mut self, tier: u32) -> Self {
        self.max_tier = Some(tier);
        self
    }

    pub fn min_value(mut self, value: i32) -> Self {
        self.min_value = Some(value);
        self
    }
}
