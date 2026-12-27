//! Pricing a strategy: exact evaluation of one attempt, Monte Carlo over whole crafts, and
//! the cost of reaching the target.
//!
//! Attempts are independent and each starts from a new base, so with `p` the chance an
//! attempt hits, the number of attempts is geometric (mean `1/p`) and, by Wald's identity,
//! the expected total cost is the expected cost of one attempt divided by `p`.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::engine::{ApplyError, Ctx, Engine, Error, ReqC, RollSplit, State};
use crate::lumped::Lumped;
use crate::model::{Concrete, Model};
use crate::rng::Rng;
use crate::strategy::{CondC, Instr, Strategy, compile_with_nodes};
use crate::target::{Item, Target};
use crate::weights::WeightsOrigin;

/// Live prices, by the name methods list in their cost (e.g. `"Exalted Orb"`), all in one
/// unit. `pricing::Snapshot::currency_value` fits through [`FnPrices`].
pub trait Prices {
    fn price(&self, item: &str) -> Option<f64>;
}

impl Prices for HashMap<String, f64> {
    fn price(&self, item: &str) -> Option<f64> {
        self.get(item).copied()
    }
}

impl Prices for BTreeMap<String, f64> {
    fn price(&self, item: &str) -> Option<f64> {
        self.get(item).copied()
    }
}

/// Prices from a closure: `FnPrices(|name| snapshot.currency_value(name))`.
pub struct FnPrices<F>(pub F);

impl<F: Fn(&str) -> Option<f64>> Prices for FnPrices<F> {
    fn price(&self, item: &str) -> Option<f64> {
        (self.0)(item)
    }
}

/// How much of one item the craft is expected to use.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Usage {
    pub item: String,
    /// Expected count until the target is hit (attempts that failed included).
    pub count: f64,
}

/// Which model the exact figures come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExactModel {
    /// Every concrete item (small pools): exact.
    Concrete,
    /// Lumped states relative to the target (real pools); see [`crate::lumped`].
    Lumped,
}

/// Exact figures, from walking every outcome of an attempt.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estimate {
    /// Chance one attempt ends with the target.
    pub p_hit: f64,
    /// `1 / p_hit`; `None` when the target can't be reached this way.
    pub expected_attempts: Option<f64>,
    /// Expected cost of one attempt, base included.
    pub cost_per_attempt: f64,
    /// Expected total cost until the target is hit.
    pub expected_cost: Option<f64>,
    /// Standard deviation of the total cost (the risk).
    pub cost_std_dev: Option<f64>,
    /// Expected currency used until the target is hit (bases not included).
    pub usage: Vec<Usage>,
    pub model: ExactModel,
    /// True when the lumped model approximated junk exclusivity.
    pub approximate: bool,
}

/// Why a simulation stopped before running every craft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SimStop {
    Cancelled,
    TimeBudget,
    StepBudget,
}

/// Figures from simulating whole crafts (attempts until a hit).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Simulation {
    pub seed: u64,
    /// Crafts started.
    pub runs: u32,
    /// Crafts that hit the target within `max_attempts`.
    pub finished: u32,
    pub attempts: u64,
    pub hits: u64,
    /// `hits / attempts`.
    pub p_hit: f64,
    /// `attempts / hits` (Wald), over every attempt, unfinished crafts included.
    pub mean_attempts: Option<f64>,
    /// Total cost of every attempt over `hits` (Wald): unbiased even when crafts were cut off.
    pub mean_cost: Option<f64>,
    /// Over finished crafts; `None` when some were cut off (it would be biased low).
    pub cost_std_dev: Option<f64>,
    pub p10_cost: Option<f64>,
    pub p50_cost: Option<f64>,
    pub p90_cost: Option<f64>,
    /// 5th, 10th ... 95th percentile of the total cost (19 values), when some craft hit.
    pub quantiles: Vec<f64>,
    /// Some crafts were cut off (by `max_attempts` or a budget): their cost so far is used,
    /// so the percentiles are lower bounds.
    pub censored: bool,
    pub stopped: Option<SimStop>,
}

#[derive(Debug, Clone)]
pub struct SimOptions {
    pub runs: u32,
    pub seed: u64,
    /// A craft that has not hit after this many attempts is cut off; when none of the first
    /// 10 crafts hits at all, the rest are not run.
    pub max_attempts: u32,
    /// Strategy steps for the whole simulation.
    pub max_steps: u64,
    /// Wall-clock budget for the whole simulation.
    pub time_budget: Option<Duration>,
    /// Set to stop early (checked between attempts).
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for SimOptions {
    fn default() -> Self {
        Self {
            runs: 2_000,
            seed: 0x5EED,
            max_attempts: 10_000,
            max_steps: 20_000_000,
            time_budget: Some(Duration::from_secs(10)),
            cancel: None,
        }
    }
}

/// Everything about one strategy for one target.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evaluation {
    pub strategy: String,
    /// Where the crafting data came from and its league: the figures are estimates from it.
    pub source: String,
    pub league: String,
    /// `None` when there are too many item states (the simulation still runs).
    pub exact: Option<Estimate>,
    pub simulated: Simulation,
    /// Items without a price, counted as free (the base's name when its price is unknown).
    pub missing_prices: Vec<String>,
    /// Target requirements no mod can meet on this base (labels): the target is unreachable.
    pub unreachable: Vec<String>,
    /// Where the probabilities' weights come from.
    pub weights: WeightsOrigin,
    /// The strategy as flow steps with the simulation's per-step figures (budgeted
    /// evaluation only).
    pub flow: Vec<domain::FlowStep>,
    /// What the simulation saw at each step, for the optimizer to build the flow of the plans it
    /// keeps (budgeted evaluation only).
    #[serde(skip)]
    pub(crate) trace: Option<Trace>,
}

