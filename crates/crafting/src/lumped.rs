//! Lumped item states: the item as far as the target cares.
//!
//! A real pool has hundreds of mods, so listing concrete items explodes (alchemy alone has
//! ~330⁴ outcomes). Most of those mods don't matter for a given target, so the lumped model
//! keeps:
//! - every *relevant* mod as a class: its affix, which tracked groups it blocks, which
//!   requirements it meets (value bucket included) and, when a requirement reads its value,
//!   the mod itself (so a Divine Orb can re-bucket it). Relevant = a mod of a requirement's
//!   group, plus, transitively, any mod sharing a group with a relevant mod;
//! - every other mod (*junk*) only as a count per affix (fractured ones apart).
//!
//! Transitions add up weights per class, so a step costs O(relevant mods), not O(pool^k).
//!
//! **Approximation (documented, labelled in results):** which junk groups an item has is not
//! tracked, so the junk weight still available after `k` junk mods of an affix is a mean-field
//! estimate (each pick removes its group's share in expectation), and a guaranteed junk mod
//! (an essence mod no requirement cares about) is assumed not to clash with junk already on
//! the item. With no junk mods the model is exact. The concrete model stays the reference
//! for small pools, and tests compare both against simulation of concrete items.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::data::{Affix, Rarity};
use crate::engine::{
    ApplyError, Blocked, CEffect, Ctx, Engine, Error, Inst, ReqC, RollSplit, State,
};
use crate::model::Model;

/// Most groups the model can track (one bit each).
const MAX_TRACKED: usize = 64;
/// Junk counts kept per affix (no item has more mods of one affix).
const MAX_JUNK: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ClassKey {
    affix: Affix,
    gmask: u64,
    sat: u64,
    reroll: Option<usize>,
}

#[derive(Debug, Clone)]
struct Class {
    affix: Affix,
    /// Tracked groups the mod blocks.
    gmask: u64,
    /// Requirements it meets.
    sat: u64,
    /// The mod, when a requirement reads its value (a reroll re-buckets it).
    reroll: Option<usize>,
}

/// A relevant mod that can roll: its weight and the classes its value pieces fall into.
#[derive(Debug, Clone)]
struct RelMod {
    affix: Affix,
    level: u32,
    gmask: u64,
    weight: f64,
    pieces: Vec<(u16, f64)>,
}

/// An item as the lumped model sees it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LState {
    rarity: Rarity,
    /// Relevant mods: (class, fractured), sorted.
    rel: Vec<(u16, bool)>,
    /// Junk mods per affix (prefix, suffix) that can be removed, and fractured ones.
    junk: [u8; 2],
    junk_fr: [u8; 2],
}

fn ai(a: Affix) -> usize {
    match a {
        Affix::Prefix => 0,
        Affix::Suffix => 1,
    }
}

const AFFIXES: [Affix; 2] = [Affix::Prefix, Affix::Suffix];

pub(crate) struct Lumped<'a> {
    engine: &'a Engine,
    ctx: &'a Ctx,
    classes: Vec<Class>,
    rel: Vec<RelMod>,
    /// Class pieces of every relevant mod (for rerolls and guaranteed mods).
    pieces: HashMap<usize, Vec<(u16, f64)>>,
    /// Group mask per relevant mod.
    gmask: HashMap<usize, u64>,
    /// Expected junk weight left per (affix, min mod level) after `k` junk mods.
    junk_left: HashMap<(usize, u32), Vec<f64>>,
    start: LState,
    approximate: bool,
    /// Broadened target slots: each filled by a different mod.
    exclusive: u64,
}

