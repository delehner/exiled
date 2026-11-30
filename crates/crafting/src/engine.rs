//! The engine: validated data, the eligible mod pool and what one use of a method does.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use serde::Serialize;

use crate::data::{Affix, Dataset, Effect, Rarity, Requires, SCHEMA_VERSION};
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
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidData(msg) => write!(f, "invalid crafting data: {msg}"),
            Error::Unknown { kind, id } => write!(f, "unknown {kind} `{id}`"),
            Error::InvalidItem(msg) => write!(f, "invalid item: {msg}"),
            Error::TooLarge => write!(f, "too many item states to evaluate exactly"),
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
    mods: Vec<CMod>,
    methods: Vec<CMethod>,
    /// Class tags + base tags, per base.
    base_tags: Vec<Vec<String>>,
}

#[derive(Debug, Clone)]
struct CMod {
    affix: Affix,
    groups: Vec<u32>,
    tier: u32,
    level: u32,
    ranges: Vec<(i32, i32)>,
}

#[derive(Debug, Clone)]
struct CMethod {
    requires: Requires,
    effects: Vec<CEffect>,
}

#[derive(Debug, Clone)]
enum CEffect {
    SetRarity(Rarity),
    AddRandom {
        count: u32,
        min_level: u32,
        affix: Option<Affix>,
    },
    RemoveRandom(u32, Option<Affix>),
    RerollValues,
    AddGuaranteed(Vec<(Vec<String>, usize)>),
}

/// What stays fixed during a craft: the base, its tags and item level.
#[derive(Debug, Clone)]
pub(crate) struct Ctx {
    tags: Vec<String>,
    /// Mods that can roll on this base at this item level, with their weight.
    rollable: Vec<(usize, Weight)>,
}

/// The changing part of an item. Mods are kept sorted, so equal items hash equal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct State {
    pub(crate) rarity: Rarity,
    pub(crate) mods: Vec<Inst>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Inst {
    pub(crate) m: usize,
    pub(crate) vals: Vec<i32>,
    pub(crate) fractured: bool,
}

/// A requirement with its group resolved.
#[derive(Debug, Clone)]
pub(crate) struct ReqC {
    group: u32,
    max_tier: Option<u32>,
    stat: Option<String>,
    min_value: Option<i32>,
}

/// For the exact evaluators: the value outcomes worth telling apart for each mod. Each mod's
/// roll range is cut at every threshold some requirement checks, and each piece is one outcome
/// (its lowest value stands for all of it, with the piece's share of the range as probability).
pub(crate) struct RollSplit {
    per_mod: Vec<Vec<(Vec<i32>, f64)>>,
}

impl RollSplit {
    fn of(&self, m: usize) -> &[(Vec<i32>, f64)] {
        &self.per_mod[m]
    }
}