/// Crafts after which a simulation with no hit at all gives up.
const EARLY_STOP_RUNS: u32 = 10;

/// Item states the exact evaluation may visit before giving up.
const EXACT_BUDGET: usize = 200_000;
/// Deepest chain of method uses the exact evaluation follows (bounded recursion).
const MAX_DEPTH: u64 = 256;
/// Pools up to this many mods are evaluated on concrete items, bigger ones lumped.
const CONCRETE_POOL_LIMIT: usize = 48;

/// A strategy compiled against the engine, a starting item and a target.
struct Plan<'a> {
    engine: &'a Engine,
    ctx: Ctx,
    start: State,
    program: Vec<Instr>,
    /// The strategy step (pre-order number) each instruction came from.
    node_of: Vec<u32>,
    /// Target requirements first (`..n_target`), then those of the strategy's conditions.
    reqs: Vec<ReqC>,
    n_target: usize,
    stop_on_hit: bool,
    split: RollSplit,
    /// Price of one use, per method index.
    use_price: Vec<f64>,
    /// Method index → index among the strategy's methods.
    local: Vec<Option<usize>>,
    /// The strategy's methods (indices), in order of first use.
    used: Vec<usize>,
    base_price: f64,
    missing_prices: Vec<String>,
    /// When the exact walk must give up (the optimizer's deadline): past it the walk stops
    /// and sets `exact_cut`, so a search never overruns its time budget in one evaluation.
    deadline: Option<Instant>,
    /// The exact walk stopped at `deadline` (not because the strategy is too large).
    exact_cut: std::cell::Cell<bool>,
}

impl<'a> Plan<'a> {
    fn past_deadline(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
    }

    fn new(
        engine: &'a Engine,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
    ) -> Result<Self, Error> {
        let (ctx, st) = engine.load(start)?;
        let mut reqs = engine.target_reqs(start, target)?;
        let n_target = reqs.len();
        let mut extra: Vec<ReqC> = Vec::new();
        let (program, node_of) =
            compile_with_nodes(&strategy.steps, &mut |m| engine.method(m), &mut |r| {
                extra.push(engine.requirement(r)?);
                Ok(n_target + extra.len() - 1)
            })?;
        reqs.extend(extra);
        for instr in &program {
            if let Instr::Foresee { lock, .. } = instr
                && !engine.foresees(*lock)
            {
                return Err(Error::InvalidStrategy(format!(
                    "`{}` is not a foresight method (its only effect must be `foresee`)",
                    engine.methods()[*lock].id
                )));
            }
        }
        let split = engine.roll_split(&ctx, &reqs);

        let mut missing = Vec::new();
        let use_price = engine
            .methods()
            .iter()
            .map(|m| {
                m.cost_items()
                    .iter()
                    .map(|c| match prices.price(&c.item) {
                        Some(p) => p * f64::from(c.count),
                        None => {
                            if strategy.methods().contains(&m.id.as_str())
                                && !missing.contains(&c.item)
                            {
                                missing.push(c.item.clone());
                            }
                            0.0
                        }
                    })
                    .sum()
            })
            .collect();
        let used: Vec<usize> = strategy
            .methods()
            .iter()
            .map(|m| engine.method(m))
            .collect::<Result<_, _>>()?;
        let mut local = vec![None; engine.methods().len()];
        for (j, &m) in used.iter().enumerate() {
            local[m] = Some(j);
        }
        let base_price = match base_price {
            Some(p) => p,
            None => {
                let i = engine.base(&start.base)?;
                missing.push(engine.data().bases[i].name.clone());
                0.0
            }
        };
        Ok(Self {
            engine,
            ctx,
            start: st,
            program,
            node_of,
            reqs,
            n_target,
            stop_on_hit: strategy.stop_on_hit,
            split,
            use_price,
            local,
            used,
            base_price,
            missing_prices: missing,
            deadline: None,
            exact_cut: std::cell::Cell::new(false),
        })
    }

    /// Target slots filled on `st` (bit per slot, each by a different mod).
    fn met_target(&self, st: &State) -> u64 {
        self.engine
            .met_mask(&self.ctx, &self.reqs[..self.n_target], self.n_target, st)
    }

    fn goal(&self) -> &[ReqC] {
        &self.reqs[..self.n_target]
    }

    fn hit(&self, st: &State) -> bool {
        self.engine
            .all_met(&self.ctx, &self.reqs[..self.n_target], st)
    }

    fn holds(&self, c: &CondC, st: &State) -> bool {
        match c {
            CondC::TargetHit => self.hit(st),
            CondC::TargetMods(k) => self.met_target(st).count_ones() >= *k,
            CondC::HasMod(i) if *i < self.n_target => self.met_target(st) & (1 << i) != 0,
            CondC::HasMod(i) => self.engine.req_met(&self.ctx, &self.reqs[*i], st),
            CondC::FreeAffix(a) => self.engine.has_free(&self.ctx, st, *a),
            CondC::MissingTarget(a) => {
                let met = self.met_target(st);
                self.reqs[..self.n_target]
                    .iter()
                    .enumerate()
                    .any(|(i, r)| r.affix == Some(*a) && met & (1 << i) == 0)
            }
            CondC::UnwantedMods(a, k) => {
                st.mods
                    .iter()
                    .filter(|i| !i.fractured && a.is_none_or(|a| self.engine.affix_of(i.m) == a))
                    .filter(|i| {
                        !self.reqs[..self.n_target]
                            .iter()
                            .any(|r| self.engine.req_met_by(&self.ctx, r, i))
                    })
                    .count() as u32
                    >= *k
            }
            CondC::HasDesecrated => self.engine.has_desecrated(st),
            CondC::TargetModFractured => st.mods.iter().any(|i| {
                i.fractured
                    && self.reqs[..self.n_target]
                        .iter()
                        .any(|r| self.engine.req_met_by(&self.ctx, r, i))
            }),
            CondC::Not(c) => !self.holds(c, st),
            CondC::All(cs) => cs.iter().all(|c| self.holds(c, st)),
            CondC::Any(cs) => cs.iter().any(|c| self.holds(c, st)),
        }
    }