impl<'a> Lumped<'a> {
    /// `reqs`: every requirement conditions may read (target first).
    pub(crate) fn new(
        engine: &'a Engine,
        ctx: &'a Ctx,
        start: &State,
        reqs: &[ReqC],
        n_target: usize,
        split: &RollSplit,
    ) -> Result<Self, Error> {
        let guaranteed: Vec<usize> = engine
            .methods
            .iter()
            .flat_map(|m| m.effects.iter())
            .filter_map(|e| match e {
                CEffect::AddGuaranteed(list) => engine.guaranteed(ctx, list),
                _ => None,
            })
            .collect();
        let mut candidates: Vec<usize> = ctx.rollable.iter().map(|(m, _)| *m).collect();
        candidates.extend(guaranteed.iter().copied());
        candidates.extend(start.mods.iter().map(|i| i.m));
        candidates.sort_unstable();
        candidates.dedup();

        // Tracked groups: the requirements', then every group of a mod touching one.
        let mut tracked: Vec<u32> = reqs
            .iter()
            .flat_map(|r| r.alts.iter().map(|a| a.group))
            .collect();
        tracked.sort_unstable();
        tracked.dedup();
        loop {
            let before = tracked.len();
            for &m in &candidates {
                let groups = &engine.mods[m].groups;
                if groups.iter().any(|g| tracked.contains(g)) {
                    for g in groups {
                        if !tracked.contains(g) {
                            tracked.push(*g);
                        }
                    }
                }
            }
            if tracked.len() > MAX_TRACKED {
                return Err(Error::TooLarge);
            }
            if tracked.len() == before {
                break;
            }
        }
        let mask_of = |m: usize| -> u64 {
            engine.mods[m]
                .groups
                .iter()
                .filter_map(|g| tracked.iter().position(|t| t == g))
                .fold(0, |acc, i| acc | (1 << i))
        };
        let relevant = |m: usize| mask_of(m) != 0;

        let mut model = Self {
            engine,
            ctx,
            classes: Vec::new(),
            rel: Vec::new(),
            pieces: HashMap::new(),
            gmask: HashMap::new(),
            junk_left: HashMap::new(),
            start: LState {
                rarity: start.rarity,
                rel: Vec::new(),
                junk: [0; 2],
                junk_fr: [0; 2],
            },
            approximate: false,
            exclusive: crate::engine::exclusive_slots(reqs, n_target),
        };
        let mut intern: HashMap<ClassKey, u16> = HashMap::new();
        let value_read = |m: usize| {
            reqs.iter()
                .any(|r| r.reads_value() && engine.req_kind_matches(ctx, r, m))
        };
        let mut class_of = |model: &mut Self, m: usize, vals: &[i32]| -> u16 {
            let inst = Inst {
                m,
                vals: vals.to_vec(),
                fractured: false,
                desecrated: false,
            };
            let sat = reqs
                .iter()
                .enumerate()
                .filter(|(_, r)| engine.req_met_by(ctx, r, &inst))
                .fold(0u64, |acc, (i, _)| acc | (1 << i));
            let key = ClassKey {
                affix: engine.mods[m].affix,
                gmask: mask_of(m),
                sat,
                reroll: value_read(m).then_some(m),
            };
            *intern.entry(key.clone()).or_insert_with(|| {
                model.classes.push(Class {
                    affix: key.affix,
                    gmask: key.gmask,
                    sat: key.sat,
                    reroll: key.reroll,
                });
                (model.classes.len() - 1) as u16
            })
        };

        for &m in &candidates {
            if !relevant(m) {
                continue;
            }
            let pieces: Vec<(u16, f64)> = split
                .of(m)
                .iter()
                .map(|(vals, q)| (class_of(&mut model, m, vals), *q))
                .collect();
            model.pieces.insert(m, pieces);
            model.gmask.insert(m, mask_of(m));
        }
        for &(m, w) in &ctx.rollable {
            if relevant(m) {
                model.rel.push(RelMod {
                    affix: engine.mods[m].affix,
                    level: engine.mods[m].level,
                    gmask: mask_of(m),
                    weight: w.value,
                    pieces: model.pieces[&m].clone(),
                });
            }
        }

        // Start item.
        for inst in &start.mods {
            let a = ai(engine.mods[inst.m].affix);
            if relevant(inst.m) {
                let c = class_of(&mut model, inst.m, &inst.vals);
                model.start.rel.push((c, inst.fractured));
            } else if inst.fractured {
                model.start.junk_fr[a] += 1;
            } else {
                model.start.junk[a] += 1;
            }
        }
        model.start.rel.sort_unstable();

        // Junk weight tables, per affix and per minimum mod level the methods use.
        let mut levels: Vec<u32> = vec![0];
        for m in &engine.methods {
            for e in &m.effects {
                if let CEffect::AddRandom { min_level, .. } = e {
                    levels.push(*min_level);
                }
            }
        }
        levels.sort_unstable();
        levels.dedup();
        for affix in AFFIXES {
            for &ml in &levels {
                let mut by_group: BTreeMap<u32, f64> = BTreeMap::new();
                for &(m, w) in &ctx.rollable {
                    let d = &engine.mods[m];
                    if !relevant(m) && d.affix == affix && d.level >= ml {
                        *by_group.entry(d.groups[0]).or_default() += w.value;
                    }
                }
                let weights: Vec<f64> = by_group.into_values().collect();
                if !weights.is_empty() {
                    model.approximate = true;
                }
                model
                    .junk_left
                    .insert((ai(affix), ml), mean_field(&weights));
            }
        }
        Ok(model)
    }

