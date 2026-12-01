//! The engine: validated data, the eligible mod pool and what one use of a method does.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

use serde::Serialize;

use crate::data::{
    Affix, CostItem, Dataset, Effect, MethodDef, ModKind, OmenDef, OmenModifier, OmenOn, Rarity,
    RarityLimits, Requires, SCHEMA_VERSION,
};
use crate::rng::Rng;
use crate::target::{Item, ItemMod, Requirement, Target};
use crate::weights::{Confidence, DataWeights, Weight, WeightSource};

/// Why something could not be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The dataset breaks a rule (message says which).
    InvalidData(String),
    /// An id that is not in the data.
    Unknown { kind: &'static str, id: String },
    /// The item can't exist under the data's rules (message says why).
    InvalidItem(String),
    /// The strategy is too big to evaluate exactly; use the simulation.
    TooLarge,
    /// The strategy breaks a rule (message says which).
    InvalidStrategy(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidData(msg) => write!(f, "invalid crafting data: {msg}"),
            Error::Unknown { kind, id } => write!(f, "unknown {kind} `{id}`"),
            Error::InvalidItem(msg) => write!(f, "invalid item: {msg}"),
            Error::TooLarge => write!(f, "too many item states to evaluate exactly"),
            Error::InvalidStrategy(msg) => write!(f, "invalid strategy: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

/// Why a method can't be used on an item right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocked {
    /// The item's rarity is not one the method accepts.
    Rarity,
    /// No room for another prefix or suffix.
    NoFreeAffix,
    /// Not enough removable mods.
    NotEnoughMods,
    /// The method has no guaranteed mod for this kind of item.
    NoGuaranteedMod,
    /// The item already has a mod of the guaranteed mod's group.
    GuaranteedTaken,
    /// The method would not change the item (e.g. no mod can roll).
    NothingToDo,
    /// The item already has as many crafted or desecrated mods as the data allows.
    Limit,
    /// The item level is above what the method accepts.
    ItemLevel,
    /// The method is not for this kind of item (bones by class).
    ItemClass,
    /// Too many fractured mods, or too few mods in total.
    ModCount,
}

/// The chance of one mod, by id.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModChance {
    pub id: String,
    pub probability: f64,
    /// For one random pick ([`Engine::pool`]): what the chance rests on. `None` for chances
    /// that combine several picks.
    pub confidence: Option<Confidence>,
}

/// What one use of a method does to an item.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepChance {
    pub method: String,
    pub name: String,
    /// Set when the method can't be used; the other fields are then empty.
    pub blocked: Option<Blocked>,
    /// Chance the item meets the target right after this use (when a target was given).
    pub p_hit: Option<f64>,
    /// Chance each mod is on the item after the use and was not before, highest first.
    pub added: Vec<ModChance>,
    /// False when the outcomes were too many to list and the chances come from
    /// [`STEP_SAMPLES`] seeded random draws instead.
    pub exact: bool,
}

/// Validated, indexed crafting data.
#[derive(Debug, Clone)]
pub struct Engine {
    data: Dataset,
    weights: Arc<dyn WeightSource>,
    groups: HashMap<String, u32>,
    base_index: HashMap<String, usize>,
    mod_index: HashMap<String, usize>,
    method_index: HashMap<String, usize>,
    pub(crate) mods: Vec<CMod>,
    pub(crate) methods: Vec<CMethod>,
    /// Every method: the data's, then one per (method, omen) pair.
    defs: Vec<MethodDef>,
    /// For the omen pairs: (method, omen) indices, by method index.
    variant_of: Vec<Option<(usize, usize)>>,
    /// Class tags + base tags, per base.
    base_tags: Vec<Vec<String>>,
    /// Affix caps, per base (the class's, else the dataset's).
    base_caps: Vec<RarityLimits>,
    /// Per base, whether each method is excluded for its class (`ItemClass::excluded_methods`).
    base_excluded: Vec<std::sync::Arc<Vec<bool>>>,
}

#[derive(Debug, Clone)]
pub(crate) struct CMod {
    pub(crate) affix: Affix,
    pub(crate) kind: ModKind,
    pub(crate) tags: Vec<String>,
    pub(crate) groups: Vec<u32>,
    pub(crate) tier: u32,
    pub(crate) level: u32,
    pub(crate) ranges: Vec<(i32, i32)>,
}

#[derive(Debug, Clone)]
pub(crate) struct CMethod {
    pub(crate) requires: Requires,
    pub(crate) effects: Vec<CEffect>,
}

#[derive(Debug, Clone)]
pub(crate) enum CEffect {
    SetRarity(Rarity),
    AddRandom {
        count: u32,
        min_level: u32,
        affix: Option<Affix>,
    },
    RemoveRandom(u32, Option<Affix>),
    RerollValues,
    AddGuaranteed(Vec<(Vec<String>, usize)>),
    /// A random addition with more than the plain options (another pool, a tag filter,
    /// options to choose from, making room, filling one side first). The lumped model
    /// doesn't follow these; strategies using them are evaluated on concrete items.
    AddSpecial(AddC),
    /// A removal of the lowest-level mod, or of one kind only.
    RemoveSpecial(RemoveC),
    Fracture,
    Foresee,
}

#[derive(Debug, Clone)]
pub(crate) struct AddC {
    pub(crate) count: u32,
    pub(crate) min_level: u32,
    pub(crate) affix: Option<Affix>,
    pub(crate) pool: ModKind,
    pub(crate) tag: Option<String>,
    /// Options shown (1 = plain random addition).
    pub(crate) choose: u32,
    /// Extra rounds of options when none helps the target.
    pub(crate) rerolls: u32,
    pub(crate) make_room: bool,
    pub(crate) fill_first: Option<Affix>,
    /// Draw from the regular pool too (desecration revealing regular mods).
    pub(crate) with_regular: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct RemoveC {
    pub(crate) count: u32,
    pub(crate) affix: Option<Affix>,
    pub(crate) kind: Option<ModKind>,
    pub(crate) lowest_level: bool,
}

/// What stays fixed during a craft: the base, its tags and item level.
#[derive(Debug, Clone)]
pub(crate) struct Ctx {
    pub(crate) tags: Vec<String>,
    /// Per method, whether the base's class can't use it.
    pub(crate) excluded: std::sync::Arc<Vec<bool>>,
    pub(crate) caps: RarityLimits,
    pub(crate) item_level: u32,
    /// Desecrated mods that can roll here, with their weight (a pool of their own).
    pub(crate) special: Vec<(usize, Weight)>,
    /// Tier of every mod on this base (1 = best), see [`rank_tiers`].
    pub(crate) tiers: Vec<u32>,
    /// Mods that can roll on this base at this item level, with their weight.
    pub(crate) rollable: Vec<(usize, Weight)>,
    /// Running sum of `rollable` weights, for sampling.
    cum: Vec<f64>,
}

/// The changing part of an item. Mods are kept sorted, so equal items hash equal.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct State {
    pub(crate) rarity: Rarity,
    pub(crate) mods: Vec<Inst>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Inst {
    pub(crate) m: usize,
    pub(crate) vals: Vec<i32>,
    pub(crate) fractured: bool,
    /// Added by desecration: counts as a desecrated mod whatever pool it came from.
    pub(crate) desecrated: bool,
}

/// Which slots can be filled when each mod fills at most one of the `exclusive` ones (the
/// broadened slots of a target): the first slots a maximum matching can fill, in index
/// order. `masks[k]` has the slots mod `k` could fill. Every other bit is set when any mod
/// could fill it, as before (a hybrid mod meets two plain requirements).
pub(crate) fn assign_slots(masks: &[u64], exclusive: u64) -> u64 {
    let plain = masks.iter().fold(0, |acc, m| acc | (m & !exclusive));
    // No two mods compete for an exclusive slot: nothing to assign.
    let mut seen = 0u64;
    let mut clash = false;
    for m in masks {
        clash |= seen & m & exclusive != 0 || (m & exclusive).count_ones() > 1;
        seen |= m & exclusive;
    }
    if !clash {
        return seen | plain;
    }
    fn fill(slot: usize, masks: &[u64], owner: &mut [Option<usize>], tried: &mut [bool]) -> bool {
        for (k, m) in masks.iter().enumerate() {
            if m & (1 << slot) == 0 || tried[k] {
                continue;
            }
            tried[k] = true;
            if owner[k].is_none_or(|o| fill(o, masks, owner, tried)) {
                owner[k] = Some(slot);
                return true;
            }
        }
        false
    }
    let masks: Vec<u64> = masks.iter().map(|m| m & exclusive).collect();
    let mut owner: Vec<Option<usize>> = vec![None; masks.len()];
    let mut met = 0u64;
    for slot in (0..64).filter(|s| seen & (1u64 << s) != 0) {
        let mut tried = vec![false; masks.len()];
        if fill(slot, &masks, &mut owner, &mut tried) {
            met |= 1 << slot;
        }
    }
    met | plain
}

/// A requirement with its groups resolved.
#[derive(Debug, Clone)]
pub(crate) struct ReqC {
    /// The mods that fill the slot (one for a plain requirement).
    pub(crate) alts: Vec<AltC>,
    /// The side the groups' mods are on, when they all agree.
    pub(crate) affix: Option<Affix>,
    /// The slot comes from a broadened group.
    pub(crate) grouped: bool,
}

/// One mod a requirement accepts, with its group resolved.
#[derive(Debug, Clone)]
pub(crate) struct AltC {
    pub(crate) group: u32,
    pub(crate) max_tier: Option<u32>,
    pub(crate) stat: Option<String>,
    pub(crate) min_value: Option<i32>,
}

/// Bits of the target's slots (`..n_target`) filled by different mods: all of them when any
/// is broadened (a mod then counts for one slot only, whichever kind), none otherwise (a
/// hybrid mod meeting two plain requirements meets both, as it always did).
pub(crate) fn exclusive_slots(reqs: &[ReqC], n_target: usize) -> u64 {
    let n = n_target.min(64);
    if reqs.iter().take(n).any(|r| r.alts.len() > 1 || r.grouped) {
        if n == 64 { u64::MAX } else { (1u64 << n) - 1 }
    } else {
        0
    }
}

impl ReqC {
    /// Some alternative reads a rolled value.
    pub(crate) fn reads_value(&self) -> bool {
        self.alts.iter().any(|a| a.min_value.is_some())
    }
}

/// For the exact evaluators: the value outcomes worth telling apart for each mod. Each mod's
/// roll range is cut at every threshold some requirement checks, and each piece is one outcome
/// (its lowest value stands for all of it, with the piece's share of the range as probability).
pub(crate) struct RollSplit {
    per_mod: Vec<Vec<(Vec<i32>, f64)>>,
}

impl RollSplit {
    pub(crate) fn of(&self, m: usize) -> &[(Vec<i32>, f64)] {
        &self.per_mod[m]
    }
}

pub(crate) type Dist = Vec<(State, f64)>;

/// Most outcomes one exact step may produce before giving up (alchemy on a real pool would
/// otherwise need hundreds of millions).
pub(crate) const MAX_STEP_OUTCOMES: usize = 100_000;

/// Samples [`Engine::step`] draws when the exact distribution is too large.
const STEP_SAMPLES: u32 = 10_000;

/// Why an exact step produced no distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ApplyError {
    Blocked(Blocked),
    TooLarge,
}