    /// Longest chain of method uses one attempt can make (jumps only go forward).
    fn depth_bound(&self) -> u64 {
        self.program
            .iter()
            .map(|i| match i {
                Instr::UseUntil { max_uses, .. } => u64::from(*max_uses),
                Instr::Foresee { .. } => 1,
                _ => 1,
            })
            .sum()
    }
}

/// Moments of what is left of an attempt from some point on, split by how it ends.
/// `s1`/`s2`: E[C·1{hit}] and E[C²·1{hit}] (C = cost from here); `f1`/`f2` the same for a
/// miss; `su`/`fu`: expected uses of each of the strategy's methods times the hit/miss
/// indicator.
#[derive(Debug, Clone)]
struct Moments {
    ps: f64,
    s1: f64,
    s2: f64,
    pf: f64,
    f1: f64,
    f2: f64,
    su: Vec<f64>,
    fu: Vec<f64>,
}

impl Moments {
    fn leaf(hit: bool, methods: usize) -> Self {
        Self {
            ps: if hit { 1.0 } else { 0.0 },
            pf: if hit { 0.0 } else { 1.0 },
            s1: 0.0,
            s2: 0.0,
            f1: 0.0,
            f2: 0.0,
            su: vec![0.0; methods],
            fu: vec![0.0; methods],
        }
    }

    fn zero(methods: usize) -> Self {
        let mut m = Self::leaf(false, methods);
        m.pf = 0.0;
        m
    }

    /// Adds `p ×` (this child after paying `c` for one use of each of the strategy's methods
    /// `locals`).
    fn add(&mut self, p: f64, c: f64, locals: &[usize], child: &Moments) {
        self.ps += p * child.ps;
        self.s1 += p * (child.s1 + c * child.ps);
        self.s2 += p * (child.s2 + 2.0 * c * child.s1 + c * c * child.ps);
        self.pf += p * child.pf;
        self.f1 += p * (child.f1 + c * child.pf);
        self.f2 += p * (child.f2 + 2.0 * c * child.f1 + c * c * child.pf);
        for j in 0..self.su.len() {
            let own = locals.iter().filter(|&&l| l == j).count() as f64;
            self.su[j] += p * (child.su[j] + own * child.ps);
            self.fu[j] += p * (child.fu[j] + own * child.pf);
        }
    }
}

/// [`Engine::evaluate_budget`]'s answer.
pub(crate) struct Budgeted {
    pub evaluation: Evaluation,
    /// Chance of finishing within the spending budget, when one was given.
    pub within: Option<f64>,
    /// The exact walk stopped at the deadline (the evaluation has no exact figures because
    /// time ran out, not because the strategy is too large).
    pub exact_cut: bool,
}

struct Exact<'p, 'a, M: Model> {
    plan: &'p Plan<'a>,
    model: &'p M,
    target: u64,
    memo: HashMap<(usize, u32, M::S), Moments>,
    /// Calls of `eval`, so the clock is read only every [`DEADLINE_CHECK_EVERY`] of them.
    calls: u32,
}

/// How many `eval` calls the exact walk makes between two reads of the clock.
const DEADLINE_CHECK_EVERY: u32 = 16;

impl<M: Model> Exact<'_, '_, M> {
    fn hit(&self, s: &M::S) -> bool {
        self.model.sat(s) & self.target == self.target
    }

    fn holds(&self, c: &CondC, s: &M::S) -> bool {
        match c {
            CondC::TargetHit => self.hit(s),
            CondC::TargetMods(k) => (self.model.sat(s) & self.target).count_ones() >= *k,
            CondC::HasMod(i) => self.model.sat(s) & (1 << i) != 0,
            CondC::FreeAffix(a) => self.model.has_free(s, *a),
            CondC::MissingTarget(a) => {
                let sat = self.model.sat(s);
                self.plan.reqs[..self.plan.n_target]
                    .iter()
                    .enumerate()
                    .any(|(i, r)| r.affix == Some(*a) && sat & (1 << i) == 0)
            }
            CondC::UnwantedMods(a, k) => self.model.unwanted(s, *a, self.target) >= *k,
            CondC::TargetModFractured => self.model.fractured_sat(s) & self.target != 0,
            CondC::HasDesecrated => self.model.has_desecrated(s),
            CondC::Not(c) => !self.holds(c, s),
            CondC::All(cs) => cs.iter().all(|c| self.holds(c, s)),
            CondC::Any(cs) => cs.iter().any(|c| self.holds(c, s)),
        }
    }