    fn count(&self, s: &LState, a: Affix) -> u32 {
        let rel = s
            .rel
            .iter()
            .filter(|(c, _)| self.classes[*c as usize].affix == a)
            .count();
        rel as u32 + u32::from(s.junk[ai(a)]) + u32::from(s.junk_fr[ai(a)])
    }

    fn free(&self, s: &LState, a: Affix) -> bool {
        self.count(s, a) < self.engine.rarity_limit(self.ctx, s.rarity, a)
    }

    fn taken(&self, s: &LState) -> u64 {
        s.rel
            .iter()
            .fold(0, |acc, (c, _)| acc | self.classes[*c as usize].gmask)
    }

    fn removable(&self, s: &LState, only: Option<Affix>) -> usize {
        let rel = s
            .rel
            .iter()
            .filter(|(c, fr)| !fr && only.is_none_or(|a| self.classes[*c as usize].affix == a))
            .count();
        let junk: usize = AFFIXES
            .iter()
            .filter(|a| only.is_none_or(|o| o == **a))
            .map(|a| usize::from(s.junk[ai(*a)]))
            .sum();
        rel + junk
    }

    fn junk_weight(&self, s: &LState, a: Affix, min_level: u32) -> f64 {
        let k = (self.count_junk(s, a)).min(MAX_JUNK);
        self.junk_left
            .get(&(ai(a), min_level))
            .map_or(0.0, |t| t[k])
    }

    fn count_junk(&self, s: &LState, a: Affix) -> usize {
        usize::from(s.junk[ai(a)]) + usize::from(s.junk_fr[ai(a)])
    }

    /// What the next random addition can pick: relevant classes and junk, with weights.
    fn pool(&self, s: &LState, min_level: u32, only: Option<Affix>) -> Vec<(Pick, f64)> {
        let taken = self.taken(s);
        let free = [self.free(s, Affix::Prefix), self.free(s, Affix::Suffix)];
        let mut out = Vec::new();
        for r in &self.rel {
            if r.level >= min_level
                && only.is_none_or(|a| a == r.affix)
                && free[ai(r.affix)]
                && r.gmask & taken == 0
            {
                for &(c, q) in &r.pieces {
                    out.push((Pick::Class(c), r.weight * q));
                }
            }
        }
        for a in AFFIXES {
            if only.is_none_or(|o| o == a) && free[ai(a)] {
                let w = self.junk_weight(s, a, min_level);
                if w > 1e-12 {
                    out.push((Pick::Junk(a), w));
                }
            }
        }
        out
    }

    fn with(&self, s: &LState, pick: Pick) -> LState {
        let mut t = s.clone();
        match pick {
            Pick::Class(c) => {
                let at = t.rel.partition_point(|x| *x < (c, false));
                t.rel.insert(at, (c, false));
            }
            Pick::Junk(a) => t.junk[ai(a)] += 1,
        }
        t
    }

    fn guaranteed(&self, list: &[(Vec<String>, usize)]) -> Option<usize> {
        self.engine.guaranteed(self.ctx, list)
    }

