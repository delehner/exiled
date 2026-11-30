//! The engine: validated data, the eligible mod pool and what one use of a method does.

use std::collections::HashMap;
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
    /// Every method: the data's, then one per (method, omen) pair.
    defs: Vec<MethodDef>,
    /// For the omen pairs: (method, omen) indices, by method index.
    variant_of: Vec<Option<(usize, usize)>>,
    /// Class tags + base tags, per base.
    base_tags: Vec<Vec<String>>,
    /// Affix caps, per base (the class's, else the dataset's).
    base_caps: Vec<RarityLimits>,
}

#[derive(Debug, Clone)]
struct CMod {
    affix: Affix,
    kind: ModKind,
    tags: Vec<String>,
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
    AddRandom(AddC),
    RemoveRandom(RemoveC),
    RerollValues,
    AddGuaranteed(Vec<(Vec<String>, usize)>),
    Fracture,
    Foresee,
}

#[derive(Debug, Clone)]
struct AddC {
    count: u32,
    min_level: u32,
    affix: Option<Affix>,
    pool: ModKind,
    tag: Option<String>,
    /// Options shown (1 = plain random addition).
    choose: u32,
    /// Extra rounds of options when none helps the target.
    rerolls: u32,
    make_room: bool,
    fill_first: Option<Affix>,
}

#[derive(Debug, Clone)]
struct RemoveC {
    count: u32,
    affix: Option<Affix>,
    kind: Option<ModKind>,
    lowest_level: bool,
}

/// What stays fixed during a craft: the base, its tags and item level.
#[derive(Debug, Clone)]
pub(crate) struct Ctx {
    tags: Vec<String>,
    caps: RarityLimits,
    item_level: u32,
    /// Mods that can roll on this base at this item level, with their weight.
    rollable: Vec<(usize, Weight)>,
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
}