    fn eval(&mut self, pc: usize, k: u32, s: &M::S) -> Result<Moments, Error> {
        let plan = self.plan;
        self.calls = self.calls.wrapping_add(1);
        // The first call and every DEADLINE_CHECK_EVERY-th one read the clock.
        if self.calls % DEADLINE_CHECK_EVERY == 1 && plan.past_deadline() {
            plan.exact_cut.set(true);
            return Err(Error::TooLarge);
        }
        let n = plan.used.len();
        if plan.stop_on_hit && self.hit(s) {
            return Ok(Moments::leaf(true, n));
        }
        let Some(instr) = plan.program.get(pc) else {
            return Ok(Moments::leaf(self.hit(s), n));
        };
        let key = (pc, k, s.clone());
        if let Some(m) = self.memo.get(&key) {
            return Ok(m.clone());
        }
        let out = match instr {
            Instr::Use(m) => self.use_method(*m, s, (pc + 1, 0), (pc + 1, 0))?,
            Instr::UseUntil {
                method,
                until,
                max_uses,
            } => {
                if k >= *max_uses || self.holds(until, s) {
                    self.eval(pc + 1, 0, s)?
                } else {
                    self.use_method(*method, s, (pc, k + 1), (pc + 1, 0))?
                }
            }
            Instr::JumpUnless { condition, to } => {
                if self.holds(condition, s) {
                    self.eval(pc + 1, 0, s)?
                } else {
                    self.eval(*to, 0, s)?
                }
            }
            Instr::Jump(to) => self.eval(*to, 0, s)?,
            Instr::Foresee {
                lock,
                options,
                accept,
                otherwise,
            } => {
                let lock_price = plan.use_price[*lock];
                let lock_local = plan.local[*lock].unwrap_or(usize::MAX);
                let mut out = Moments::zero(n);
                let mut left = 1.0;
                for &o in options {
                    let dist = match self.model.apply(s, o) {
                        Ok(d) => d,
                        Err(ApplyError::Blocked(_)) => continue,
                        Err(ApplyError::TooLarge) => return Err(Error::TooLarge),
                    };
                    let o_local = plan.local[o].unwrap_or(usize::MAX);
                    let mut taken = 0.0;
                    for (t, p) in &dist {
                        if self.holds(accept, t) {
                            let child = self.eval(pc + 1, 0, t)?;
                            out.add(
                                left * p,
                                lock_price + plan.use_price[o],
                                &[lock_local, o_local],
                                &child,
                            );
                            taken += p;
                        }
                    }
                    left *= 1.0 - taken;
                }
                if left > 0.0 {
                    let child = self.eval(*otherwise, 0, s)?;
                    out.add(left, lock_price, &[lock_local], &child);
                }
                out
            }
            Instr::Restart => Moments::leaf(false, n),
            Instr::Stop => Moments::leaf(self.hit(s), n),
        };
        if self.memo.len() >= EXACT_BUDGET {
            return Err(Error::TooLarge);
        }
        self.memo.insert(key, out.clone());
        Ok(out)
    }

    /// One use of `method`, continuing at `next` (or at `skip` when it can't be used).
    fn use_method(
        &mut self,
        method: usize,
        s: &M::S,
        next: (usize, u32),
        skip: (usize, u32),
    ) -> Result<Moments, Error> {
        let dist = match self.model.apply(s, method) {
            Ok(d) => d,
            Err(ApplyError::Blocked(_)) => return self.eval(skip.0, skip.1, s),
            Err(ApplyError::TooLarge) => return Err(Error::TooLarge),
        };
        let plan = self.plan;
        let c = plan.use_price[method];
        let local = plan.local[method].unwrap_or(usize::MAX);
        let mut out = Moments::zero(plan.used.len());
        for (t, p) in &dist {
            let child = self.eval(next.0, next.1, t)?;
            out.add(*p, c, &[local], &child);
        }
        Ok(out)
    }
}

/// One simulated attempt.
enum Attempt {
    Hit(f64),
    Miss(f64),
    /// The step budget ran out mid-attempt.
    OutOfSteps(f64),
}

/// What simulated attempts did at each strategy step, for the flow chart.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Trace {
    /// Attempts that reached the step.
    pub(crate) reach: Vec<u64>,
    /// Methods applied at the step (for a foresight, the options applied).
    pub(crate) uses: Vec<u64>,
    /// Foresight locks used at the step.
    pub(crate) locks: Vec<u64>,
    /// What the step spent, locks and options included.
    pub(crate) spent: Vec<f64>,
    /// Applications that raised the number of target mods on the item.
    pub(crate) progress: Vec<u64>,
    /// Attempts that ended at the step, with and without the target.
    pub(crate) ends_hit: Vec<u64>,
    pub(crate) ends_miss: Vec<u64>,
    /// Attempts that finished (hit or miss), as [`Simulation::attempts`] counts them.
    pub(crate) attempts: u64,
    /// Too few attempts, or the simulation stopped early: the figures are rough.
    pub(crate) approximate: bool,
    seen: Vec<u64>,
}

impl Trace {
    pub(crate) fn new(nodes: u32) -> Self {
        let n = nodes as usize;
        Self {
            reach: vec![0; n],
            uses: vec![0; n],
            locks: vec![0; n],
            spent: vec![0.0; n],
            progress: vec![0; n],
            ends_hit: vec![0; n],
            ends_miss: vec![0; n],
            attempts: 0,
            approximate: false,
            seen: vec![0; n],
        }
    }

    fn arrive(&mut self, node: usize) {
        if self.seen[node] != self.attempts {
            self.seen[node] = self.attempts;
            self.reach[node] += 1;
        }
    }

    fn end(&mut self, node: Option<usize>, hit: bool) {
        if let Some(n) = node {
            if hit {
                self.ends_hit[n] += 1;
            } else {
                self.ends_miss[n] += 1;
            }
        }
    }
}