    /// Methods this model doesn't follow (omen effects beyond side and count, desecration,
    /// fracturing, foresight, crafted/desecrated limits, item level or class gates): their
    /// strategies are evaluated on concrete items or simulated instead.
    fn unsupported(&self, method: usize) -> bool {
        let def = &self.engine.methods[method];
        let r = &def.requires;
        r.min_total_mods > 0
            || r.max_fractured.is_some()
            || r.max_item_level.is_some()
            || !r.any_tag.is_empty()
            || def.effects.iter().any(|e| match e {
                CEffect::AddSpecial(_)
                | CEffect::RemoveSpecial(_)
                | CEffect::Fracture
                | CEffect::Foresee => true,
                CEffect::AddGuaranteed(list) => {
                    self.engine.guaranteed(self.ctx, list).is_some_and(|m| {
                        self.engine
                            .data()
                            .limits
                            .of(self.engine.mod_kind(m))
                            .is_some()
                    })
                }
                _ => false,
            })
    }

    fn check(&self, s: &LState, method: usize) -> Result<(), Blocked> {
        let def = &self.engine.methods[method];
        let req = &def.requires;
        if self.ctx.excluded[method] {
            return Err(Blocked::ItemClass);
        }
        if !req.rarity.is_empty() && !req.rarity.contains(&s.rarity) {
            return Err(Blocked::Rarity);
        }
        if req.free_affix && !self.free(s, Affix::Prefix) && !self.free(s, Affix::Suffix) {
            return Err(Blocked::NoFreeAffix);
        }
        if (self.removable(s, None) as u32) < req.min_mods {
            return Err(Blocked::NotEnoughMods);
        }
        let mut probe = s.clone();
        let mut changed = false;
        let mut removed = false;
        for e in &def.effects {
            match e {
                // `apply` refuses these first (`unsupported`).
                CEffect::AddSpecial(_)
                | CEffect::RemoveSpecial(_)
                | CEffect::Fracture
                | CEffect::Foresee => {}
                CEffect::SetRarity(r) => {
                    // Same rule as `Engine::check`: a class can't reach a rarity with no room.
                    if *r != Rarity::Normal
                        && self.engine.rarity_limit(self.ctx, *r, Affix::Prefix) == 0
                        && self.engine.rarity_limit(self.ctx, *r, Affix::Suffix) == 0
                    {
                        return Err(Blocked::Rarity);
                    }
                    changed |= *r != probe.rarity;
                    probe.rarity = *r;
                }
                CEffect::RemoveRandom(_, only) => {
                    if self.removable(&probe, *only) > 0 {
                        changed = true;
                        removed = true;
                    }
                }
                CEffect::AddRandom {
                    min_level, affix, ..
                } => {
                    if !changed && !self.pool(&probe, *min_level, *affix).is_empty() {
                        changed = true;
                    }
                }
                CEffect::RerollValues => {
                    changed |=
                        probe.rel.iter().any(|(_, fr)| !fr) || probe.junk.iter().any(|j| *j > 0);
                }
                CEffect::AddGuaranteed(list) => {
                    let m = self.guaranteed(list).ok_or(Blocked::NoGuaranteedMod)?;
                    if self
                        .gmask
                        .get(&m)
                        .is_some_and(|g| g & self.taken(&probe) != 0)
                    {
                        return Err(Blocked::GuaranteedTaken);
                    }
                    if !removed && !self.free(&probe, self.engine.mods[m].affix) {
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

    /// Requirements each class meets, for describing states.
    fn sat_of(&self, s: &LState) -> u64 {
        if self.exclusive == 0 {
            return s
                .rel
                .iter()
                .fold(0, |acc, (c, _)| acc | self.classes[*c as usize].sat);
        }
        let masks: Vec<u64> = s
            .rel
            .iter()
            .map(|(c, _)| self.classes[*c as usize].sat)
            .collect();
        crate::engine::assign_slots(&masks, self.exclusive)
    }

    pub(crate) fn rarity(&self, s: &LState) -> Rarity {
        s.rarity
    }

    pub(crate) fn counts(&self, s: &LState) -> (u32, u32) {
        (self.count(s, Affix::Prefix), self.count(s, Affix::Suffix))
    }
}

#[derive(Debug, Clone, Copy)]
enum Pick {
    Class(u16),
    Junk(Affix),
}

/// Expected weight left after `k` size-biased picks without replacement, `k = 0..=MAX_JUNK`,
/// by mean field: each group stays with probability `q`, and a pick removes group `g` with
/// probability `q_g w_g / Σ q w`.
fn mean_field(weights: &[f64]) -> Vec<f64> {
    let mut q = vec![1.0; weights.len()];
    let mut out = Vec::with_capacity(MAX_JUNK + 1);
    for _ in 0..=MAX_JUNK {
        let total: f64 = q.iter().zip(weights).map(|(q, w)| q * w).sum();
        out.push(total.max(0.0));
        if total <= 0.0 {
            continue;
        }
        for (qg, w) in q.iter_mut().zip(weights) {
            *qg -= *qg * w / total;
        }
    }
    out
}

fn merge(dist: Vec<(LState, f64)>) -> Vec<(LState, f64)> {
    if dist.len() < 2 {
        return dist;
    }
    let mut map: BTreeMap<LState, f64> = BTreeMap::new();
    for (s, p) in dist {
        *map.entry(s).or_default() += p;
    }
    map.into_iter().collect()
}

impl Model for Lumped<'_> {
    type S = LState;

    fn start(&self) -> LState {
        self.start.clone()
    }

    fn apply(&self, s: &LState, method: usize) -> Result<Vec<(LState, f64)>, ApplyError> {
        if self.unsupported(method) {
            return Err(ApplyError::TooLarge);
        }
        self.check(s, method).map_err(ApplyError::Blocked)?;
        let mut dist = vec![(s.clone(), 1.0)];
        for e in &self.engine.methods[method].effects {
            let mut next = Vec::with_capacity(dist.len());
            match e {
                CEffect::AddSpecial(_)
                | CEffect::RemoveSpecial(_)
                | CEffect::Fracture
                | CEffect::Foresee => {
                    return Err(ApplyError::TooLarge);
                }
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
                        let mut step = Vec::new();
                        for (s, p) in next {
                            let pool = self.pool(&s, *min_level, *affix);
                            let total: f64 = pool.iter().map(|(_, w)| w).sum();
                            if pool.is_empty() || total <= 0.0 {
                                step.push((s, p));
                                continue;
                            }
                            for (pick, w) in pool {
                                step.push((self.with(&s, pick), p * w / total));
                            }
                        }
                        next = merge(step);
                    }
                }
                CEffect::RemoveRandom(count, only) => {
                    next = dist;
                    for _ in 0..*count {
                        let mut step = Vec::new();
                        for (s, p) in next {
                            let n = self.removable(&s, *only);
                            if n == 0 {
                                step.push((s, p));
                                continue;
                            }
                            let q = p / n as f64;
                            for (i, (c, fr)) in s.rel.iter().enumerate() {
                                if !fr && only.is_none_or(|a| self.classes[*c as usize].affix == a)
                                {
                                    let mut t = s.clone();
                                    t.rel.remove(i);
                                    step.push((t, q));
                                }
                            }
                            for a in AFFIXES {
                                let j = s.junk[ai(a)];
                                if j > 0 && only.is_none_or(|o| o == a) {
                                    let mut t = s.clone();
                                    t.junk[ai(a)] -= 1;
                                    step.push((t, q * f64::from(j)));
                                }
                            }
                        }
                        next = merge(step);
                    }
                }
                CEffect::RerollValues => {
                    for (s, p) in dist {
                        let mut outs = vec![(s.clone(), p)];
                        for (i, (c, fr)) in s.rel.iter().enumerate() {
                            let Some(m) = self.classes[*c as usize].reroll else {
                                continue;
                            };
                            if *fr {
                                continue;
                            }
                            let pieces = &self.pieces[&m];
                            outs = outs
                                .into_iter()
                                .flat_map(|(t, q)| {
                                    pieces.iter().map(move |&(nc, r)| {
                                        let mut t = t.clone();
                                        t.rel[i].0 = nc;
                                        (t, q * r)
                                    })
                                })
                                .collect();
                        }
                        for (mut t, q) in outs {
                            t.rel.sort_unstable();
                            next.push((t, q));
                        }
                    }
                }
                CEffect::AddGuaranteed(list) => {
                    let Some(m) = self.guaranteed(list) else {
                        return Err(ApplyError::Blocked(Blocked::NoGuaranteedMod));
                    };
                    let affix = self.engine.mods[m].affix;
                    for (s, p) in dist {
                        let blocked = self.gmask.get(&m).is_some_and(|g| g & self.taken(&s) != 0);
                        if !self.free(&s, affix) || blocked {
                            next.push((s, p));
                            continue;
                        }
                        match self.pieces.get(&m) {
                            Some(pieces) => {
                                for &(c, q) in pieces {
                                    next.push((self.with(&s, Pick::Class(c)), p * q));
                                }
                            }
                            None => next.push((self.with(&s, Pick::Junk(affix)), p)),
                        }
                    }
                }
            }
            dist = merge(next);
        }
        Ok(dist)
    }

    fn sat(&self, s: &LState) -> u64 {
        self.sat_of(s)
    }

    fn has_free(&self, s: &LState, affix: Affix) -> bool {
        self.free(s, affix)
    }

    fn unwanted(&self, s: &LState, affix: Option<Affix>, target: u64) -> u32 {
        let rel = s
            .rel
            .iter()
            .filter(|(c, fr)| {
                let class = &self.classes[*c as usize];
                !fr && class.sat & target == 0 && affix.is_none_or(|a| class.affix == a)
            })
            .count() as u32;
        let junk: u32 = AFFIXES
            .iter()
            .filter(|a| affix.is_none_or(|x| x == **a))
            .map(|a| u32::from(s.junk[ai(*a)]))
            .sum();
        rel + junk
    }

    fn fractured_sat(&self, s: &LState) -> u64 {
        s.rel
            .iter()
            .filter(|(_, fr)| *fr)
            .fold(0, |acc, (c, _)| acc | self.classes[*c as usize].sat)
    }

    /// Desecration is left to the concrete model ([`supports`] refuses its methods).
    fn has_desecrated(&self, _: &LState) -> bool {
        false
    }

    fn approximate(&self) -> bool {
        self.approximate
    }
}

/// Whether the lumped model follows `method` on any base (see `Lumped::unsupported`).
pub(crate) fn supports(engine: &Engine, method: usize) -> bool {
    let def = &engine.methods[method];
    let r = &def.requires;
    r.min_total_mods == 0
        && r.max_fractured.is_none()
        && r.max_item_level.is_none()
        && r.any_tag.is_empty()
        && def.effects.iter().all(|e| match e {
            CEffect::AddSpecial(_)
            | CEffect::RemoveSpecial(_)
            | CEffect::Fracture
            | CEffect::Foresee => false,
            CEffect::AddGuaranteed(list) => list
                .iter()
                .all(|(_, m)| engine.data().limits.of(engine.mod_kind(*m)).is_none()),
            _ => true,
        })
}

/// Next states and their probabilities.
pub type Outcomes = Vec<(usize, f64)>;

/// One state of an [`Mdp`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MdpState {
    pub rarity: Rarity,
    /// Per target requirement, in target order.
    pub met: Vec<bool>,
    /// Every target requirement met.
    pub hit: bool,
    pub prefixes: u32,
    pub suffixes: u32,
    pub free_prefixes: u32,
    pub free_suffixes: u32,
}

/// One action of an [`Mdp`]: a method and what one use costs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MdpAction {
    pub method: String,
    pub name: String,
    /// Price of one use, in the prices' unit (unpriced items count as 0).
    pub cost: f64,
}