/// A requirement with its group resolved.
#[derive(Debug, Clone)]
pub(crate) struct ReqC {
    group: u32,
    /// The side the group's mods are on, when they all agree.
    pub(crate) affix: Option<Affix>,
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
        let mut base_caps = Vec::with_capacity(data.bases.len());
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
        let pool = self.pool_of(&ctx, &st, &PoolQ::regular(min_mod_level, None));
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
        let def = &self.defs[mi];
        let mut out = StepChance {
            method: def.id.clone(),
            name: def.name.clone(),
            blocked: None,
            p_hit: None,
            added: Vec::new(),
        };
        let dist = match self.apply_exact(&ctx, &st, mi, &split, &reqs) {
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

    pub(crate) fn base(&self, id: &str) -> Result<usize, Error> {
        self.base_index
            .get(id)
            .copied()
            .ok_or_else(|| Error::Unknown {
                kind: "base",
                id: id.to_string(),
            })
    }

    pub(crate) fn rarity_limit(&self, ctx: &Ctx, rarity: Rarity, affix: Affix) -> u32 {
        ctx.caps.get(rarity).of(affix)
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
        let ctx = Ctx {
            tags,
            caps: self.base_caps[base],
            item_level: item.item_level,
            rollable,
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
            affix: self.group_affix(&r.group),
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

    pub(crate) fn affix_of(&self, m: usize) -> Affix {
        self.mods[m].affix
    }

    pub(crate) fn req_met_by(&self, r: &ReqC, inst: &Inst) -> bool {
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

    pub(crate) fn has_free(&self, ctx: &Ctx, st: &State, affix: Affix) -> bool {
        self.count(st, affix) < self.rarity_limit(ctx, st.rarity, affix)
    }

    fn count_kind(&self, st: &State, kind: ModKind) -> u32 {
        st.mods
            .iter()
            .filter(|i| self.mods[i.m].kind == kind)
            .count() as u32
    }

    fn at_limit(&self, st: &State, kind: ModKind) -> bool {
        self.data
            .limits
            .of(kind)
            .is_some_and(|l| self.count_kind(st, kind) >= l)
    }

    /// Mods meeting no unmet goal requirement are "useless" to the player's choice.
    fn useful(&self, goal: &[ReqC], st: &State, m: usize) -> bool {
        goal.iter()
            .any(|r| self.req_kind_matches(r, m) && !self.req_met(r, st))
    }

    /// For an addition that shows `n` options (independent weighted draws), keeping the most
    /// useful (useful first, then data order), with `rerolls` new rounds while none is useful:
    /// the chance each pool entry is the one added. `n = 1, rerolls = 0` is the plain draw.
    fn choice(
        &self,
        pool: &[(usize, Weight)],
        n: u32,
        rerolls: u32,
        goal: &[ReqC],
        st: &State,
    ) -> Vec<(usize, f64)> {
        let total: f64 = pool.iter().map(|(_, w)| w.value).sum();
        if n <= 1 && rerolls == 0 {
            return pool.iter().map(|&(m, w)| (m, w.value / total)).collect();
        }
        let mut ranked: Vec<(usize, f64, bool)> = pool
            .iter()
            .map(|&(m, w)| (m, w.value / total, self.useful(goal, st, m)))
            .collect();
        ranked.sort_by_key(|&(m, _, useful)| (!useful, m));
        let n = n.max(1) as i32;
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
    fn choice_sample(
        &self,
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
        let mut round = 0;
        loop {
            let mut best: Option<(bool, usize)> = None;
            for _ in 0..n.max(1) {
                let m = draw(rng);
                let key = (!self.useful(goal, st, m), m);
                if best.is_none_or(|b| key < b) {
                    best = Some(key);
                }
            }
            // `n >= 1`, so `best` is set.
            let (useless, m) = best.unwrap_or((true, pool[0].0));
            if !useless || round >= rerolls {
                return m;
            }
            round += 1;
        }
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

    fn pool_of(&self, ctx: &Ctx, st: &State, q: &PoolQ<'_>) -> Vec<(usize, Weight)> {
        if self.at_limit(st, q.kind) {
            return Vec::new();
        }
        let free_p = self.has_free(ctx, st, Affix::Prefix);
        let free_s = self.has_free(ctx, st, Affix::Suffix);
        ctx.rollable
            .iter()
            .filter(|(m, _)| {
                let d = &self.mods[*m];
                d.kind == q.kind
                    && d.level >= q.min_level
                    && q.affix.is_none_or(|a| a == d.affix)
                    && q.tag.is_none_or(|t| d.tags.iter().any(|x| x == t))
                    && match d.affix {
                        Affix::Prefix => free_p,
                        Affix::Suffix => free_s,
                    }
                    && !self.group_taken(st, *m)
            })
            .copied()
            .collect()
    }

    /// The pool one addition of `a` draws from, `fill_first` applied.
    fn add_pool(&self, ctx: &Ctx, st: &State, a: &AddC) -> Vec<(usize, Weight)> {
        let q = PoolQ {
            min_level: a.min_level,
            affix: a.affix,
            kind: a.pool,
            tag: a.tag.as_deref(),
        };
        if let Some(first) = a.fill_first
            && q.affix.is_none_or(|x| x == first)
            && self.has_free(ctx, st, first)
        {
            let only = self.pool_of(
                ctx,
                st,
                &PoolQ {
                    affix: Some(first),
                    ..q
                },
            );
            if !only.is_empty() {
                return only;
            }
        }
        self.pool_of(ctx, st, &q)
    }

    /// Whether an addition of `a` first removes a mod to make room.
    fn needs_room(&self, ctx: &Ctx, st: &State, a: &AddC) -> bool {
        a.make_room
            && !self.has_free(ctx, st, Affix::Prefix)
            && !self.has_free(ctx, st, Affix::Suffix)
            && !self.at_limit(st, a.pool)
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

    fn plain_remove(only: Option<Affix>) -> RemoveC {
        RemoveC {
            count: 1,
            affix: only,
            kind: None,
            lowest_level: false,
        }
    }

    /// Indices of the mods a removal can pick (each equally likely).
    fn removable_idx(&self, st: &State, r: &RemoveC) -> Vec<usize> {
        let idx: Vec<usize> = (0..st.mods.len())
            .filter(|&i| {
                let inst = &st.mods[i];
                let d = &self.mods[inst.m];
                !inst.fractured
                    && r.affix.is_none_or(|a| d.affix == a)
                    && r.kind.is_none_or(|k| d.kind == k)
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

    fn guaranteed(&self, ctx: &Ctx, list: &[(Vec<String>, usize)]) -> Option<usize> {
        list.iter()
            .find(|(tags, _)| tags.iter().all(|t| ctx.tags.contains(t)))
            .map(|(_, m)| *m)
    }

    fn can_add(&self, ctx: &Ctx, st: &State, m: usize) -> bool {
        self.has_free(ctx, st, self.mods[m].affix)
            && !self.group_taken(st, m)
            && !self.at_limit(st, self.mods[m].kind)
    }

    /// Whether `method` can be used on the item (same answer for exact and sampled use).
    pub(crate) fn check(&self, ctx: &Ctx, st: &State, method: usize) -> Result<(), Blocked> {
        let def = &self.methods[method];
        let req = &def.requires;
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
                    changed |= *r != probe.rarity;
                    probe.rarity = *r;
                }
                CEffect::RemoveRandom(r) => {
                    if !self.removable_idx(&probe, r).is_empty() {
                        changed = true;
                        removed = true;
                    }
                }
                CEffect::AddRandom(a) => {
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

    /// Every outcome of one use, with its probability. `goal`: the requirements the player
    /// chooses for when an effect shows options (desecration's reveal).
    pub(crate) fn apply_exact(
        &self,
        ctx: &Ctx,
        st: &State,
        method: usize,
        split: &RollSplit,
        goal: &[ReqC],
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
                CEffect::AddRandom(a) => {
                    next = dist;
                    if a.make_room {
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            if self.needs_room(ctx, &s, a) {
                                self.remove_exact(&s, p, &Self::plain_remove(None), &mut step);
                            } else {
                                step.push((s, p));
                            }
                        }
                        next = merge(step);
                    }
                    for _ in 0..a.count {
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            let pool = self.add_pool(ctx, &s, a);
                            if pool.is_empty() {
                                step.push((s, p));
                                continue;
                            }
                            for (m, q) in self.choice(&pool, a.choose, a.rerolls, goal, &s) {
                                let pw = p * q;
                                for (vals, r) in split.of(m) {
                                    step.push((with(&s, m, vals.clone()), pw * r));
                                }
                            }
                        }
                        next = merge(step);
                    }
                }
                CEffect::RemoveRandom(r) => {
                    next = dist;
                    for _ in 0..r.count {
                        let mut step = Vec::with_capacity(next.len());
                        for (s, p) in next {
                            self.remove_exact(&s, p, r, &mut step);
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
                        if self.can_add(ctx, &s, m) {
                            for (vals, q) in split.of(m) {
                                next.push((with(&s, m, vals.clone()), p * q));
                            }
                        } else {
                            next.push((s, p));
                        }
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
            dist = merge(next);
        }
        Ok(dist)
    }

    fn remove_exact(&self, s: &State, p: f64, r: &RemoveC, out: &mut Dist) {
        let idx = self.removable_idx(s, r);
        if idx.is_empty() {
            out.push((s.clone(), p));
            return;
        }
        let q = p / idx.len() as f64;
        for i in idx {
            let mut t = s.clone();
            t.mods.remove(i);
            out.push((t, q));
        }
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
                CEffect::AddRandom(a) => {
                    if self.needs_room(ctx, &s, a) {
                        let idx = self.removable_idx(&s, &Self::plain_remove(None));
                        Self::remove_sample(&mut s, &idx, rng);
                    }
                    for _ in 0..a.count {
                        let pool = self.add_pool(ctx, &s, a);
                        if pool.is_empty() {
                            break;
                        }
                        let chosen = self.choice_sample(&pool, a.choose, a.rerolls, goal, &s, rng);
                        let vals = self.roll(chosen, rng);
                        s = with(&s, chosen, vals);
                    }
                }
                CEffect::RemoveRandom(r) => {
                    for _ in 0..r.count {
                        let idx = self.removable_idx(&s, r);
                        if idx.is_empty() {
                            break;
                        }
                        Self::remove_sample(&mut s, &idx, rng);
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

fn fractured(s: &State, i: usize) -> State {
    let mut t = s.clone();
    t.mods[i].fractured = true;
    t.mods.sort();
    t
}

/// Merges equal states; the result is sorted, so the order (and every sum built on it) does
/// not depend on hashing.
pub(crate) fn merge(dist: Dist) -> Dist {
    if dist.len() < 2 {
        return dist;
    }
    let mut map: HashMap<State, f64> = HashMap::with_capacity(dist.len());
    for (s, p) in dist {
        *map.entry(s).or_default() += p;
    }
    let mut out: Dist = map.into_iter().collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What a random addition may pick.
#[derive(Debug, Clone, Copy)]
struct PoolQ<'a> {
    min_level: u32,
    affix: Option<Affix>,
    kind: ModKind,
    tag: Option<&'a str>,
}

impl PoolQ<'_> {
    fn regular(min_level: u32, affix: Option<Affix>) -> Self {
        Self {
            min_level,
            affix,
            kind: ModKind::Regular,
            tag: None,
        }
    }
}

fn sort_chances(v: &mut [ModChance]) {
    v.sort_by(|a, b| {
        b.probability
            .total_cmp(&a.probability)
            .then_with(|| a.id.cmp(&b.id))
    });
}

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
            } => {
                if *count == 0 {
                    return bad("add_random count 0".into());
                }
                if *pool == ModKind::Crafted {
                    return bad("crafted mods are only added by add_guaranteed".into());
                }
                CEffect::AddRandom(AddC {
                    count: *count,
                    min_level: *min_mod_level,
                    affix: *affix,
                    pool: *pool,
                    tag: None,
                    choose: (*choose_from).max(1),
                    rerolls: 0,
                    make_room: *make_room,
                    fill_first: None,
                })
            }
            Effect::RemoveRandom { count, affix } => {
                if *count == 0 {
                    return bad("remove_random count 0".into());
                }
                CEffect::RemoveRandom(RemoveC {
                    count: *count,
                    affix: *affix,
                    kind: None,
                    lowest_level: false,
                })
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

/// A method's effects with an omen applied; every modifier must change at least one effect.
fn with_omen(effects: &[CEffect], omen: &OmenDef) -> Result<Vec<CEffect>, String> {
    let mut out = effects.to_vec();
    for modifier in &omen.modifiers {
        let mut hit = false;
        for e in &mut out {
            match (modifier, e) {
                (
                    OmenModifier::OnlyAffix {
                        on: OmenOn::Add,
                        affix,
                    },
                    CEffect::AddRandom(a),
                ) => {
                    a.affix = Some(*affix);
                    hit = true;
                }
                (
                    OmenModifier::OnlyAffix {
                        on: OmenOn::Remove,
                        affix,
                    },
                    CEffect::RemoveRandom(r),
                ) => {
                    r.affix = Some(*affix);
                    hit = true;
                }
                (
                    OmenModifier::SetCount {
                        on: OmenOn::Add,
                        count,
                    },
                    CEffect::AddRandom(a),
                ) => {
                    a.count = *count;
                    hit = true;
                }
                (
                    OmenModifier::SetCount {
                        on: OmenOn::Remove,
                        count,
                    },
                    CEffect::RemoveRandom(r),
                ) => {
                    r.count = *count;
                    hit = true;
                }
                (OmenModifier::RemoveLowestLevel, CEffect::RemoveRandom(r)) => {
                    r.lowest_level = true;
                    hit = true;
                }
                (OmenModifier::RemoveOnlyKind { kind }, CEffect::RemoveRandom(r)) => {
                    r.kind = Some(*kind);
                    hit = true;
                }
                (OmenModifier::FillFirst { affix }, CEffect::AddRandom(a)) => {
                    a.fill_first = Some(*affix);
                    hit = true;
                }
                (OmenModifier::RequireTag { tag }, CEffect::AddRandom(a)) => {
                    a.tag = Some(tag.clone());
                    hit = true;
                }
                (OmenModifier::RerollChoices { times }, CEffect::AddRandom(a)) if a.choose > 1 => {
                    a.rerolls += *times;
                    hit = true;
                }
                _ => {}
            }
        }
        if let OmenModifier::SetCount { count: 0, .. } = modifier {
            return Err("set_count 0".into());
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