fn attempt(
    plan: &Plan<'_>,
    rng: &mut Rng,
    steps: &mut u64,
    max_steps: u64,
    mut trace: Option<&mut Trace>,
) -> Attempt {
    let mut st = plan.start.clone();
    let mut cost = 0.0;
    let mut pc = 0;
    let mut k = 0u32;
    let mut last: Option<usize> = None;
    if let Some(t) = trace.as_deref_mut() {
        t.attempts += 1;
    }
    let mut met_now: Option<usize> = None;
    let met = |st: &State| plan.met_target(st).count_ones() as usize;
    loop {
        if plan.stop_on_hit && plan.hit(&st) {
            if let Some(t) = trace.as_deref_mut() {
                t.end(last, true);
            }
            return Attempt::Hit(cost);
        }
        let Some(instr) = plan.program.get(pc) else {
            let hit = plan.hit(&st);
            if let Some(t) = trace.as_deref_mut() {
                t.end(last, hit);
            }
            return if hit {
                Attempt::Hit(cost)
            } else {
                Attempt::Miss(cost)
            };
        };
        *steps += 1;
        if *steps > max_steps {
            if let Some(t) = trace.as_deref_mut() {
                t.attempts -= 1;
            }
            return Attempt::OutOfSteps(cost);
        }
        let node = plan.node_of[pc] as usize;
        if let Some(t) = trace.as_deref_mut() {
            t.arrive(node);
        }
        match instr {
            Instr::Use(m) => {
                if let Ok(next) = plan
                    .engine
                    .apply_sample(&plan.ctx, &st, *m, plan.goal(), rng)
                {
                    let before = trace.is_some().then(|| met_now.unwrap_or_else(|| met(&st)));
                    st = next;
                    cost += plan.use_price[*m];
                    last = Some(node);
                    if let (Some(t), Some(b)) = (trace.as_deref_mut(), before) {
                        let after = met(&st);
                        met_now = Some(after);
                        t.uses[node] += 1;
                        t.spent[node] += plan.use_price[*m];
                        t.progress[node] += u64::from(after > b);
                    }
                }
                pc += 1;
            }
            Instr::UseUntil {
                method,
                until,
                max_uses,
            } => {
                if k >= *max_uses || plan.holds(until, &st) {
                    pc += 1;
                    k = 0;
                } else if let Ok(next) =
                    plan.engine
                        .apply_sample(&plan.ctx, &st, *method, plan.goal(), rng)
                {
                    let before = trace.is_some().then(|| met_now.unwrap_or_else(|| met(&st)));
                    st = next;
                    cost += plan.use_price[*method];
                    k += 1;
                    last = Some(node);
                    if let (Some(t), Some(b)) = (trace.as_deref_mut(), before) {
                        let after = met(&st);
                        met_now = Some(after);
                        t.uses[node] += 1;
                        t.spent[node] += plan.use_price[*method];
                        t.progress[node] += u64::from(after > b);
                    }
                } else {
                    pc += 1;
                    k = 0;
                }
            }
            Instr::JumpUnless { condition, to } => {
                pc = if plan.holds(condition, &st) {
                    pc + 1
                } else {
                    *to
                };
            }
            Instr::Jump(to) => pc = *to,
            Instr::Foresee {
                lock,
                options,
                accept,
                otherwise,
            } => {
                cost += plan.use_price[*lock];
                let before = trace.is_some().then(|| met_now.unwrap_or_else(|| met(&st)));
                if let Some(t) = trace.as_deref_mut() {
                    t.locks[node] += 1;
                    t.spent[node] += plan.use_price[*lock];
                }
                let mut taken = false;
                for &o in options {
                    if let Ok(next) = plan
                        .engine
                        .apply_sample(&plan.ctx, &st, o, plan.goal(), rng)
                        && plan.holds(accept, &next)
                    {
                        st = next;
                        cost += plan.use_price[o];
                        taken = true;
                        last = Some(node);
                        if let (Some(t), Some(b)) = (trace.as_deref_mut(), before) {
                            let after = met(&st);
                            met_now = Some(after);
                            t.uses[node] += 1;
                            t.spent[node] += plan.use_price[o];
                            t.progress[node] += u64::from(after > b);
                        }
                        break;
                    }
                }
                pc = if taken { pc + 1 } else { *otherwise };
            }
            Instr::Restart => {
                if let Some(t) = trace.as_deref_mut() {
                    t.end(Some(node), false);
                }
                return Attempt::Miss(cost);
            }
            Instr::Stop => {
                let hit = plan.hit(&st);
                if let Some(t) = trace.as_deref_mut() {
                    t.end(Some(node), hit);
                }
                return if hit {
                    Attempt::Hit(cost)
                } else {
                    Attempt::Miss(cost)
                };
            }
        }
    }
}