/// The crafting problem as a Markov decision process over lumped states, for solvers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mdp {
    pub states: Vec<MdpState>,
    pub actions: Vec<MdpAction>,
    /// `transitions[state][action]`: `None` when the action can't be used there, else the
    /// next states with their probabilities (summing to 1).
    pub transitions: Vec<Vec<Option<Outcomes>>>,
    pub start: usize,
    /// True when junk exclusivity is approximated (see the module docs).
    pub approximate: bool,
    pub missing_prices: Vec<String>,
}

impl Engine {
    /// The lumped MDP of crafting `start` toward `target` with `methods` (ids), every state
    /// reachable from `start`. More than `max_states` states is [`Error::TooLarge`].
    pub fn mdp(
        &self,
        start: &crate::target::Item,
        target: &crate::target::Target,
        methods: &[&str],
        prices: &dyn crate::evaluate::Prices,
        max_states: usize,
    ) -> Result<Mdp, Error> {
        let (ctx, st) = self.load(start)?;
        let reqs = self.target_reqs(start, target)?;
        if reqs.len() > 64 {
            return Err(Error::TooLarge);
        }
        let split = self.roll_split(&ctx, &reqs);
        let model = Lumped::new(self, &ctx, &st, &reqs, reqs.len(), &split)?;
        let ids: Vec<usize> = methods
            .iter()
            .map(|m| self.method(m))
            .collect::<Result<_, _>>()?;
        let mut missing = Vec::new();
        let actions = ids
            .iter()
            .map(|&i| {
                let def = &self.methods()[i];
                let cost = def
                    .cost_items()
                    .iter()
                    .map(|c| match prices.price(&c.item) {
                        Some(p) => p * f64::from(c.count),
                        None => {
                            if !missing.contains(&c.item) {
                                missing.push(c.item.clone());
                            }
                            0.0
                        }
                    })
                    .sum();
                MdpAction {
                    method: def.id.clone(),
                    name: def.name.clone(),
                    cost,
                }
            })
            .collect();

        let n_target = reqs.len();
        let full = if n_target == 64 {
            u64::MAX
        } else {
            (1u64 << n_target) - 1
        };
        let mut index: HashMap<LState, usize> = HashMap::new();
        let mut order: Vec<LState> = Vec::new();
        let mut transitions: Vec<Vec<Option<Outcomes>>> = Vec::new();
        let start_state = model.start();
        index.insert(start_state.clone(), 0);
        order.push(start_state);
        let mut at = 0;
        while at < order.len() {
            let s = order[at].clone();
            let mut row = Vec::with_capacity(ids.len());
            for &m in &ids {
                match model.apply(&s, m) {
                    Ok(dist) => {
                        let mut out = Vec::with_capacity(dist.len());
                        for (t, p) in dist {
                            let next = match index.get(&t) {
                                Some(&i) => i,
                                None => {
                                    if order.len() >= max_states {
                                        return Err(Error::TooLarge);
                                    }
                                    index.insert(t.clone(), order.len());
                                    order.push(t);
                                    order.len() - 1
                                }
                            };
                            out.push((next, p));
                        }
                        row.push(Some(out));
                    }
                    Err(ApplyError::Blocked(_)) => row.push(None),
                    Err(ApplyError::TooLarge) => return Err(Error::TooLarge),
                }
            }
            transitions.push(row);
            at += 1;
        }
        let states = order
            .iter()
            .map(|s| {
                let sat = model.sat(s);
                let (p, x) = model.counts(s);
                let rarity = model.rarity(s);
                MdpState {
                    rarity,
                    met: (0..n_target).map(|i| sat & (1 << i) != 0).collect(),
                    hit: sat & full == full,
                    prefixes: p,
                    suffixes: x,
                    free_prefixes: self
                        .rarity_limit(&ctx, rarity, Affix::Prefix)
                        .saturating_sub(p),
                    free_suffixes: self
                        .rarity_limit(&ctx, rarity, Affix::Suffix)
                        .saturating_sub(x),
                }
            })
            .collect();
        Ok(Mdp {
            states,
            actions,
            transitions,
            start: 0,
            approximate: model.approximate(),
            missing_prices: missing,
        })
    }
}