impl Engine {
    /// Validates and indexes a dataset.
    pub fn new(data: Dataset) -> Result<Self, Error> {
        let bad = |msg: String| Err(Error::InvalidData(msg));
        if data.schema_version != SCHEMA_VERSION {
            return bad(format!(
                "schema_version {} (this build reads {SCHEMA_VERSION})",
                data.schema_version
            ));
        }
        if data.source.trim().is_empty() || data.league.trim().is_empty() {
            return bad("`source` and `league` must say where the data came from".into());
        }

        let class_index = index(data.classes.iter().map(|c| c.id.as_str()), "class")?;
        let base_index = index(data.bases.iter().map(|b| b.id.as_str()), "base")?;
        let mod_index = index(data.mods.iter().map(|m| m.id.as_str()), "mod")?;
        let method_index = index(data.methods.iter().map(|m| m.id.as_str()), "method")?;

        let mut base_tags = Vec::with_capacity(data.bases.len());
        let mut base_caps = Vec::with_capacity(data.bases.len());
        let mut base_excluded_classes: Vec<usize> = Vec::with_capacity(data.bases.len());
        for base in &data.bases {
            let Some(&class) = class_index.get(&base.class) else {
                return bad(format!(
                    "base `{}`: unknown class `{}`",
                    base.id, base.class
                ));
            };
            let mut tags = data.classes[class].tags.clone();
            tags.extend(base.tags.iter().cloned());
            base_tags.push(tags);
            base_caps.push(data.classes[class].rarities.unwrap_or(data.rarities));
            base_excluded_classes.push(class);
        }

        let mut groups: HashMap<String, u32> = HashMap::new();
        let mut mods = Vec::with_capacity(data.mods.len());
        for m in &data.mods {
            if m.groups.is_empty() {
                return bad(format!("mod `{}`: no group", m.id));
            }
            if m.tier == 0 {
                return bad(format!("mod `{}`: tier starts at 1", m.id));
            }
            let mut ranges = Vec::with_capacity(m.stats.len());
            for (i, s) in m.stats.iter().enumerate() {
                if s.min > s.max {
                    return bad(format!("mod `{}`: stat `{}` has min > max", m.id, s.id));
                }
                if s.max
                    .checked_sub(s.min)
                    .and_then(|d| d.checked_add(1))
                    .is_none()
                {
                    return bad(format!("mod `{}`: stat `{}` range is too wide", m.id, s.id));
                }
                if m.stats[..i].iter().any(|o| o.id == s.id) {
                    return bad(format!("mod `{}`: stat `{}` listed twice", m.id, s.id));
                }
                ranges.push((s.min, s.max));
            }
            if m.weights.iter().any(|w| w.tag.trim().is_empty()) {
                return bad(format!("mod `{}`: empty weight tag", m.id));
            }
            let mut ids = Vec::with_capacity(m.groups.len());
            for g in &m.groups {
                let next = groups.len() as u32;
                let id = *groups.entry(g.clone()).or_insert(next);
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            mods.push(CMod {
                affix: m.affix,
                kind: m.kind,
                tags: m.tags.clone(),
                groups: ids,
                tier: m.tier,
                level: m.level,
                ranges,
            });
        }

        let mut methods = Vec::with_capacity(data.methods.len());
        for method in &data.methods {
            methods.push(CMethod {
                requires: method.requires.clone(),
                effects: compile_method(method, &mod_index)?,
            });
        }
        let mut defs = data.methods.clone();
        let mut variant_of = vec![None; defs.len()];
        let mut omen_ids = HashMap::new();
        for (oi, omen) in data.omens.iter().enumerate() {
            if omen.id.trim().is_empty() || omen.id.contains('+') {
                return bad(format!("omen #{oi}: id empty or containing `+`"));
            }
            if omen_ids.insert(omen.id.clone(), oi).is_some() {
                return bad(format!("duplicate omen id `{}`", omen.id));
            }
            if omen.applies_to.is_empty() || omen.modifiers.is_empty() {
                return bad(format!(
                    "omen `{}`: needs `applies_to` and `modifiers`",
                    omen.id
                ));
            }
            for target in &omen.applies_to {
                let Some(&mi) = method_index.get(target) else {
                    return bad(format!("omen `{}`: unknown method `{target}`", omen.id));
                };
                let effects = with_omen(&methods[mi].effects, omen).map_err(|msg| {
                    Error::InvalidData(format!("omen `{}` on `{target}`: {msg}", omen.id))
                })?;
                defs.push(omen_def(&data.methods[mi], omen));
                variant_of.push(Some((mi, oi)));
                methods.push(CMethod {
                    requires: methods[mi].requires.clone(),
                    effects,
                });
            }
        }
        let mut method_index = method_index;
        for (i, d) in defs.iter().enumerate().skip(data.methods.len()) {
            if method_index.insert(d.id.clone(), i).is_some() {
                return bad(format!("duplicate method id `{}`", d.id));
            }
        }

        // Methods a class can't use, by method id (an omen variant follows its method).
        let mut by_class: HashMap<usize, Arc<Vec<bool>>> = HashMap::new();
        let mut base_excluded = Vec::with_capacity(base_excluded_classes.len());
        for class in base_excluded_classes {
            let list = by_class.entry(class).or_insert_with(|| {
                let names = &data.classes[class].excluded_methods;
                Arc::new(
                    defs.iter()
                        .map(|d| {
                            names.iter().any(|n| {
                                d.id == *n
                                    || d.id
                                        .strip_prefix(n.as_str())
                                        .is_some_and(|r| r.starts_with('+'))
                            })
                        })
                        .collect(),
                )
            });
            base_excluded.push(list.clone());
        }

        Ok(Self {
            data,
            weights: Arc::new(DataWeights),
            groups,
            base_index,
            mod_index,
            method_index,
            mods,
            methods,
            defs,
            variant_of,
            base_tags,
            base_caps,
            base_excluded,
        })
    }

    /// Parses and validates the JSON form of a [`Dataset`].
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let data = Dataset::from_json(json).map_err(|e| Error::InvalidData(e.to_string()))?;
        Self::new(data)
    }

    pub fn data(&self) -> &Dataset {
        &self.data
    }

    /// Where the current weights come from.
    pub fn weights_origin(&self) -> crate::weights::WeightsOrigin {
        self.weights.origin()
    }

    /// Every method: the data's, in order, then one per (method, omen) pair (id
    /// `"<method>+<omen>"`, name `"<method name> + <omen name>"`, cost of both).
    pub fn methods(&self) -> &[MethodDef] {
        &self.defs
    }

    /// The (method, omen) pairs built on `method`: the omen and the pair's method id.
    pub fn omen_variants(&self, method: &str) -> Vec<(&OmenDef, &str)> {
        let Ok(mi) = self.method(method) else {
            return Vec::new();
        };
        self.variant_of
            .iter()
            .enumerate()
            .filter_map(|(i, v)| match v {
                Some((m, o)) if *m == mi => Some((&self.data.omens[*o], self.defs[i].id.as_str())),
                _ => None,
            })
            .collect()
    }

    /// Class tags plus base tags of a base.
    pub fn base_tags(&self, base: &str) -> Result<&[String], Error> {
        Ok(&self.base_tags[self.base(base)?])
    }

    /// Whether `method` can ever be used on an item of `base`: the class can hold the rarity
    /// it needs and the rarity it makes (flasks and charms never reach rare), and the item
    /// kind matches (`any_tag`). Planners offer only such methods.
    pub fn usable_on(&self, base: &str, method: &str) -> bool {
        let (Ok(b), Ok(mi)) = (self.base(base), self.method(method)) else {
            return false;
        };
        let caps = self.base_caps[b];
        let holds = |r: Rarity| {
            r == Rarity::Normal || {
                let c = caps.get(r);
                c.prefixes + c.suffixes > 0
            }
        };
        let def = &self.methods[mi];
        let req = &def.requires;
        !self.base_excluded[b][mi]
            && (req.rarity.is_empty() || req.rarity.iter().any(|r| holds(*r)))
            && (req.any_tag.is_empty() || req.any_tag.iter().any(|t| self.base_tags[b].contains(t)))
            && def
                .effects
                .iter()
                .all(|e| !matches!(e, CEffect::SetRarity(r) if !holds(*r)))
    }