impl Engine {
    /// Exact chance and cost of `strategy` reaching `target` from `start`.
    ///
    /// `base_price` is what a new starting item costs (in the same unit as `prices`).
    /// Small pools are walked item by item; real pools on lumped states
    /// ([`Estimate::model`], [`Estimate::approximate`]). [`Error::TooLarge`] when even that is
    /// too big, or when `max_uses` chains are deeper than the evaluator follows.
    pub fn evaluate_exact(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
    ) -> Result<Estimate, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        exact(&plan)
    }

    /// [`Engine::evaluate_exact`] on a chosen model (to compare the lumped model with the
    /// concrete one, or force either).
    pub fn evaluate_exact_with(
        &self,
        model: ExactModel,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
    ) -> Result<Estimate, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        if plan.reqs.len() > 64 || plan.depth_bound() > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        match model {
            ExactModel::Concrete => {
                let m = Concrete {
                    engine: plan.engine,
                    ctx: &plan.ctx,
                    start: &plan.start,
                    reqs: &plan.reqs,
                    split: &plan.split,
                    n_target: plan.n_target,
                };
                exact_with(&plan, &m, model)
            }
            ExactModel::Lumped => {
                let m = Lumped::new(
                    self,
                    &plan.ctx,
                    &plan.start,
                    &plan.reqs,
                    plan.n_target,
                    &plan.split,
                )?;
                exact_with(&plan, &m, model)
            }
        }
    }

    /// Monte Carlo over whole crafts (attempts until the target is hit), on concrete items.
    pub fn simulate(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
        options: &SimOptions,
    ) -> Result<Simulation, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        Ok(simulate(&plan, options))
    }

    /// For the optimizer: [`Engine::evaluate`] plus the share of simulated crafts within the
    /// spending `budget`, inside a `deadline` the whole evaluation keeps. The exact walk may
    /// use half of the time left: past that it stops (`exact_cut` in the result) and the
    /// simulation prices the candidate with the other half, so a walk too long for the budget
    /// still gives an estimate and one candidate never overruns the search's budget.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn evaluate_budget(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
        options: &SimOptions,
        budget: Option<f64>,
        deadline: Option<Instant>,
    ) -> Result<Budgeted, Error> {
        let mut plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        // Half of the time left for the exact walk; the rest stays for the simulation.
        plan.deadline = deadline.map(|d| {
            let now = Instant::now();
            now + d.saturating_duration_since(now) / 2
        });
        let exact = match exact(&plan) {
            Ok(e) => Some(e),
            Err(Error::TooLarge) => None,
            Err(e) => return Err(e),
        };
        let exact_cut = plan.exact_cut.get();
        let unreachable = self
            .unreachable(&plan.ctx, &plan.reqs[..plan.n_target])
            .into_iter()
            .map(|i| self.label(&target.requirements[i]))
            .collect::<Result<_, _>>()?;
        let mut options = options.clone();
        if let Some(d) = deadline {
            let left = d.saturating_duration_since(Instant::now());
            options.time_budget = Some(options.time_budget.map_or(left, |t| t.min(left)));
        }
        let mut trace = Trace::new(crate::strategy::node_count(&strategy.steps));
        let (simulated, within) = simulate_budget(&plan, &options, budget, Some(&mut trace));
        trace.approximate = approximate(&simulated, &trace);
        Ok(Budgeted {
            evaluation: Evaluation {
                strategy: strategy.name.clone(),
                source: self.data().source.clone(),
                league: self.data().league.clone(),
                exact,
                simulated,
                missing_prices: plan.missing_prices.clone(),
                unreachable,
                weights: self.weights_origin(),
                flow: Vec::new(),
                trace: Some(trace),
            },
            within,
            exact_cut,
        })
    }

    /// Exact figures when the strategy is small enough, plus the simulation (percentiles).
    pub fn evaluate(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
        options: &SimOptions,
    ) -> Result<Evaluation, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        let exact = match exact(&plan) {
            Ok(e) => Some(e),
            Err(Error::TooLarge) => None,
            Err(e) => return Err(e),
        };
        let unreachable = self
            .unreachable(&plan.ctx, &plan.reqs[..plan.n_target])
            .into_iter()
            .map(|i| self.label(&target.requirements[i]))
            .collect::<Result<_, _>>()?;
        let mut trace = Trace::new(crate::strategy::node_count(&strategy.steps));
        let simulated = simulate_budget(&plan, options, None, Some(&mut trace)).0;
        trace.approximate = approximate(&simulated, &trace);
        let flow = crate::flow::build(
            self,
            start,
            strategy,
            target,
            (&plan.ctx, &plan.reqs[..plan.n_target], &plan.use_price),
            &trace,
        );
        Ok(Evaluation {
            strategy: strategy.name.clone(),
            source: self.data().source.clone(),
            league: self.data().league.clone(),
            exact,
            simulated,
            missing_prices: plan.missing_prices.clone(),
            unreachable,
            weights: self.weights_origin(),
            flow,
            trace: None,
        })
    }
}

/// Fewer attempts than this make the per-step shares rough.
const MIN_FLOW_ATTEMPTS: u64 = 200;

fn approximate(sim: &Simulation, trace: &Trace) -> bool {
    sim.stopped.is_some() || trace.attempts < MIN_FLOW_ATTEMPTS
}

impl Engine {
    /// The flow steps of `strategy` from what a simulation traced.
    pub(crate) fn flow_of(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        trace: &Trace,
    ) -> Result<Vec<domain::FlowStep>, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, Some(0.0))?;
        Ok(crate::flow::build(
            self,
            start,
            strategy,
            target,
            (&plan.ctx, &plan.reqs[..plan.n_target], &plan.use_price),
            trace,
        ))
    }
}

fn exact(plan: &Plan<'_>) -> Result<Estimate, Error> {
    if plan.reqs.len() > 64 || plan.depth_bound() > MAX_DEPTH {
        return Err(Error::TooLarge);
    }
    if plan.ctx.rollable.len() <= CONCRETE_POOL_LIMIT {
        let model = Concrete {
            engine: plan.engine,
            ctx: &plan.ctx,
            start: &plan.start,
            reqs: &plan.reqs,
            split: &plan.split,
            n_target: plan.n_target,
        };
        match exact_with(plan, &model, ExactModel::Concrete) {
            // Out of time: the lumped walk would overrun the deadline too.
            Err(Error::TooLarge) if plan.exact_cut.get() => return Err(Error::TooLarge),
            Err(Error::TooLarge) => {}
            other => return other,
        }
    }
    if plan.past_deadline() {
        plan.exact_cut.set(true);
        return Err(Error::TooLarge);
    }
    let model = Lumped::new(
        plan.engine,
        &plan.ctx,
        &plan.start,
        &plan.reqs,
        plan.n_target,
        &plan.split,
    )?;
    exact_with(plan, &model, ExactModel::Lumped)
}