pub(crate) type Dist = Vec<(State, f64)>;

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
                groups: ids,
                tier: m.tier,
                level: m.level,
                ranges,
            });
        }

        let mut methods = Vec::with_capacity(data.methods.len());
        for method in &data.methods {
            if method.effects.is_empty() {
                return bad(format!("method `{}`: no effects", method.id));
            }
            if method
                .cost
                .iter()
                .any(|c| c.count == 0 || c.item.trim().is_empty())
            {
                return bad(format!(
                    "method `{}`: cost needs an item and a count",
                    method.id
                ));
            }
            let mut effects = Vec::with_capacity(method.effects.len());
            for e in &method.effects {
                effects.push(match e {
                    Effect::SetRarity { rarity } => CEffect::SetRarity(*rarity),
                    Effect::AddRandom {
                        count,
                        min_mod_level,
                        affix,
                    } => {
                        if *count == 0 {
                            return bad(format!("method `{}`: add_random count 0", method.id));
                        }
                        CEffect::AddRandom {
                            count: *count,
                            min_level: *min_mod_level,
                            affix: *affix,
                        }
                    }
                    Effect::RemoveRandom { count, affix } => {
                        if *count == 0 {
                            return bad(format!("method `{}`: remove_random count 0", method.id));
                        }
                        CEffect::RemoveRandom(*count, *affix)
                    }
                    Effect::RerollValues => CEffect::RerollValues,
                    Effect::AddGuaranteed { mods: list } => {
                        if list.is_empty() {
                            return bad(format!("method `{}`: add_guaranteed is empty", method.id));
                        }
                        let mut resolved = Vec::with_capacity(list.len());
                        for g in list {
                            let Some(&m) = mod_index.get(&g.mod_id) else {
                                return bad(format!(
                                    "method `{}`: unknown mod `{}`",
                                    method.id, g.mod_id
                                ));
                            };
                            resolved.push((g.tags.clone(), m));
                        }
                        CEffect::AddGuaranteed(resolved)
                    }
                });
            }
            methods.push(CMethod {
                requires: method.requires.clone(),
                effects,
            });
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
            base_tags,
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

    /// Uses `weights` for every chance from now on (default: [`DataWeights`]).
    pub fn with_weights(mut self, weights: Arc<dyn WeightSource>) -> Self {
        self.weights = weights;
        self
    }

    /// The mods the next random addition can pick on `item`, with their chances.
    pub fn pool(&self, item: &Item, min_mod_level: u32) -> Result<Vec<ModChance>, Error> {
        let (ctx, st) = self.load(item)?;
        let pool = self.pool_of(&ctx, &st, min_mod_level, None);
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
        Ok(out)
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
        let split = self.roll_split(&reqs);
        let def = &self.data.methods[mi];
        let mut out = StepChance {
            method: def.id.clone(),
            name: def.name.clone(),
            blocked: None,
            p_hit: None,
            added: Vec::new(),
        };
        let dist = match self.apply_exact(&ctx, &st, mi, &split) {
            Ok(d) => d,
            Err(b) => {
                out.blocked = Some(b);
                return Ok(out);
            }
        };
        if target.is_some() {
            out.p_hit = Some(
                dist.iter()
                    .filter(|(s, _)| self.all_met(&reqs, s))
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
        self.data
            .methods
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

    pub(crate) fn base(&self, id: &str) -> Result<usize, Error> {
        self.base_index
            .get(id)
            .copied()
            .ok_or_else(|| Error::Unknown {
                kind: "base",
                id: id.to_string(),
            })
    }

    pub(crate) fn rarity_limit(&self, rarity: Rarity, affix: Affix) -> u32 {
        self.data.rarities.get(rarity).of(affix)
    }

    /// Checks an item against the data and splits it into the fixed and the changing part.
    pub(crate) fn load(&self, item: &Item) -> Result<(Ctx, State), Error> {
        let base = self.base(&item.base)?;
        let tags = self.base_tags[base].clone();
        let rollable = self
            .data
            .mods
            .iter()
            .enumerate()
            .filter(|(i, _)| self.mods[*i].level <= item.item_level)
            .filter_map(|(i, m)| {
                let w = m
                    .weights
                    .iter()
                    .find(|w| w.tag == "default" || tags.contains(&w.tag))
                    .map_or(0, |w| w.weight);
                if w == 0 {
                    return None;
                }
                let weight = self.weights.weight(m, w);
                (weight.value.is_finite() && weight.value > 0.0).then_some((i, weight))
            })
            .collect();
        let ctx = Ctx { tags, rollable };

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
            let cap = self.rarity_limit(st.rarity, affix);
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
        })
    }

    pub(crate) fn requirement(&self, r: &Requirement) -> Result<ReqC, Error> {
        let group = *self.groups.get(&r.group).ok_or_else(|| Error::Unknown {
            kind: "mod group",
            id: r.group.clone(),
        })?;
        Ok(ReqC {
            group,
            max_tier: r.max_tier,
            stat: r.stat.clone(),
            min_value: r.min_value,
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

    fn stat_pos(&self, m: usize, stat: Option<&str>) -> Option<usize> {
        match stat {
            None => (!self.mods[m].ranges.is_empty()).then_some(0),
            Some(id) => self.data.mods[m].stats.iter().position(|s| s.id == id),
        }
    }

    /// Group and tier match, values aside.
    fn req_kind_matches(&self, r: &ReqC, m: usize) -> bool {
        let d = &self.mods[m];
        d.groups.contains(&r.group) && r.max_tier.is_none_or(|t| d.tier <= t)
    }

    fn req_met_by(&self, r: &ReqC, inst: &Inst) -> bool {
        if !self.req_kind_matches(r, inst.m) {
            return false;
        }
        match r.min_value {
            None => true,
            Some(min) => self
                .stat_pos(inst.m, r.stat.as_deref())
                .is_some_and(|i| inst.vals[i] >= min),
        }
    }

    pub(crate) fn req_met(&self, r: &ReqC, st: &State) -> bool {
        st.mods.iter().any(|i| self.req_met_by(r, i))
    }

    pub(crate) fn all_met(&self, reqs: &[ReqC], st: &State) -> bool {
        reqs.iter().all(|r| self.req_met(r, st))
    }

    pub(crate) fn count(&self, st: &State, affix: Affix) -> u32 {
        st.mods
            .iter()
            .filter(|i| self.mods[i.m].affix == affix)
            .count() as u32
    }

    pub(crate) fn has_free(&self, st: &State, affix: Affix) -> bool {
        self.count(st, affix) < self.rarity_limit(st.rarity, affix)
    }

    pub(crate) fn roll_split(&self, reqs: &[ReqC]) -> RollSplit {
        let per_mod = (0..self.mods.len())
            .map(|m| {
                let ranges = &self.mods[m].ranges;
                // Pieces per stat: (lowest value, probability).
                let mut per_stat: Vec<Vec<(i32, f64)>> = Vec::with_capacity(ranges.len());
                for (pos, &(lo, hi)) in ranges.iter().enumerate() {
                    let mut cuts: Vec<i32> = reqs
                        .iter()
                        .filter(|r| self.req_kind_matches(r, m))
                        .filter(|r| self.stat_pos(m, r.stat.as_deref()) == Some(pos))
                        .filter_map(|r| r.min_value)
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

    fn pool_of(
        &self,
        ctx: &Ctx,
        st: &State,
        min_level: u32,
        only: Option<Affix>,
    ) -> Vec<(usize, Weight)> {
        let free_p = self.has_free(st, Affix::Prefix);
        let free_s = self.has_free(st, Affix::Suffix);
        ctx.rollable
            .iter()
            .filter(|(m, _)| {
                let d = &self.mods[*m];
                d.level >= min_level
                    && only.is_none_or(|a| a == d.affix)
                    && match d.affix {
                        Affix::Prefix => free_p,
                        Affix::Suffix => free_s,
                    }
                    && !self.group_taken(st, *m)
            })
            .copied()
            .collect()
    }

    fn group_taken(&self, st: &State, m: usize) -> bool {
        let groups = &self.mods[m].groups;
        st.mods
            .iter()
            .any(|i| self.mods[i.m].groups.iter().any(|g| groups.contains(g)))
    }

    fn removable(st: &State) -> usize {
        st.mods.iter().filter(|i| !i.fractured).count()
    }

    /// Indices of the mods a removal can pick.
    fn removable_idx(&self, st: &State, only: Option<Affix>) -> Vec<usize> {
        (0..st.mods.len())
            .filter(|&i| {
                let inst = &st.mods[i];
                !inst.fractured && only.is_none_or(|a| self.mods[inst.m].affix == a)
            })
            .collect()
    }

    fn guaranteed(&self, ctx: &Ctx, list: &[(Vec<String>, usize)]) -> Option<usize> {
        list.iter()
            .find(|(tags, _)| tags.iter().all(|t| ctx.tags.contains(t)))
            .map(|(_, m)| *m)
    }

    fn can_add(&self, st: &State, m: usize) -> bool {
        self.has_free(st, self.mods[m].affix) && !self.group_taken(st, m)
    }

    /// Whether `method` can be used on the item (same answer for exact and sampled use).
    pub(crate) fn check(&self, ctx: &Ctx, st: &State, method: usize) -> Result<(), Blocked> {
        let def = &self.methods[method];
        let req = &def.requires;
        if !req.rarity.is_empty() && !req.rarity.contains(&st.rarity) {
            return Err(Blocked::Rarity);
        }
        if req.free_affix && !self.has_free(st, Affix::Prefix) && !self.has_free(st, Affix::Suffix)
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
                    if !removed && !self.has_free(&probe, self.mods[m].affix) {
                        return Err(Blocked::NoFreeAffix);
                    }
                    changed = true;
                }
            }
        }
        if changed {
            Ok(())
        } else {
            Err(Blocked::NothingToDo)
        }
    }

    /// Every outcome of one use, with its probability.
    pub(crate) fn apply_exact(
        &self,
        ctx: &Ctx,
        st: &State,
        method: usize,
        split: &RollSplit,
    ) -> Result<Dist, Blocked> {
        self.check(ctx, st, method)?;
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
                            let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
                            if pool.is_empty() {
                                step.push((s, p));
                                continue;
                            }
                            for (m, w) in pool {
                                let pw = p * w.value / total;
                                for (vals, q) in split.of(m) {
                                    step.push((with(&s, m, vals.clone()), pw * q));
                                }
                            }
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
                        return Err(Blocked::NoGuaranteedMod);
                    };
                    for (s, p) in dist {
                        if self.can_add(&s, m) {
                            for (vals, q) in split.of(m) {
                                next.push((with(&s, m, vals.clone()), p * q));
                            }
                        } else {
                            next.push((s, p));
                        }
                    }
                }
            }
            dist = merge(next);
        }
        Ok(dist)
    }

    /// One random outcome of one use.
    pub(crate) fn apply_sample(
        &self,
        ctx: &Ctx,
        st: &State,
        method: usize,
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
                        let pool = self.pool_of(ctx, &s, *min_level, *affix);
                        let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
                        let Some(&(last, _)) = pool.last() else {
                            break;
                        };
                        let mut pick = rng.unit() * total;
                        let mut chosen = last;
                        for (m, w) in pool {
                            if pick < w.value {
                                chosen = m;
                                break;
                            }
                            pick -= w.value;
                        }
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
                    if self.can_add(&s, m) {
                        let vals = self.roll(m, rng);
                        s = with(&s, m, vals);
                    }
                }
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
    let mut t = s.clone();
    let inst = Inst {
        m,
        vals,
        fractured: false,
    };
    let at = t.mods.partition_point(|i| *i < inst);
    t.mods.insert(at, inst);
    t
}

pub(crate) fn merge(dist: Dist) -> Dist {
    if dist.len() < 2 {
        return dist;
    }
    let mut map: HashMap<State, f64> = HashMap::with_capacity(dist.len());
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