    /// The spawn tag a family of mods rolls under when a rune or soul core grants it ("Can roll
    /// Marksman modifiers"), read from the data: a mod whose id is `<Family>Influence…` and
    /// whose weight is on a tag that no base or class has. The family matches by name without
    /// case, or by prefix either way (`Berserker` / `Berserk`). `None` when the data has no
    /// such family (the rune effect is then not planned).
    pub fn influence_tag(&self, family: &str) -> Option<&str> {
        let want = family.trim().to_ascii_lowercase();
        if want.is_empty() {
            return None;
        }
        let owned: std::collections::HashSet<&str> = self
            .base_tags
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        self.data.mods.iter().find_map(|m| {
            let name = m.id[..m.id.find("Influence")?].to_ascii_lowercase();
            let same = name == want
                || (name.len() >= 4 && want.starts_with(&name))
                || (want.len() >= 4 && name.starts_with(&want));
            if !same {
                return None;
            }
            m.weights
                .iter()
                .find(|w| w.weight > 0 && w.tag != "default" && !owned.contains(w.tag.as_str()))
                .map(|w| w.tag.as_str())
        })
    }

    /// The families a rune can let roll (`<Family>` of the data's `<Family>Influence…` mods with
    /// a granted tag), by name.
    pub fn influence_families(&self) -> Vec<String> {
        let owned: std::collections::HashSet<&str> = self
            .base_tags
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        let mut out: Vec<String> = self
            .data
            .mods
            .iter()
            .filter_map(|m| {
                let name = &m.id[..m.id.find("Influence")?];
                m.weights
                    .iter()
                    .any(|w| w.weight > 0 && w.tag != "default" && !owned.contains(w.tag.as_str()))
                    .then(|| name.to_string())
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The engine for one item whose runes change what its base can hold: `tags` join the
    /// base's tags (mods weighted on them roll) and the rare caps move by `prefixes` and
    /// `suffixes`. The effects live in the engine, not in the item, so no method removes them.
    pub fn with_base_effects(
        &self,
        base: &str,
        tags: &[String],
        prefixes: i32,
        suffixes: i32,
    ) -> Result<Engine, Error> {
        let i = self.base(base)?;
        let mut out = self.clone();
        for t in tags {
            if !out.base_tags[i].contains(t) {
                out.base_tags[i].push(t.clone());
            }
        }
        let rare = &mut out.base_caps[i].rare;
        let moved = |cap: u32, by: i32| {
            (i64::from(cap) + i64::from(by)).clamp(0, i64::from(u32::MAX)) as u32
        };
        rare.prefixes = moved(rare.prefixes, prefixes);
        rare.suffixes = moved(rare.suffixes, suffixes);
        Ok(out)
    }

    /// Affix caps of a base (its class's when the class overrides the dataset's).
    pub fn caps(&self, base: &str) -> Result<RarityLimits, Error> {
        Ok(self.base_caps[self.base(base)?])
    }

    /// The side a mod group is on, when all its mods agree.
    pub fn group_affix(&self, group: &str) -> Option<Affix> {
        let mut sides = self
            .data
            .mods
            .iter()
            .filter(|m| m.groups.iter().any(|g| g == group))
            .map(|m| m.affix);
        let first = sides.next()?;
        sides.all(|a| a == first).then_some(first)
    }

    /// Uses `weights` for every chance from now on (default: [`DataWeights`]).
    pub fn with_weights(mut self, weights: Arc<dyn WeightSource>) -> Self {
        self.weights = weights;
        self
    }

    /// The mods the next random addition can pick on `item`, with their chances.
    pub fn pool(&self, item: &Item, min_mod_level: u32) -> Result<Vec<ModChance>, Error> {
        let (ctx, st) = self.load(item)?;
        let pool = self.pool_of(&ctx, &st, min_mod_level, None);
        Ok(self.chances(&pool))
    }

    /// The pool of `method`'s first random addition on `item` (after the rarity changes
    /// before it; for methods that remove first, the pool before the removal). Empty when the
    /// method adds nothing at random.
    pub fn pool_for(&self, item: &Item, method: &str) -> Result<Vec<ModChance>, Error> {
        let (ctx, mut st) = self.load(item)?;
        let mi = self.method(method)?;
        for e in &self.methods[mi].effects {
            match e {
                CEffect::SetRarity(r) => st.rarity = *r,
                CEffect::AddRandom {
                    min_level, affix, ..
                } => {
                    let pool = self.pool_of(&ctx, &st, *min_level, *affix);
                    return Ok(self.chances(&pool));
                }
                CEffect::AddSpecial(a) => {
                    let pool = self.add_pool(&ctx, &st, a);
                    return Ok(self.chances(&pool));
                }
                _ => {}
            }
        }
        Ok(Vec::new())
    }

    fn chances(&self, pool: &[(usize, Weight)]) -> Vec<ModChance> {
        let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
        let weights: Vec<Weight> = pool.iter().map(|(_, w)| *w).collect();
        let mut out: Vec<ModChance> = pool
            .iter()
            .map(|&(m, w)| ModChance {
                id: self.data.mods[m].id.clone(),
                probability: w.value / total,
                confidence: Some(Confidence::of(w.value, &weights)),
            })
            .collect();
        sort_chances(&mut out);
        out
    }

    /// Exact outcome of one use of `method` on `item`.
    pub fn step(
        &self,
        item: &Item,
        method: &str,
        target: Option<&Target>,
    ) -> Result<StepChance, Error> {
        let (ctx, st) = self.load(item)?;
        let mi = self.method(method)?;
        let reqs = match target {
            Some(t) => self.target_reqs(item, t)?,
            None => Vec::new(),
        };
        let split = self.roll_split(&ctx, &reqs);
        let def = &self.defs[mi];
        let mut out = StepChance {
            method: def.id.clone(),
            name: def.name.clone(),
            blocked: None,
            p_hit: None,
            added: Vec::new(),
            exact: true,
        };
        let dist = match self.apply_exact(&ctx, &st, mi, &split, None, &reqs) {
            Ok(d) => d,
            Err(ApplyError::Blocked(b)) => {
                out.blocked = Some(b);
                return Ok(out);
            }
            Err(ApplyError::TooLarge) => {
                // Too many outcomes to list: estimate from seeded draws instead.
                out.exact = false;
                let mut rng = Rng::new(0x57E9);
                let w = 1.0 / f64::from(STEP_SAMPLES);
                let mut sampled: Dist = Vec::with_capacity(STEP_SAMPLES as usize);
                for _ in 0..STEP_SAMPLES {
                    match self.apply_sample(&ctx, &st, mi, &reqs, &mut rng) {
                        Ok(s) => sampled.push((s, w)),
                        Err(b) => {
                            out.blocked = Some(b);
                            return Ok(out);
                        }
                    }
                }
                sampled
            }
        };
        if target.is_some() {
            out.p_hit = Some(
                dist.iter()
                    .filter(|(s, _)| self.all_met(&ctx, &reqs, s))
                    .map(|(_, p)| p)
                    .sum(),
            );
        }
        let before: Vec<usize> = st.mods.iter().map(|i| i.m).collect();
        let mut added: HashMap<usize, f64> = HashMap::new();
        for (s, p) in &dist {
            for inst in &s.mods {
                if !before.contains(&inst.m) {
                    *added.entry(inst.m).or_default() += p;
                }
            }
        }
        out.added = added
            .into_iter()
            .map(|(m, p)| ModChance {
                id: self.data.mods[m].id.clone(),
                probability: p,
                confidence: None,
            })
            .collect();
        sort_chances(&mut out.added);
        Ok(out)
    }

    /// [`Engine::step`] for every method in the data, in data order.
    pub fn step_all(&self, item: &Item, target: Option<&Target>) -> Result<Vec<StepChance>, Error> {
        self.defs
            .iter()
            .map(|m| self.step(item, &m.id, target))
            .collect()
    }

    // ----- internals shared with the evaluators -----

    pub(crate) fn method(&self, id: &str) -> Result<usize, Error> {
        self.method_index
            .get(id)
            .copied()
            .ok_or_else(|| Error::Unknown {
                kind: "method",
                id: id.to_string(),
            })
    }

    pub(crate) fn mod_pos(&self, id: &str) -> Option<usize> {
        self.mod_index.get(id).copied()
    }

    pub(crate) fn base(&self, id: &str) -> Result<usize, Error> {
        self.base_index
            .get(id)
            .copied()
            .ok_or_else(|| Error::Unknown {
                kind: "base",
                id: id.to_string(),
            })
    }

    /// Data weight of mod `m` for these tags (first matching entry).
    fn data_weight(&self, m: usize, tags: &[String]) -> u32 {
        self.data.mods[m]
            .weights
            .iter()
            .find(|w| w.tag == "default" || tags.contains(&w.tag))
            .map_or(0, |w| w.weight)
    }

    /// Tier of every mod on `base` (1 = best), by mod id.
    pub(crate) fn base_tiers(&self, base: &str) -> Result<HashMap<String, u32>, Error> {
        let (ctx, _) = self.load(&Item::normal(base, 1))?;
        Ok(self
            .data
            .mods
            .iter()
            .zip(&ctx.tiers)
            .map(|(m, t)| (m.id.clone(), *t))
            .collect())
    }

    /// Tier of mod `id` on base `base`, 1 = best (see [`crate::data::ModDef::tier`]).
    pub fn tier(&self, base: &str, id: &str) -> Result<u32, Error> {
        let (ctx, _) = self.load(&Item::normal(base, 1))?;
        let m = *self.mod_index.get(id).ok_or_else(|| Error::Unknown {
            kind: "mod",
            id: id.to_string(),
        })?;
        Ok(ctx.tiers[m])
    }

    pub(crate) fn rarity_limit(&self, ctx: &Ctx, rarity: Rarity, affix: Affix) -> u32 {
        ctx.caps.get(rarity).of(affix)
    }

    /// Checks an item against the data and splits it into the fixed and the changing part.
    pub(crate) fn load(&self, item: &Item) -> Result<(Ctx, State), Error> {
        let base = self.base(&item.base)?;
        let tags = self.base_tags[base].clone();
        // Mods that can roll on the base at any item level, then those this item level allows.
        let on_base: Vec<(usize, u32)> = (0..self.mods.len())
            .filter_map(|i| {
                let w = self.data_weight(i, &tags);
                (w > 0).then_some((i, w))
            })
            .collect();
        let all: Vec<(usize, Weight)> = on_base
            .iter()
            .filter(|(i, _)| self.mods[*i].level <= item.item_level)
            .filter_map(|&(i, w)| {
                let weight = self.weights.weight(&self.data.mods[i], w);
                (weight.value.is_finite() && weight.value > 0.0).then_some((i, weight))
            })
            .collect();
        // Regular mods are the random pool; desecrated ones have their own (crafted mods are
        // never random).
        let (rollable, special): (Vec<_>, Vec<_>) = all
            .into_iter()
            .filter(|(i, _)| self.mods[*i].kind != ModKind::Crafted)
            .partition(|(i, _)| self.mods[*i].kind == ModKind::Regular);
        let on_base: Vec<usize> = on_base.into_iter().map(|(i, _)| i).collect();
        let tiers = rank_tiers(&self.mods, &on_base);
        let mut acc = 0.0;
        let cum = rollable
            .iter()
            .map(|(_, w): &(usize, Weight)| {
                acc += w.value;
                acc
            })
            .collect();
        let ctx = Ctx {
            tags,
            excluded: self.base_excluded[base].clone(),
            caps: self.base_caps[base],
            item_level: item.item_level,
            special,
            tiers,
            rollable,
            cum,
        };

        let mut mods = Vec::with_capacity(item.mods.len());
        for im in &item.mods {
            mods.push(self.inst(im)?);
        }
        mods.sort();
        let st = State {
            rarity: item.rarity,
            mods,
        };
        for affix in [Affix::Prefix, Affix::Suffix] {
            let n = self.count(&st, affix);
            let cap = self.rarity_limit(&ctx, st.rarity, affix);
            if n > cap {
                return Err(Error::InvalidItem(format!(
                    "{n} {}es on a {} item (at most {cap})",
                    affix.label(),
                    st.rarity.label()
                )));
            }
        }
        for (i, a) in st.mods.iter().enumerate() {
            for b in &st.mods[..i] {
                if self.mods[a.m]
                    .groups
                    .iter()
                    .any(|g| self.mods[b.m].groups.contains(g))
                {
                    return Err(Error::InvalidItem(format!(
                        "`{}` and `{}` share a mod group",
                        self.data.mods[b.m].id, self.data.mods[a.m].id
                    )));
                }
            }
        }
        Ok((ctx, st))
    }

    fn inst(&self, im: &ItemMod) -> Result<Inst, Error> {
        let m = *self.mod_index.get(&im.id).ok_or_else(|| Error::Unknown {
            kind: "mod",
            id: im.id.clone(),
        })?;
        let ranges = &self.mods[m].ranges;
        let vals = if im.values.is_empty() {
            ranges.iter().map(|r| r.0).collect()
        } else if im.values.len() == ranges.len() {
            if let Some((v, (lo, hi))) = im
                .values
                .iter()
                .zip(ranges)
                .find(|(v, (lo, hi))| *v < lo || *v > hi)
            {
                return Err(Error::InvalidItem(format!(
                    "`{}` has value {v}, outside {lo}..={hi}",
                    im.id
                )));
            }
            im.values.clone()
        } else {
            return Err(Error::InvalidItem(format!(
                "`{}` has {} values, the data has {} stats",
                im.id,
                im.values.len(),
                ranges.len()
            )));
        };
        Ok(Inst {
            m,
            vals,
            fractured: im.fractured,
            desecrated: im.desecrated,
        })
    }

    pub(crate) fn requirement(&self, r: &Requirement) -> Result<ReqC, Error> {
        let mut alts = Vec::new();
        let mut affix: Option<Option<Affix>> = None;
        for a in r.alternatives() {
            let group = *self.groups.get(&a.group).ok_or_else(|| Error::Unknown {
                kind: "mod group",
                id: a.group.clone(),
            })?;
            let side = self.group_affix(&a.group);
            affix = Some(match affix {
                None => side,
                Some(prev) if prev == side => prev,
                Some(_) => None,
            });
            alts.push(AltC {
                group,
                max_tier: a.max_tier,
                stat: a.stat,
                min_value: a.min_value,
            });
        }
        Ok(ReqC {
            alts,
            affix: affix.flatten(),
            grouped: r.grouped,
        })
    }

    pub(crate) fn target_reqs(&self, item: &Item, target: &Target) -> Result<Vec<ReqC>, Error> {
        if target.base != item.base {
            return Err(Error::InvalidItem(format!(
                "the target is a `{}`, the item a `{}`",
                target.base, item.base
            )));
        }
        target
            .requirements
            .iter()
            .map(|r| self.requirement(r))
            .collect()
    }

    pub(crate) fn stat_pos(&self, m: usize, stat: Option<&str>) -> Option<usize> {
        match stat {
            None => (!self.mods[m].ranges.is_empty()).then_some(0),
            Some(id) => self.data.mods[m].stats.iter().position(|s| s.id == id),
        }
    }

    /// Group and tier match, values aside.
    /// Group and tier (on this base) match, values aside.
    pub(crate) fn req_kind_matches(&self, ctx: &Ctx, r: &ReqC, m: usize) -> bool {
        r.alts.iter().any(|a| self.alt_kind_matches(ctx, a, m))
    }

    fn alt_kind_matches(&self, ctx: &Ctx, a: &AltC, m: usize) -> bool {
        self.mods[m].groups.contains(&a.group) && a.max_tier.is_none_or(|t| ctx.tiers[m] <= t)
    }

    pub(crate) fn affix_of(&self, m: usize) -> Affix {
        self.mods[m].affix
    }

    pub(crate) fn req_met_by(&self, ctx: &Ctx, r: &ReqC, inst: &Inst) -> bool {
        r.alts
            .iter()
            .filter(|a| self.alt_kind_matches(ctx, a, inst.m))
            .any(|a| match a.min_value {
                None => true,
                Some(min) => self
                    .stat_pos(inst.m, a.stat.as_deref())
                    .is_some_and(|i| inst.vals[i] >= min),
            })
    }

    /// Bit `i` set when requirement `i` is met by some mod of `st`, each target slot
    /// (`..n_target`) filled by a different mod ([`assign_slots`]); later requirements, which
    /// conditions read on their own, are met by any mod.
    pub(crate) fn met_mask(&self, ctx: &Ctx, reqs: &[ReqC], n_target: usize, st: &State) -> u64 {
        let exclusive = exclusive_slots(reqs, n_target);
        if exclusive == 0 {
            // No broadened slot: every mod meets every requirement it matches, no allocation.
            return st.mods.iter().fold(0, |acc, i| {
                reqs.iter()
                    .enumerate()
                    .filter(|(_, r)| self.req_met_by(ctx, r, i))
                    .fold(acc, |acc, (k, _)| acc | (1 << k))
            });
        }
        let masks: Vec<u64> = st
            .mods
            .iter()
            .map(|i| {
                reqs.iter()
                    .enumerate()
                    .filter(|(_, r)| self.req_met_by(ctx, r, i))
                    .fold(0, |acc, (k, _)| acc | (1 << k))
            })
            .collect();
        assign_slots(&masks, exclusive)
    }

    pub(crate) fn req_met(&self, ctx: &Ctx, r: &ReqC, st: &State) -> bool {
        st.mods.iter().any(|i| self.req_met_by(ctx, r, i))
    }

    /// Every slot of `reqs` is filled, each by a different mod.
    pub(crate) fn all_met(&self, ctx: &Ctx, reqs: &[ReqC], st: &State) -> bool {
        let n = reqs.len();
        let full = if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        self.met_mask(ctx, reqs, n, st) == full
    }

    /// Requirements no mod could ever meet on this base (no eligible mod of the group at
    /// that tier, random or guaranteed by a method). Their index in `reqs`.
    pub(crate) fn unreachable(&self, ctx: &Ctx, reqs: &[ReqC]) -> Vec<usize> {
        let guaranteed: Vec<usize> = self
            .methods
            .iter()
            .flat_map(|m| m.effects.iter())
            .filter_map(|e| match e {
                CEffect::AddGuaranteed(list) => self.guaranteed(ctx, list),
                _ => None,
            })
            .collect();
        (0..reqs.len())
            .filter(|&i| {
                !ctx.rollable
                    .iter()
                    .chain(&ctx.special)
                    .map(|(m, _)| *m)
                    .chain(guaranteed.iter().copied())
                    .any(|m| self.req_kind_matches(ctx, &reqs[i], m))
            })
            .collect()
    }

    pub(crate) fn count(&self, st: &State, affix: Affix) -> u32 {
        st.mods
            .iter()
            .filter(|i| self.mods[i.m].affix == affix)
            .count() as u32
    }

    pub(crate) fn has_free(&self, ctx: &Ctx, st: &State, affix: Affix) -> bool {
        self.count(st, affix) < self.rarity_limit(ctx, st.rarity, affix)
    }

    fn count_kind(&self, st: &State, kind: ModKind) -> u32 {
        st.mods.iter().filter(|i| self.is_kind(i, kind)).count() as u32
    }

    /// The item has a desecrated mod (from the desecrated pool or added by desecration).
    pub(crate) fn has_desecrated(&self, st: &State) -> bool {
        self.count_kind(st, ModKind::Desecrated) > 0
    }

    /// A mod on the item is of `kind`, a regular mod added by desecration counting as
    /// desecrated.
    fn is_kind(&self, inst: &Inst, kind: ModKind) -> bool {
        self.mods[inst.m].kind == kind || (kind == ModKind::Desecrated && inst.desecrated)
    }

    pub(crate) fn at_limit(&self, st: &State, kind: ModKind) -> bool {
        self.data
            .limits
            .of(kind)
            .is_some_and(|l| self.count_kind(st, kind) >= l)
    }

    pub(crate) fn mod_kind(&self, m: usize) -> ModKind {
        self.mods[m].kind
    }

    /// A mod is useful to the player's choice when it could meet an unmet goal requirement.
    fn useful(&self, ctx: &Ctx, goal: &[ReqC], st: &State, m: usize) -> bool {
        goal.iter()
            .any(|r| self.req_kind_matches(ctx, r, m) && !self.req_met(ctx, r, st))
    }

    /// For an addition that shows `n` options (independent weighted draws), keeping the most
    /// useful (useful first, then data order), with `rerolls` new rounds while none is useful:
    /// the chance each pool entry is the one added. `n = 1, rerolls = 0` is the plain draw.
    fn choice(
        &self,
        ctx: &Ctx,
        pool: &[(usize, Weight)],
        n: u32,
        rerolls: u32,
        goal: &[ReqC],
        st: &State,
    ) -> Vec<(usize, f64)> {
        let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
        // Without a target there is nothing to choose for: the plain weighted draw.
        if (n <= 1 && rerolls == 0) || goal.is_empty() {
            return pool.iter().map(|&(m, w)| (m, w.value / total)).collect();
        }
        let mut ranked: Vec<(usize, f64, bool)> = pool
            .iter()
            .map(|&(m, w)| (m, w.value / total, self.useful(ctx, goal, st, m)))
            .collect();
        ranked.sort_by_key(|&(m, _, useful)| (!useful, m));
        // Both bounded by `MAX_EFFECT_COUNT` when the data is compiled.
        let n = n.clamp(1, MAX_EFFECT_COUNT) as i32;
        let rerolls = rerolls.min(MAX_EFFECT_COUNT);
        // tail[i] = share of the entries ranked i or worse.
        let mut tail = vec![0.0; ranked.len() + 1];
        for i in (0..ranked.len()).rev() {
            tail[i] = tail[i + 1] + ranked[i].1;
        }
        let none_useful = tail[ranked.iter().take_while(|r| r.2).count()].powi(n);
        let keep_useful: f64 = (0..=rerolls as i32).map(|k| none_useful.powi(k)).sum();
        let keep_any = none_useful.powi(rerolls as i32);
        ranked
            .iter()
            .enumerate()
            .map(|(i, &(m, _, useful))| {
                let first = tail[i].powi(n) - tail[i + 1].powi(n);
                (m, first * if useful { keep_useful } else { keep_any })
            })
            .filter(|(_, p)| *p > 0.0)
            .collect()
    }

    /// One draw of [`Engine::choice`].
    #[allow(clippy::too_many_arguments)]
    fn choice_sample(
        &self,
        ctx: &Ctx,
        pool: &[(usize, Weight)],
        n: u32,
        rerolls: u32,
        goal: &[ReqC],
        st: &State,
        rng: &mut Rng,
    ) -> usize {
        let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
        let draw = |rng: &mut Rng| {
            let mut pick = rng.unit() * total;
            for &(m, w) in pool {
                if pick < w.value {
                    return m;
                }
                pick -= w.value;
            }
            pool[pool.len() - 1].0
        };
        if goal.is_empty() {
            return draw(rng);
        }
        // At most (MAX_EFFECT_COUNT + 1) rounds of MAX_EFFECT_COUNT draws: no deadline needed.
        let (n, rerolls) = (n.clamp(1, MAX_EFFECT_COUNT), rerolls.min(MAX_EFFECT_COUNT));
        let mut round = 0;
        loop {
            let mut best: Option<(bool, usize)> = None;
            for _ in 0..n {
                let m = draw(rng);
                let key = (!self.useful(ctx, goal, st, m), m);
                if best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
            let (useless, m) = best.unwrap_or((true, pool[0].0));
            if !useless || round >= rerolls {
                return m;
            }
            round += 1;
        }
    }

    /// The pool one addition of `a` draws from, `fill_first` applied.
    fn add_pool(&self, ctx: &Ctx, st: &State, a: &AddC) -> Vec<(usize, Weight)> {
        if self.at_limit(st, a.pool) {
            return Vec::new();
        }
        let both: Vec<(usize, Weight)>;
        let list = match a.pool {
            ModKind::Regular => &ctx.rollable,
            _ if a.with_regular => {
                both = ctx.special.iter().chain(&ctx.rollable).copied().collect();
                &both
            }
            _ => &ctx.special,
        };
        let pick = |only: Option<Affix>| -> Vec<(usize, Weight)> {
            let ok = self.eligible(ctx, st, a.min_level, only);
            list.iter()
                .filter(|(m, _)| {
                    ok(*m)
                        && a.tag
                            .as_deref()
                            .is_none_or(|t| self.mods[*m].tags.iter().any(|x| x == t))
                })
                .copied()
                .collect()
        };
        if let Some(first) = a.fill_first
            && a.affix.is_none_or(|x| x == first)
            && self.has_free(ctx, st, first)
        {
            let only = pick(Some(first));
            if !only.is_empty() {
                return only;
            }
        }
        pick(a.affix)
    }

    /// Whether an addition of `a` first removes a mod to make room.
    fn needs_room(&self, ctx: &Ctx, st: &State, a: &AddC) -> bool {
        a.make_room
            && !self.has_free(ctx, st, Affix::Prefix)
            && !self.has_free(ctx, st, Affix::Suffix)
            && !self.at_limit(st, a.pool)
    }

    /// Indices of the mods an extended removal can pick (each equally likely).
    fn removable_special(&self, st: &State, r: &RemoveC) -> Vec<usize> {
        let idx: Vec<usize> = (0..st.mods.len())
            .filter(|&i| {
                let inst = &st.mods[i];
                let d = &self.mods[inst.m];
                !inst.fractured
                    && r.affix.is_none_or(|a| d.affix == a)
                    && r.kind.is_none_or(|k| self.is_kind(inst, k))
            })
            .collect();
        if !r.lowest_level {
            return idx;
        }
        let Some(low) = idx.iter().map(|&i| self.mods[st.mods[i].m].level).min() else {
            return idx;
        };
        idx.into_iter()
            .filter(|&i| self.mods[st.mods[i].m].level == low)
            .collect()
    }

    fn remove_exact(&self, s: &State, p: f64, idx: &[usize], out: &mut Dist) {
        if idx.is_empty() {
            out.push((s.clone(), p));
            return;
        }
        let q = p / idx.len() as f64;
        for &i in idx {
            let mut t = s.clone();
            t.mods.remove(i);
            out.push((t, q));
        }
    }

    fn remove_sample(s: &mut State, idx: &[usize], rng: &mut Rng) {
        if idx.is_empty() {
            return;
        }
        let i = idx[rng.below(idx.len() as u64) as usize];
        s.mods.remove(i);
    }

    /// Whether a method only foresees (Hinekora's Lock).
    pub(crate) fn foresees(&self, method: usize) -> bool {
        matches!(self.methods[method].effects.as_slice(), [CEffect::Foresee])
    }

    pub(crate) fn roll_split(&self, ctx: &Ctx, reqs: &[ReqC]) -> RollSplit {
        let per_mod = (0..self.mods.len())
            .map(|m| {
                let ranges = &self.mods[m].ranges;
                // Pieces per stat: (lowest value, probability).
                let mut per_stat: Vec<Vec<(i32, f64)>> = Vec::with_capacity(ranges.len());
                for (pos, &(lo, hi)) in ranges.iter().enumerate() {
                    let mut cuts: Vec<i32> = reqs
                        .iter()
                        .flat_map(|r| r.alts.iter())
                        .filter(|a| self.alt_kind_matches(ctx, a, m))
                        .filter(|a| self.stat_pos(m, a.stat.as_deref()) == Some(pos))
                        .filter_map(|a| a.min_value)
                        .filter(|&t| t > lo && t <= hi)
                        .collect();
                    cuts.sort_unstable();
                    cuts.dedup();
                    let span = f64::from(hi - lo + 1);
                    let mut starts = vec![lo];
                    starts.extend(cuts);
                    let pieces = starts
                        .iter()
                        .enumerate()
                        .map(|(k, &s)| {
                            let end = starts.get(k + 1).map_or(hi, |n| n - 1);
                            (s, f64::from(end - s + 1) / span)
                        })
                        .collect();
                    per_stat.push(pieces);
                }
                let mut combos: Vec<(Vec<i32>, f64)> = vec![(Vec::new(), 1.0)];
                for pieces in per_stat {
                    combos = combos
                        .into_iter()
                        .flat_map(|(vals, p)| {
                            pieces.iter().map(move |&(v, q)| {
                                let mut vals = vals.clone();
                                vals.push(v);
                                (vals, p * q)
                            })
                        })
                        .collect();
                }
                combos
            })
            .collect();
        RollSplit { per_mod }
    }

    pub(crate) fn pool_of(
        &self,
        ctx: &Ctx,
        st: &State,
        min_level: u32,
        only: Option<Affix>,
    ) -> Vec<(usize, Weight)> {
        let ok = self.eligible(ctx, st, min_level, only);
        ctx.rollable
            .iter()
            .filter(|(m, _)| ok(*m))
            .copied()
            .collect()
    }

    /// Whether mod `m` could be added to `st` now (affix free, group open, level).
    fn eligible(
        &self,
        ctx: &Ctx,
        st: &State,
        min_level: u32,
        only: Option<Affix>,
    ) -> impl Fn(usize) -> bool + '_ {
        let free = [
            self.has_free(ctx, st, Affix::Prefix),
            self.has_free(ctx, st, Affix::Suffix),
        ];
        let taken: Vec<u32> = st
            .mods
            .iter()
            .flat_map(|i| self.mods[i.m].groups.iter().copied())
            .collect();
        move |m| {
            let d = &self.mods[m];
            let slot = match d.affix {
                Affix::Prefix => 0,
                Affix::Suffix => 1,
            };
            free[slot]
                && d.level >= min_level
                && only.is_none_or(|a| a == d.affix)
                && !d.groups.iter().any(|g| taken.contains(g))
        }
    }

    /// One weighted pick from the pool, without building it.
    fn sample_pick(
        &self,
        ctx: &Ctx,
        st: &State,
        min_level: u32,
        only: Option<Affix>,
        rng: &mut Rng,
    ) -> Option<usize> {
        let ok = self.eligible(ctx, st, min_level, only);
        // Rejection: draw from every mod that can roll by weight, keep the first eligible
        // one. Exact for the eligible pool; a scan takes over when most draws are rejected.
        if let Some(&full) = ctx.cum.last() {
            for _ in 0..32 {
                let u = rng.unit() * full;
                let i = ctx.cum.partition_point(|&c| c <= u).min(ctx.cum.len() - 1);
                let m = ctx.rollable[i].0;
                if ok(m) {
                    return Some(m);
                }
            }
        }
        let total: f64 = ctx
            .rollable
            .iter()
            .filter(|(m, _)| ok(*m))
            .map(|(_, w)| w.value)
            .sum();
        if total <= 0.0 {
            return None;
        }
        let mut pick = rng.unit() * total;
        let mut last = None;
        for &(m, w) in &ctx.rollable {
            if !ok(m) {
                continue;
            }
            if pick < w.value {
                return Some(m);
            }
            pick -= w.value;
            last = Some(m);
        }
        last
    }

    pub(crate) fn group_taken(&self, st: &State, m: usize) -> bool {
        let groups = &self.mods[m].groups;
        st.mods
            .iter()
            .any(|i| self.mods[i.m].groups.iter().any(|g| groups.contains(g)))
    }

    fn removable(st: &State) -> usize {
        st.mods.iter().filter(|i| !i.fractured).count()
    }

    /// Indices of the mods a removal can pick.
    pub(crate) fn removable_idx(&self, st: &State, only: Option<Affix>) -> Vec<usize> {
        (0..st.mods.len())
            .filter(|&i| {
                let inst = &st.mods[i];
                !inst.fractured && only.is_none_or(|a| self.mods[inst.m].affix == a)
            })
            .collect()
    }

    pub(crate) fn guaranteed(&self, ctx: &Ctx, list: &[(Vec<String>, usize)]) -> Option<usize> {
        list.iter()
            .find(|(tags, _)| tags.iter().all(|t| ctx.tags.contains(t)))
            .map(|(_, m)| *m)
    }

    pub(crate) fn can_add(&self, ctx: &Ctx, st: &State, m: usize) -> bool {
        self.has_free(ctx, st, self.mods[m].affix)
            && !self.group_taken(st, m)
            && !self.at_limit(st, self.mods[m].kind)
    }

    /// Whether `method` can be used on the item (same answer for exact and sampled use).
    pub(crate) fn check(&self, ctx: &Ctx, st: &State, method: usize) -> Result<(), Blocked> {
        let def = &self.methods[method];
        let req = &def.requires;
        if ctx.excluded[method] {
            return Err(Blocked::ItemClass);
        }
        if !req.rarity.is_empty() && !req.rarity.contains(&st.rarity) {
            return Err(Blocked::Rarity);
        }
        if req.max_item_level.is_some_and(|l| ctx.item_level > l) {
            return Err(Blocked::ItemLevel);
        }
        if !req.any_tag.is_empty() && !req.any_tag.iter().any(|t| ctx.tags.contains(t)) {
            return Err(Blocked::ItemClass);
        }
        if (st.mods.len() as u32) < req.min_total_mods
            || req
                .max_fractured
                .is_some_and(|f| st.mods.iter().filter(|i| i.fractured).count() as u32 > f)
        {
            return Err(Blocked::ModCount);
        }
        if req.free_affix
            && !self.has_free(ctx, st, Affix::Prefix)
            && !self.has_free(ctx, st, Affix::Suffix)
        {
            return Err(Blocked::NoFreeAffix);
        }
        if (Self::removable(st) as u32) < req.min_mods {
            return Err(Blocked::NotEnoughMods);
        }
        // Walk the effects on a probe that only follows rarity: until something changes the
        // item, the probe is exactly the item each effect would see.
        let mut probe = State {
            rarity: st.rarity,
            mods: st.mods.clone(),
        };
        let mut changed = false;
        let mut removed = false;
        for e in &def.effects {
            match e {
                CEffect::SetRarity(r) => {
                    // A rarity the class can't hold (flasks and charms are magic-only: a rare
                    // has no affix room) is never a valid result of a method.
                    let cap = ctx.caps.get(*r);
                    if *r != Rarity::Normal && cap.prefixes == 0 && cap.suffixes == 0 {
                        return Err(Blocked::Rarity);
                    }
                    changed |= *r != probe.rarity;
                    probe.rarity = *r;
                }
                CEffect::RemoveRandom(_, only) => {
                    if !self.removable_idx(&probe, *only).is_empty() {
                        changed = true;
                        removed = true;
                    }
                }
                CEffect::AddRandom {
                    min_level, affix, ..
                } => {
                    if !changed && !self.pool_of(ctx, &probe, *min_level, *affix).is_empty() {
                        changed = true;
                    }
                }
                CEffect::RerollValues => {
                    changed |= probe
                        .mods
                        .iter()
                        .any(|i| !i.fractured && self.spans(i.m) > 1.0);
                }
                CEffect::AddGuaranteed(list) => {
                    let m = self.guaranteed(ctx, list).ok_or(Blocked::NoGuaranteedMod)?;
                    if self.group_taken(&probe, m) {
                        return Err(Blocked::GuaranteedTaken);
                    }
                    if self.at_limit(&probe, self.mods[m].kind) {
                        return Err(Blocked::Limit);
                    }
                    if !removed && !self.has_free(ctx, &probe, self.mods[m].affix) {
                        return Err(Blocked::NoFreeAffix);
                    }
                    changed = true;
                }
                CEffect::AddSpecial(a) => {
                    if a.pool != ModKind::Regular && self.at_limit(&probe, a.pool) {
                        return Err(Blocked::Limit);
                    }
                    if !changed
                        && (!self.add_pool(ctx, &probe, a).is_empty()
                            || (self.needs_room(ctx, &probe, a) && Self::removable(&probe) > 0))
                    {
                        changed = true;
                    }
                }
                CEffect::RemoveSpecial(r) => {
                    if !self.removable_special(&probe, r).is_empty() {
                        changed = true;
                        removed = true;
                    }
                }
                CEffect::Fracture => {
                    changed |= probe.mods.iter().any(|i| !i.fractured);
                }
                CEffect::Foresee => {}
            }
        }
        if changed {
            Ok(())
        } else {
            Err(Blocked::NothingToDo)
        }
    }

    /// Every outcome of one use, with its probability.
    ///
    /// With `keep`, only outcomes whose added mods are all in `keep` are followed and the rest
    /// of the probability is dropped: enough for the chance of one known result without the
    /// whole distribution. More than [`MAX_STEP_OUTCOMES`] outcomes is [`ApplyError::TooLarge`].
    pub(crate) fn apply_exact(
        &self,
        ctx: &Ctx,
        st: &State,
        method: usize,
        split: &RollSplit,
        keep: Option<&[usize]>,
        goal: &[ReqC],
    ) -> Result<Dist, ApplyError> {
        self.check(ctx, st, method).map_err(ApplyError::Blocked)?;
        let allowed = |m: usize| keep.is_none_or(|k| k.contains(&m));
        let over = |n: usize| {
            if n > MAX_STEP_OUTCOMES {
                Err(ApplyError::TooLarge)
            } else {
                Ok(())
            }
        };
        let mut dist: Dist = vec![(st.clone(), 1.0)];
        for e in &self.methods[method].effects {
            let mut next: Dist = Vec::with_capacity(dist.len());
            match e {
                CEffect::SetRarity(r) => {
                    for (mut s, p) in dist {
                        s.rarity = *r;
                        next.push((s, p));
                    }
                }
                CEffect::AddRandom {
                    count,
                    min_level,
                    affix,
                } => {
                    next = dist;
                    for _ in 0..*count {
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            let pool = self.pool_of(ctx, &s, *min_level, *affix);
                            if pool.is_empty() {
                                step.push((s, p));
                                continue;
                            }
                            let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
                            for (m, w) in pool {
                                if !allowed(m) {
                                    continue;
                                }
                                let pw = p * w.value / total;
                                for (vals, q) in split.of(m) {
                                    step.push((with(&s, m, vals.clone()), pw * q));
                                }
                            }
                            over(step.len())?;
                        }
                        next = merge(step);
                    }
                }
                CEffect::RemoveRandom(count, only) => {
                    next = dist;
                    for _ in 0..*count {
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            let idx = self.removable_idx(&s, *only);
                            if idx.is_empty() {
                                step.push((s, p));
                                continue;
                            }
                            let q = p / idx.len() as f64;
                            for i in idx {
                                let mut t = s.clone();
                                t.mods.remove(i);
                                step.push((t, q));
                            }
                            over(step.len())?;
                        }
                        next = merge(step);
                    }
                }
                CEffect::RerollValues => {
                    for (s, p) in dist {
                        let mut outs: Dist = vec![(s.clone(), p)];
                        for (k, inst) in s.mods.iter().enumerate() {
                            if inst.fractured {
                                continue;
                            }
                            outs = outs
                                .into_iter()
                                .flat_map(|(t, q)| {
                                    split.of(inst.m).iter().map(move |(vals, r)| {
                                        let mut t = t.clone();
                                        t.mods[k].vals = vals.clone();
                                        (t, q * r)
                                    })
                                })
                                .collect();
                            over(outs.len() + next.len())?;
                        }
                        for (mut t, q) in outs {
                            t.mods.sort();
                            next.push((t, q));
                        }
                    }
                }
                CEffect::AddGuaranteed(list) => {
                    // `check` guarantees a match.
                    let Some(m) = self.guaranteed(ctx, list) else {
                        return Err(ApplyError::Blocked(Blocked::NoGuaranteedMod));
                    };
                    for (s, p) in dist {
                        if self.can_add(ctx, &s, m) {
                            if allowed(m) {
                                for (vals, q) in split.of(m) {
                                    next.push((with(&s, m, vals.clone()), p * q));
                                }
                            }
                        } else {
                            next.push((s, p));
                        }
                    }
                }
                CEffect::AddSpecial(a) => {
                    next = dist;
                    if a.make_room {
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            if self.needs_room(ctx, &s, a) {
                                let idx = self.removable_idx(&s, None);
                                self.remove_exact(&s, p, &idx, &mut step);
                            } else {
                                step.push((s, p));
                            }
                        }
                        next = merge(step);
                    }
                    for _ in 0..a.count {
                        // Stop once no outcome can take another mod.
                        if next
                            .iter()
                            .all(|(s, _)| self.add_pool(ctx, s, a).is_empty())
                        {
                            break;
                        }
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            let pool = self.add_pool(ctx, &s, a);
                            if pool.is_empty() {
                                step.push((s, p));
                                continue;
                            }
                            for (m, q) in self.choice(ctx, &pool, a.choose, a.rerolls, goal, &s) {
                                if !allowed(m) {
                                    continue;
                                }
                                for (vals, r) in split.of(m) {
                                    let t = with_origin(&s, m, vals.clone(), a.pool);
                                    step.push((t, p * q * r));
                                }
                            }
                            over(step.len())?;
                        }
                        next = merge(step);
                    }
                }
                CEffect::RemoveSpecial(r) => {
                    next = dist;
                    for _ in 0..r.count {
                        if next
                            .iter()
                            .all(|(s, _)| self.removable_special(s, r).is_empty())
                        {
                            break;
                        }
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            let idx = self.removable_special(&s, r);
                            self.remove_exact(&s, p, &idx, &mut step);
                            over(step.len())?;
                        }
                        next = merge(step);
                    }
                }
                CEffect::Fracture => {
                    for (s, p) in dist {
                        let idx: Vec<usize> = (0..s.mods.len())
                            .filter(|&i| !s.mods[i].fractured)
                            .collect();
                        if idx.is_empty() {
                            next.push((s, p));
                            continue;
                        }
                        let q = p / idx.len() as f64;
                        for i in idx {
                            next.push((fractured(&s, i), q));
                        }
                    }
                }
                CEffect::Foresee => next = dist,
            }
            over(next.len())?;
            dist = merge(next);
        }
        Ok(dist)
    }

    /// The rarity the item ends with after `method` (when the method sets one).
    pub(crate) fn final_rarity(&self, method: usize, from: Rarity) -> Rarity {
        self.methods[method]
            .effects
            .iter()
            .rev()
            .find_map(|e| match e {
                CEffect::SetRarity(r) => Some(*r),
                _ => None,
            })
            .unwrap_or(from)
    }

    /// One random outcome of one use.
    pub(crate) fn apply_sample(
        &self,
        ctx: &Ctx,
        st: &State,
        method: usize,
        goal: &[ReqC],
        rng: &mut Rng,
    ) -> Result<State, Blocked> {
        self.check(ctx, st, method)?;
        let mut s = st.clone();
        for e in &self.methods[method].effects {
            match e {
                CEffect::SetRarity(r) => s.rarity = *r,
                CEffect::AddRandom {
                    count,
                    min_level,
                    affix,
                } => {
                    for _ in 0..*count {
                        let Some(chosen) = self.sample_pick(ctx, &s, *min_level, *affix, rng)
                        else {
                            break;
                        };
                        let vals = self.roll(chosen, rng);
                        s = with(&s, chosen, vals);
                    }
                }
                CEffect::RemoveRandom(count, only) => {
                    for _ in 0..*count {
                        let idx = self.removable_idx(&s, *only);
                        if idx.is_empty() {
                            break;
                        }
                        let i = idx[rng.below(idx.len() as u64) as usize];
                        s.mods.remove(i);
                    }
                }
                CEffect::RerollValues => {
                    for k in 0..s.mods.len() {
                        if !s.mods[k].fractured {
                            s.mods[k].vals = self.roll(s.mods[k].m, rng);
                        }
                    }
                    s.mods.sort();
                }
                CEffect::AddGuaranteed(list) => {
                    let Some(m) = self.guaranteed(ctx, list) else {
                        return Err(Blocked::NoGuaranteedMod);
                    };
                    if self.can_add(ctx, &s, m) {
                        let vals = self.roll(m, rng);
                        s = with(&s, m, vals);
                    }
                }
                CEffect::AddSpecial(a) => {
                    if self.needs_room(ctx, &s, a) {
                        let idx = self.removable_idx(&s, None);
                        Self::remove_sample(&mut s, &idx, rng);
                    }
                    for _ in 0..a.count {
                        let pool = self.add_pool(ctx, &s, a);
                        if pool.is_empty() {
                            break;
                        }
                        let chosen =
                            self.choice_sample(ctx, &pool, a.choose, a.rerolls, goal, &s, rng);
                        let vals = self.roll(chosen, rng);
                        s = with_origin(&s, chosen, vals, a.pool);
                    }
                }
                CEffect::RemoveSpecial(r) => {
                    for _ in 0..r.count {
                        let idx = self.removable_special(&s, r);
                        if idx.is_empty() {
                            break;
                        }
                        Self::remove_sample(&mut s, &idx, rng);
                    }
                }
                CEffect::Fracture => {
                    let idx: Vec<usize> = (0..s.mods.len())
                        .filter(|&i| !s.mods[i].fractured)
                        .collect();
                    if !idx.is_empty() {
                        let i = idx[rng.below(idx.len() as u64) as usize];
                        s = fractured(&s, i);
                    }
                }
                CEffect::Foresee => {}
            }
        }
        Ok(s)
    }

    /// Number of distinct value combinations of mod `m`.
    pub(crate) fn spans(&self, m: usize) -> f64 {
        self.mods[m]
            .ranges
            .iter()
            .map(|&(lo, hi)| f64::from(hi - lo + 1))
            .product()
    }

    pub(crate) fn rerolls_values(&self, method: usize) -> bool {
        self.methods[method]
            .effects
            .iter()
            .any(|e| matches!(e, CEffect::RerollValues))
    }

    fn roll(&self, m: usize, rng: &mut Rng) -> Vec<i32> {
        self.mods[m]
            .ranges
            .iter()
            .map(|&(lo, hi)| rng.range_i32(lo, hi))
            .collect()
    }
}