fn exact_with<M: Model>(plan: &Plan<'_>, model: &M, kind: ExactModel) -> Result<Estimate, Error> {
    let target = if plan.n_target == 64 {
        u64::MAX
    } else {
        (1u64 << plan.n_target) - 1
    };
    let mut ex = Exact {
        plan,
        model,
        target,
        memo: HashMap::new(),
        calls: 0,
    };
    let m = ex.eval(0, 0, &model.start())?;
    let b = plan.base_price;
    // Add the base, paid once per attempt.
    let s1 = m.s1 + b * m.ps;
    let s2 = m.s2 + 2.0 * b * m.s1 + b * b * m.ps;
    let f1 = m.f1 + b * m.pf;
    let f2 = m.f2 + 2.0 * b * m.f1 + b * b * m.pf;
    let p = m.ps;
    let cost_per_attempt = s1 + f1;

    let (expected_attempts, expected_cost, cost_std_dev) = if p > 0.0 {
        let mean_s = s1 / p;
        let var_s = (s2 / p - mean_s * mean_s).max(0.0);
        let (mean_f, var_f) = if m.pf > 0.0 {
            let mf = f1 / m.pf;
            (mf, (f2 / m.pf - mf * mf).max(0.0))
        } else {
            (0.0, 0.0)
        };
        // K = failed attempts before the hit, geometric.
        let ek = (1.0 - p) / p;
        let vk = (1.0 - p) / (p * p);
        let mean = ek * mean_f + mean_s;
        let var = ek * var_f + vk * mean_f * mean_f + var_s;
        (Some(1.0 / p), Some(mean), Some(var.max(0.0).sqrt()))
    } else {
        (None, None, None)
    };

    let mut usage: Vec<Usage> = Vec::new();
    if p > 0.0 {
        for (j, &i) in plan.used.iter().enumerate() {
            let uses = (m.su[j] + m.fu[j]) / p;
            if uses <= 0.0 {
                continue;
            }
            for c in plan.engine.methods()[i].cost_items() {
                let count = uses * f64::from(c.count);
                match usage.iter_mut().find(|u| u.item == c.item) {
                    Some(u) => u.count += count,
                    None => usage.push(Usage {
                        item: c.item,
                        count,
                    }),
                }
            }
        }
    }

    Ok(Estimate {
        p_hit: p,
        expected_attempts,
        cost_per_attempt,
        expected_cost,
        cost_std_dev,
        usage,
        model: kind,
        approximate: model.approximate(),
    })
}

fn simulate(plan: &Plan<'_>, options: &SimOptions) -> Simulation {
    simulate_budget(plan, options, None, None).0
}

/// [`simulate`], plus the share of crafts that finished within `budget` (cut-off crafts
/// count as over it).
fn simulate_budget(
    plan: &Plan<'_>,
    options: &SimOptions,
    budget: Option<f64>,
    mut trace: Option<&mut Trace>,
) -> (Simulation, Option<f64>) {
    let started = Instant::now();
    let mut rng = Rng::new(options.seed);
    let mut totals = Vec::with_capacity(options.runs as usize);
    let mut finished_totals = Vec::with_capacity(options.runs as usize);
    let (mut attempts, mut hits, mut runs, mut steps) = (0u64, 0u64, 0u32, 0u64);
    let mut spent = 0.0;
    let mut stopped = None;
    'runs: for run in 0..options.runs {
        runs += 1;
        let mut total = 0.0;
        let mut finished = false;
        for _ in 0..options.max_attempts {
            if attempts % 64 == 0 {
                if options
                    .cancel
                    .as_ref()
                    .is_some_and(|c| c.load(Ordering::Relaxed))
                {
                    stopped = Some(SimStop::Cancelled);
                } else if options.time_budget.is_some_and(|b| started.elapsed() > b) {
                    stopped = Some(SimStop::TimeBudget);
                }
                if stopped.is_some() {
                    totals.push(total);
                    break 'runs;
                }
            }
            let outcome = attempt(
                plan,
                &mut rng,
                &mut steps,
                options.max_steps,
                trace.as_deref_mut(),
            );
            let (hit, cost) = match outcome {
                Attempt::Hit(c) => (true, c),
                Attempt::Miss(c) => (false, c),
                Attempt::OutOfSteps(c) => {
                    // A cut attempt is not counted: it would bias the hit rate.
                    total += plan.base_price + c;
                    stopped = Some(SimStop::StepBudget);
                    totals.push(total);
                    break 'runs;
                }
            };
            let c = plan.base_price + cost;
            total += c;
            spent += c;
            attempts += 1;
            if hit {
                hits += 1;
                finished = true;
                break;
            }
        }
        totals.push(total);
        if finished {
            finished_totals.push(total);
        } else if hits == 0 && run + 1 >= EARLY_STOP_RUNS {
            // Nothing hit in the first crafts: the target is out of reach this way.
            break;
        }
    }

    let finished = finished_totals.len() as u32;
    let censored = finished < runs;
    let within = budget.map(|b| {
        if runs == 0 {
            0.0
        } else {
            finished_totals.iter().filter(|&&c| c <= b).count() as f64 / f64::from(runs)
        }
    });
    let cost_std_dev = (!censored && !finished_totals.is_empty()).then(|| {
        let n = finished_totals.len() as f64;
        let m = finished_totals.iter().sum::<f64>() / n;
        (finished_totals
            .iter()
            .map(|c| (c - m) * (c - m))
            .sum::<f64>()
            / n)
            .sqrt()
    });
    totals.sort_by(f64::total_cmp);
    let pct = |q| {
        if hits == 0 {
            None
        } else {
            percentile(&totals, q)
        }
    };
    let sim = Simulation {
        seed: options.seed,
        runs,
        finished,
        attempts,
        hits,
        p_hit: if attempts == 0 {
            0.0
        } else {
            hits as f64 / attempts as f64
        },
        mean_attempts: (hits > 0).then_some(attempts as f64 / hits as f64),
        mean_cost: (hits > 0).then_some(spent / hits as f64),
        cost_std_dev,
        p10_cost: pct(0.10),
        p50_cost: pct(0.50),
        p90_cost: pct(0.90),
        quantiles: (1..20).filter_map(|i| pct(f64::from(i) * 0.05)).collect(),
        censored,
        stopped,
    };
    (sim, within)
}