fn index<'a>(
    ids: impl Iterator<Item = &'a str>,
    kind: &str,
) -> Result<HashMap<String, usize>, Error> {
    let mut map = HashMap::new();
    for (i, id) in ids.enumerate() {
        if id.trim().is_empty() {
            return Err(Error::InvalidData(format!("{kind} #{i} has an empty id")));
        }
        if map.insert(id.to_string(), i).is_some() {
            return Err(Error::InvalidData(format!("duplicate {kind} id `{id}`")));
        }
    }
    Ok(map)
}

fn with(s: &State, m: usize, vals: Vec<i32>) -> State {
    with_origin(s, m, vals, ModKind::Regular)
}

/// `s` plus mod `m`, flagged desecrated when the addition came from the desecrated pool.
fn with_origin(s: &State, m: usize, vals: Vec<i32>, pool: ModKind) -> State {
    let mut t = s.clone();
    let inst = Inst {
        m,
        vals,
        fractured: false,
        desecrated: pool == ModKind::Desecrated,
    };
    let at = t.mods.partition_point(|i| *i < inst);
    t.mods.insert(at, inst);
    t
}

fn fractured(s: &State, i: usize) -> State {
    let mut t = s.clone();
    t.mods[i].fractured = true;
    t.mods.sort();
    t
}

/// Adds up equal states. Ordered, so results don't depend on hashing.
pub(crate) fn merge(dist: Dist) -> Dist {
    if dist.len() < 2 {
        return dist;
    }
    let mut map: BTreeMap<State, f64> = BTreeMap::new();
    for (s, p) in dist {
        *map.entry(s).or_default() += p;
    }
    map.into_iter().collect()
}

fn sort_chances(v: &mut [ModChance]) {
    v.sort_by(|a, b| {
        b.probability
            .total_cmp(&a.probability)
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Tiers on one base: among the mods of `on_base` sharing a mod's first group and affix,
/// ordered by data tier (1 = best), the best one present is tier 1. Mods that can't roll on the
/// base keep their data tier.
fn rank_tiers(mods: &[CMod], on_base: &[usize]) -> Vec<u32> {
    let mut out: Vec<u32> = mods.iter().map(|m| m.tier).collect();
    let mut by_group: HashMap<(u32, Affix), Vec<usize>> = HashMap::new();
    for &i in on_base {
        by_group
            .entry((mods[i].groups[0], mods[i].affix))
            .or_default()
            .push(i);
    }
    for list in by_group.values_mut() {
        list.sort_by_key(|&i| (mods[i].tier, std::cmp::Reverse(mods[i].level)));
        let mut rank = 0;
        let mut last = None;
        for &i in list.iter() {
            if last != Some(mods[i].tier) {
                rank += 1;
                last = Some(mods[i].tier);
            }
            out[i] = rank;
        }
    }
    out
}

/// Most mods one effect may add or remove, options one reveal may show and rerolls of them:
/// the game never goes near it, and it keeps exact work and integer powers bounded.
pub(crate) const MAX_EFFECT_COUNT: u32 = 16;

/// Compiles a data method's effects, checking each.
fn compile_method(
    method: &MethodDef,
    mod_index: &HashMap<String, usize>,
) -> Result<Vec<CEffect>, Error> {
    let bad = |msg: String| Err(Error::InvalidData(format!("method `{}`: {msg}", method.id)));
    if method.effects.is_empty() {
        return bad("no effects".into());
    }
    if method
        .cost
        .iter()
        .any(|c| c.count == 0 || c.item.trim().is_empty())
    {
        return bad("cost needs an item and a count".into());
    }
    let mut effects = Vec::with_capacity(method.effects.len());
    for e in &method.effects {
        effects.push(match e {
            Effect::SetRarity { rarity } => CEffect::SetRarity(*rarity),
            Effect::AddRandom {
                count,
                min_mod_level,
                affix,
                pool,
                choose_from,
                make_room,
                with_regular,
            } => {
                if *count == 0 {
                    return bad("add_random count 0".into());
                }
                if *count > MAX_EFFECT_COUNT {
                    return bad(format!("add_random count must be 1 to {MAX_EFFECT_COUNT}"));
                }
                if *choose_from > MAX_EFFECT_COUNT {
                    return bad(format!("choose_from must be at most {MAX_EFFECT_COUNT}"));
                }
                if *pool == ModKind::Crafted {
                    return bad("crafted mods are only added by add_guaranteed".into());
                }
                if *with_regular && *pool == ModKind::Regular {
                    return bad("with_regular only adds to another pool".into());
                }
                if *pool == ModKind::Regular && *choose_from <= 1 && !make_room {
                    CEffect::AddRandom {
                        count: *count,
                        min_level: *min_mod_level,
                        affix: *affix,
                    }
                } else {
                    CEffect::AddSpecial(AddC {
                        count: *count,
                        min_level: *min_mod_level,
                        affix: *affix,
                        pool: *pool,
                        tag: None,
                        choose: (*choose_from).max(1),
                        rerolls: 0,
                        make_room: *make_room,
                        fill_first: None,
                        with_regular: *with_regular,
                    })
                }
            }
            Effect::RemoveRandom { count, affix } => {
                if *count == 0 {
                    return bad("remove_random count 0".into());
                }
                if *count > MAX_EFFECT_COUNT {
                    return bad(format!(
                        "remove_random count must be 1 to {MAX_EFFECT_COUNT}"
                    ));
                }
                CEffect::RemoveRandom(*count, *affix)
            }
            Effect::RerollValues => CEffect::RerollValues,
            Effect::AddGuaranteed { mods: list } => {
                if list.is_empty() {
                    return bad("add_guaranteed is empty".into());
                }
                let mut resolved = Vec::with_capacity(list.len());
                for g in list {
                    let Some(&m) = mod_index.get(&g.mod_id) else {
                        return bad(format!("unknown mod `{}`", g.mod_id));
                    };
                    resolved.push((g.tags.clone(), m));
                }
                CEffect::AddGuaranteed(resolved)
            }
            Effect::Fracture => CEffect::Fracture,
            Effect::Foresee => {
                if method.effects.len() != 1 {
                    return bad("`foresee` must be the method's only effect".into());
                }
                CEffect::Foresee
            }
        });
    }
    Ok(effects)
}

fn special(count: u32, min_level: u32, affix: Option<Affix>) -> AddC {
    AddC {
        count,
        min_level,
        affix,
        pool: ModKind::Regular,
        tag: None,
        choose: 1,
        rerolls: 0,
        make_room: false,
        fill_first: None,
        with_regular: false,
    }
}

/// A method's effects with an omen applied; every modifier must change at least one effect.
fn with_omen(effects: &[CEffect], omen: &OmenDef) -> Result<Vec<CEffect>, String> {
    let mut out = effects.to_vec();
    for modifier in &omen.modifiers {
        match modifier {
            OmenModifier::SetCount { count, .. } if *count == 0 || *count > MAX_EFFECT_COUNT => {
                return Err(format!("set_count must be 1 to {MAX_EFFECT_COUNT}"));
            }
            OmenModifier::RerollChoices { times } if *times > MAX_EFFECT_COUNT => {
                return Err(format!("reroll_choices must be at most {MAX_EFFECT_COUNT}"));
            }
            _ => {}
        }
        let mut hit = false;
        for e in &mut out {
            // Modifiers the plain effects can't express turn them into their extended form.
            let needs_special_add = matches!(
                modifier,
                OmenModifier::FillFirst { .. } | OmenModifier::RequireTag { .. }
            );
            let needs_special_remove = matches!(
                modifier,
                OmenModifier::RemoveLowestLevel | OmenModifier::RemoveOnlyKind { .. }
            );
            if let CEffect::AddRandom {
                count,
                min_level,
                affix,
            } = e
                && needs_special_add
            {
                *e = CEffect::AddSpecial(special(*count, *min_level, *affix));
            }
            if let CEffect::RemoveRandom(count, affix) = e
                && needs_special_remove
            {
                *e = CEffect::RemoveSpecial(RemoveC {
                    count: *count,
                    affix: *affix,
                    kind: None,
                    lowest_level: false,
                });
            }
            hit |= match (modifier, e) {
                (
                    OmenModifier::OnlyAffix {
                        on: OmenOn::Add,
                        affix,
                    },
                    CEffect::AddRandom { affix: a, .. },
                ) => {
                    *a = Some(*affix);
                    true
                }
                (
                    OmenModifier::OnlyAffix {
                        on: OmenOn::Add,
                        affix,
                    },
                    CEffect::AddSpecial(a),
                ) => {
                    a.affix = Some(*affix);
                    true
                }
                (
                    OmenModifier::OnlyAffix {
                        on: OmenOn::Remove,
                        affix,
                    },
                    CEffect::RemoveRandom(_, a),
                ) => {
                    *a = Some(*affix);
                    true
                }
                (
                    OmenModifier::OnlyAffix {
                        on: OmenOn::Remove,
                        affix,
                    },
                    CEffect::RemoveSpecial(r),
                ) => {
                    r.affix = Some(*affix);
                    true
                }
                (
                    OmenModifier::SetCount {
                        on: OmenOn::Add,
                        count,
                    },
                    CEffect::AddRandom { count: c, .. },
                ) => {
                    *c = *count;
                    true
                }
                (
                    OmenModifier::SetCount {
                        on: OmenOn::Add,
                        count,
                    },
                    CEffect::AddSpecial(a),
                ) => {
                    a.count = *count;
                    true
                }
                (
                    OmenModifier::SetCount {
                        on: OmenOn::Remove,
                        count,
                    },
                    CEffect::RemoveRandom(c, _),
                ) => {
                    *c = *count;
                    true
                }
                (
                    OmenModifier::SetCount {
                        on: OmenOn::Remove,
                        count,
                    },
                    CEffect::RemoveSpecial(r),
                ) => {
                    r.count = *count;
                    true
                }
                (OmenModifier::RemoveLowestLevel, CEffect::RemoveSpecial(r)) => {
                    r.lowest_level = true;
                    true
                }
                (OmenModifier::RemoveOnlyKind { kind }, CEffect::RemoveSpecial(r)) => {
                    r.kind = Some(*kind);
                    true
                }
                (OmenModifier::FillFirst { affix }, CEffect::AddSpecial(a)) => {
                    a.fill_first = Some(*affix);
                    true
                }
                (OmenModifier::RequireTag { tag }, CEffect::AddSpecial(a)) => {
                    a.tag = Some(tag.clone());
                    true
                }
                (OmenModifier::RerollChoices { times }, CEffect::AddSpecial(a)) if a.choose > 1 => {
                    a.rerolls = a.rerolls.saturating_add(*times).min(MAX_EFFECT_COUNT);
                    true
                }
                _ => false,
            };
        }
        if !hit {
            return Err(format!("{modifier:?} changes none of the method's effects"));
        }
    }
    Ok(out)
}

fn omen_def(method: &MethodDef, omen: &OmenDef) -> MethodDef {
    let mut cost = method.cost_items();
    cost.push(CostItem {
        item: omen.name.clone(),
        count: 1,
    });
    MethodDef {
        id: format!("{}+{}", method.id, omen.id),
        name: format!("{} + {}", method.name, omen.name),
        cost,
        requires: method.requires.clone(),
        effects: method.effects.clone(),
    }
}

#[cfg(test)]
mod slot_tests {
    use super::assign_slots;

    #[test]
    fn a_mod_fills_one_broadened_slot_only() {
        // Slots 0 and 1 both accept mod 0 (say "all resistances"): it fills one.
        assert_eq!(assign_slots(&[0b11], 0b11), 0b01);
        // A second mod that only fits slot 0 pushes the first to slot 1: both are filled.
        assert_eq!(assign_slots(&[0b11, 0b01], 0b11), 0b11);
        assert_eq!(assign_slots(&[0b01, 0b11], 0b11), 0b11);
        // Two mods that both fit only slot 0: one slot.
        assert_eq!(assign_slots(&[0b01, 0b01], 0b11), 0b01);
        // No mods, no slots.
        assert_eq!(assign_slots(&[], 0b11), 0);
    }

    #[test]
    fn plain_slots_keep_counting_a_mod_for_each() {
        // A hybrid mod meeting two plain requirements meets both.
        assert_eq!(assign_slots(&[0b11], 0), 0b11);
        // Plain bit 2 and a broadened pair: plain is not taken by the matching.
        assert_eq!(assign_slots(&[0b111, 0b001], 0b011), 0b111);
    }
}