/// Nearest-rank percentile of sorted values.
fn percentile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (q * sorted.len() as f64).ceil() as usize;
    Some(sorted[rank.clamp(1, sorted.len()) - 1])
}

#[cfg(test)]
mod tests {
    use super::percentile;
    use crate::{Engine, Item, Requirement, SimOptions, Strategy, Target};
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    fn engine() -> Engine {
        Engine::from_json(include_str!("../tests/fixtures/synthetic.json")).expect("valid")
    }

    fn prices() -> HashMap<String, f64> {
        [
            ("Orb of Transmutation", 1.0),
            ("Orb of Augmentation", 2.0),
            ("Regal Orb", 5.0),
            ("Exalted Orb", 10.0),
            ("Orb of Alchemy", 3.0),
            ("Chaos Orb", 4.0),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }

    fn target() -> Target {
        Target {
            base: "iron_ring".into(),
            requirements: vec![
                Requirement::group("Life").max_tier(1),
                Requirement::group("FireRes"),
            ],
        }
    }

    /// Evaluates `strategy` for the optimizer with `deadline`; returns the answer and how
    /// long it took.
    fn timed(strategy: &Strategy, deadline: Option<Instant>) -> (super::Budgeted, Duration) {
        let e = engine();
        let started = Instant::now();
        let b = e
            .evaluate_budget(
                &Item::normal("iron_ring", 50),
                strategy,
                &target(),
                &prices(),
                Some(1.0),
                &SimOptions {
                    runs: 2_000,
                    time_budget: Some(Duration::from_secs(5)),
                    ..SimOptions::default()
                },
                None,
                deadline,
            )
            .unwrap();
        (b, started.elapsed())
    }

    #[test]
    fn without_deadline_the_exact_walk_finishes() {
        let (b, _) = timed(&Strategy::chaos_spam(10), None);
        assert!(!b.exact_cut);
        assert!(b.evaluation.exact.is_some());
    }

    #[test]
    fn a_deadline_already_past_stops_the_exact_walk_and_the_simulation() {
        let (b, took) = timed(&Strategy::chaos_spam(10), Some(Instant::now()));
        assert!(b.exact_cut, "the walk must say time ran out");
        assert!(b.evaluation.exact.is_none());
        assert_eq!(b.evaluation.simulated.hits, 0);
        assert!(took < Duration::from_millis(500), "{took:?}");
    }

    /// The exact walk on a model whose every step is slow (5 ms): the full walk takes far
    /// longer than the deadline, the cut one gives up at it (plus at most one clock check,
    /// `DEADLINE_CHECK_EVERY` steps).
    struct Slow<'a>(super::Concrete<'a>);

    impl super::Model for Slow<'_> {
        type S = <super::Concrete<'static> as super::Model>::S;
        fn start(&self) -> Self::S {
            self.0.start()
        }
        fn apply(
            &self,
            s: &Self::S,
            method: usize,
        ) -> Result<Vec<(Self::S, f64)>, crate::engine::ApplyError> {
            std::thread::sleep(Duration::from_millis(5));
            self.0.apply(s, method)
        }
        fn sat(&self, s: &Self::S) -> u64 {
            self.0.sat(s)
        }
        fn has_free(&self, s: &Self::S, affix: crate::data::Affix) -> bool {
            self.0.has_free(s, affix)
        }
        fn unwanted(&self, s: &Self::S, affix: Option<crate::data::Affix>, target: u64) -> u32 {
            self.0.unwanted(s, affix, target)
        }
        fn fractured_sat(&self, s: &Self::S) -> u64 {
            self.0.fractured_sat(s)
        }
        fn has_desecrated(&self, s: &Self::S) -> bool {
            self.0.has_desecrated(s)
        }
        fn approximate(&self) -> bool {
            self.0.approximate()
        }
    }

    fn slow_walk(deadline: Option<Instant>) -> (bool, bool, Duration) {
        let e = engine();
        let prices = prices();
        let mut plan = super::Plan::new(
            &e,
            &Item::normal("iron_ring", 50),
            &Strategy::chaos_spam(10),
            &target(),
            &prices,
            Some(1.0),
        )
        .unwrap();
        plan.deadline = deadline;
        let model = Slow(super::Concrete {
            engine: plan.engine,
            ctx: &plan.ctx,
            start: &plan.start,
            reqs: &plan.reqs,
            split: &plan.split,
            n_target: plan.n_target,
        });
        let started = Instant::now();
        let done = super::exact_with(&plan, &model, super::ExactModel::Concrete).is_ok();
        (done, plan.exact_cut.get(), started.elapsed())
    }

    #[test]
    fn a_slow_exact_walk_keeps_the_deadline() {
        let (done, cut, full) = slow_walk(None);
        assert!(done && !cut);
        let limit = Duration::from_millis(30);
        assert!(
            full > limit * 4,
            "the slow walk must outlast the deadline: {full:?}"
        );
        let (done, cut, took) = slow_walk(Some(Instant::now() + limit));
        assert!(!done && cut, "the walk must stop at the deadline");
        // One clock check every DEADLINE_CHECK_EVERY steps of 5 ms, plus slack.
        let check = Duration::from_millis(5 * u64::from(super::DEADLINE_CHECK_EVERY));
        assert!(
            took < limit + check + Duration::from_millis(100),
            "{took:?}"
        );
    }

    #[test]
    fn nearest_rank() {
        let v: Vec<f64> = (1..=10).map(f64::from).collect();
        assert_eq!(percentile(&v, 0.5), Some(5.0));
        assert_eq!(percentile(&v, 0.9), Some(9.0));
        assert_eq!(percentile(&v, 0.1), Some(1.0));
        assert_eq!(percentile(&[], 0.5), None);
    }
}
