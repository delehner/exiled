//! Pricing a strategy: exact evaluation of one attempt, Monte Carlo over whole crafts, and
//! the cost of reaching the target.
//!
//! Attempts are independent and each starts from a new base, so with `p` the chance an
//! attempt hits, the number of attempts is geometric (mean `1/p`) and, by Wald's identity,
//! the expected total cost is the expected cost of one attempt divided by `p`.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::engine::{Ctx, Engine, Error, ReqC, RollSplit, State};
use crate::rng::Rng;
use crate::strategy::{CondC, Instr, Strategy, compile};
use crate::target::{Item, Target};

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
}

/// Figures from simulating whole crafts (attempts until a hit).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Simulation {
    pub seed: u64,
    /// Crafts simulated.
    pub runs: u32,
    /// Crafts that hit the target within `max_attempts`.
    pub finished: u32,
    pub attempts: u64,
    pub hits: u64,
    /// `hits / attempts`.
    pub p_hit: f64,
    /// Over finished crafts; `None` when none finished.
    pub mean_attempts: Option<f64>,
    pub mean_cost: Option<f64>,
    pub cost_std_dev: Option<f64>,
    pub p10_cost: Option<f64>,
    pub p50_cost: Option<f64>,
    pub p90_cost: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimOptions {
    pub runs: u32,
    pub seed: u64,
    /// A craft that has not hit after this many attempts is counted as unfinished; when the
    /// first craft doesn't finish, the rest are not run.
    pub max_attempts: u32,
}

impl Default for SimOptions {
    fn default() -> Self {
        Self {
            runs: 2_000,
            seed: 0x5EED,
            max_attempts: 10_000,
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
}

/// Item states the exact evaluation may visit before giving up.
const EXACT_BUDGET: usize = 200_000;

/// A strategy compiled against the engine, a starting item and a target.
struct Plan<'a> {
    engine: &'a Engine,
    ctx: Ctx,
    start: State,
    program: Vec<Instr>,
    /// Target requirements first (`..n_target`), then those of the strategy's conditions.
    reqs: Vec<ReqC>,
    n_target: usize,
    stop_on_hit: bool,
    split: RollSplit,
    /// Price of one use, per method index.
    use_price: Vec<f64>,
    base_price: f64,
    missing_prices: Vec<String>,
}

impl<'a> Plan<'a> {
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
        let program = compile(&strategy.steps, &mut |m| engine.method(m), &mut |r| {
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
        let split = engine.roll_split(&reqs);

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
            reqs,
            n_target,
            stop_on_hit: strategy.stop_on_hit,
            split,
            use_price,
            base_price,
            missing_prices: missing,
        })
    }

    fn goal(&self) -> &[ReqC] {
        &self.reqs[..self.n_target]
    }

    fn hit(&self, st: &State) -> bool {
        self.engine.all_met(&self.reqs[..self.n_target], st)
    }

    fn holds(&self, c: &CondC, st: &State) -> bool {
        match c {
            CondC::TargetHit => self.hit(st),
            CondC::TargetMods(k) => {
                self.reqs[..self.n_target]
                    .iter()
                    .filter(|r| self.engine.req_met(r, st))
                    .count() as u32
                    >= *k
            }
            CondC::HasMod(i) => self.engine.req_met(&self.reqs[*i], st),
            CondC::FreeAffix(a) => self.engine.has_free(&self.ctx, st, *a),
            CondC::MissingTarget(a) => self.reqs[..self.n_target]
                .iter()
                .any(|r| r.affix == Some(*a) && !self.engine.req_met(r, st)),
            CondC::UnwantedMods(a, k) => {
                st.mods
                    .iter()
                    .filter(|i| !i.fractured && a.is_none_or(|a| self.engine.affix_of(i.m) == a))
                    .filter(|i| {
                        !self.reqs[..self.n_target]
                            .iter()
                            .any(|r| self.engine.req_met_by(r, i))
                    })
                    .count() as u32
                    >= *k
            }
            CondC::TargetModFractured => st.mods.iter().any(|i| {
                i.fractured
                    && self.reqs[..self.n_target]
                        .iter()
                        .any(|r| self.engine.req_met_by(r, i))
            }),
            CondC::Not(c) => !self.holds(c, st),
            CondC::All(cs) => cs.iter().all(|c| self.holds(c, st)),
            CondC::Any(cs) => cs.iter().any(|c| self.holds(c, st)),
        }
    }
}

/// Moments of what is left of an attempt from some point on, split by how it ends.
/// `s1`/`s2`: E[C·1{hit}] and E[C²·1{hit}] (C = cost from here); `f1`/`f2` the same for a
/// miss; `su`/`fu`: expected uses of each method times the hit/miss indicator.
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

    /// Adds `p ×` (this child after paying `c` for one use of each of `uses`).
    fn add(&mut self, p: f64, c: f64, uses: &[usize], child: &Moments) {
        self.ps += p * child.ps;
        self.s1 += p * (child.s1 + c * child.ps);
        self.s2 += p * (child.s2 + 2.0 * c * child.s1 + c * c * child.ps);
        self.pf += p * child.pf;
        self.f1 += p * (child.f1 + c * child.pf);
        self.f2 += p * (child.f2 + 2.0 * c * child.f1 + c * c * child.pf);
        for j in 0..self.su.len() {
            let own = uses.iter().filter(|&&u| u == j).count() as f64;
            self.su[j] += p * (child.su[j] + own * child.ps);
            self.fu[j] += p * (child.fu[j] + own * child.pf);
        }
    }

    fn zero(methods: usize) -> Self {
        let mut m = Self::leaf(false, methods);
        m.pf = 0.0;
        m
    }
}

struct Exact<'p, 'a> {
    plan: &'p Plan<'a>,
    memo: HashMap<(usize, u32, State), Moments>,
}

impl Exact<'_, '_> {
    fn eval(&mut self, pc: usize, k: u32, st: &State) -> Result<Moments, Error> {
        let plan = self.plan;
        let n = plan.use_price.len();
        if plan.stop_on_hit && plan.hit(st) {
            return Ok(Moments::leaf(true, n));
        }
        let Some(instr) = plan.program.get(pc) else {
            return Ok(Moments::leaf(plan.hit(st), n));
        };
        let key = (pc, k, st.clone());
        if let Some(m) = self.memo.get(&key) {
            return Ok(m.clone());
        }
        let out = match instr {
            Instr::Use(m) => self.use_method(*m, st, (pc + 1, 0), (pc + 1, 0))?,
            Instr::UseUntil {
                method,
                until,
                max_uses,
            } => {
                if k >= *max_uses || plan.holds(until, st) {
                    self.eval(pc + 1, 0, st)?
                } else {
                    self.use_method(*method, st, (pc, k + 1), (pc + 1, 0))?
                }
            }
            Instr::JumpUnless { condition, to } => {
                if plan.holds(condition, st) {
                    self.eval(pc + 1, 0, st)?
                } else {
                    self.eval(*to, 0, st)?
                }
            }
            Instr::Jump(to) => self.eval(*to, 0, st)?,
            Instr::Foresee {
                lock,
                options,
                accept,
                otherwise,
            } => {
                let lock_price = plan.use_price[*lock];
                let mut out = Moments::zero(n);
                let mut left = 1.0;
                for &o in options {
                    let Ok(dist) =
                        plan.engine
                            .apply_exact(&plan.ctx, st, o, &plan.split, plan.goal())
                    else {
                        continue;
                    };
                    let mut taken = 0.0;
                    for (s, p) in &dist {
                        if plan.holds(accept, s) {
                            let child = self.eval(pc + 1, 0, s)?;
                            out.add(
                                left * p,
                                lock_price + plan.use_price[o],
                                &[*lock, o],
                                &child,
                            );
                            taken += p;
                        }
                    }
                    left *= 1.0 - taken;
                }
                if left > 0.0 {
                    let child = self.eval(*otherwise, 0, st)?;
                    out.add(left, lock_price, &[*lock], &child);
                }
                out
            }
            Instr::Restart => Moments::leaf(false, n),
            Instr::Stop => Moments::leaf(plan.hit(st), n),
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
        st: &State,
        next: (usize, u32),
        skip: (usize, u32),
    ) -> Result<Moments, Error> {
        let plan = self.plan;
        let dist = match plan
            .engine
            .apply_exact(&plan.ctx, st, method, &plan.split, plan.goal())
        {
            Ok(d) => d,
            Err(_) => return self.eval(skip.0, skip.1, st),
        };
        let c = plan.use_price[method];
        let mut out = Moments::zero(plan.use_price.len());
        for (s, p) in &dist {
            let child = self.eval(next.0, next.1, s)?;
            out.add(*p, c, &[method], &child);
        }
        Ok(out)
    }
}

/// One simulated attempt: whether it hit and what it cost (base excluded).
fn attempt(plan: &Plan<'_>, rng: &mut Rng) -> (bool, f64) {
    let mut st = plan.start.clone();
    let mut cost = 0.0;
    let mut pc = 0;
    let mut k = 0u32;
    loop {
        if plan.stop_on_hit && plan.hit(&st) {
            return (true, cost);
        }
        let Some(instr) = plan.program.get(pc) else {
            return (plan.hit(&st), cost);
        };
        match instr {
            Instr::Use(m) => {
                if let Ok(next) = plan
                    .engine
                    .apply_sample(&plan.ctx, &st, *m, plan.goal(), rng)
                {
                    st = next;
                    cost += plan.use_price[*m];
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
                    st = next;
                    cost += plan.use_price[*method];
                    k += 1;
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
                        break;
                    }
                }
                pc = if taken { pc + 1 } else { *otherwise };
            }
            Instr::Restart => return (false, cost),
            Instr::Stop => return (plan.hit(&st), cost),
        }
    }
}

impl Engine {
    /// Exact chance and cost of `strategy` reaching `target` from `start`.
    ///
    /// `base_price` is what a new starting item costs (in the same unit as `prices`).
    /// Returns [`Error::TooLarge`] when an attempt has too many distinct item states.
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

    /// Monte Carlo over whole crafts (attempts until the target is hit).
    pub fn simulate(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
        options: SimOptions,
    ) -> Result<Simulation, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        Ok(simulate(&plan, options))
    }

    /// For the optimizer: exact figures when they fit (`None` on [`Error::TooLarge`]), the
    /// simulation stopped at `deadline`, and the share of crafts within `budget`.
    pub(crate) fn evaluate_bounded(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
        options: SimOptions,
        deadline: Option<std::time::Instant>,
        budget: Option<f64>,
    ) -> Result<(Evaluation, Option<f64>), Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        let exact = match exact(&plan) {
            Ok(e) => Some(e),
            Err(Error::TooLarge) => None,
            Err(e) => return Err(e),
        };
        let (simulated, within) = simulate_bounded(&plan, options, deadline, budget);
        Ok((
            Evaluation {
                strategy: strategy.name.clone(),
                source: self.data().source.clone(),
                league: self.data().league.clone(),
                exact,
                simulated,
                missing_prices: plan.missing_prices.clone(),
            },
            within,
        ))
    }

    /// Exact figures when the strategy is small enough, plus the simulation (percentiles).
    pub fn evaluate(
        &self,
        start: &Item,
        strategy: &Strategy,
        target: &Target,
        prices: &dyn Prices,
        base_price: Option<f64>,
        options: SimOptions,
    ) -> Result<Evaluation, Error> {
        let plan = Plan::new(self, start, strategy, target, prices, base_price)?;
        let exact = match exact(&plan) {
            Ok(e) => Some(e),
            Err(Error::TooLarge) => None,
            Err(e) => return Err(e),
        };
        Ok(Evaluation {
            strategy: strategy.name.clone(),
            source: self.data().source.clone(),
            league: self.data().league.clone(),
            exact,
            simulated: simulate(&plan, options),
            missing_prices: plan.missing_prices.clone(),
        })
    }
}

fn exact(plan: &Plan<'_>) -> Result<Estimate, Error> {
    let mut ex = Exact {
        plan,
        memo: HashMap::new(),
    };
    let m = ex.eval(0, 0, &plan.start)?;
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
        for (i, def) in plan.engine.methods().iter().enumerate() {
            let uses = (m.su[i] + m.fu[i]) / p;
            if uses <= 0.0 {
                continue;
            }
            for c in def.cost_items() {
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
    })
}

fn simulate(plan: &Plan<'_>, options: SimOptions) -> Simulation {
    simulate_bounded(plan, options, None, None).0
}

/// [`simulate`] that stops starting new crafts at `deadline`, and also returns the share of
/// crafts (unfinished ones included, as over budget) that cost at most `budget`.
fn simulate_bounded(
    plan: &Plan<'_>,
    options: SimOptions,
    deadline: Option<std::time::Instant>,
    budget: Option<f64>,
) -> (Simulation, Option<f64>) {
    let mut rng = Rng::new(options.seed);
    let mut costs = Vec::with_capacity(options.runs as usize);
    let mut attempts_done: Vec<u32> = Vec::with_capacity(options.runs as usize);
    let (mut attempts, mut hits, mut runs) = (0u64, 0u64, 0u32);
    for run in 0..options.runs {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            break;
        }
        runs += 1;
        let mut total = 0.0;
        let mut finished = false;
        for n in 1..=options.max_attempts {
            let (hit, cost) = attempt(plan, &mut rng);
            total += plan.base_price + cost;
            attempts += 1;
            if hit {
                hits += 1;
                costs.push(total);
                attempts_done.push(n);
                finished = true;
                break;
            }
        }
        if !finished && run == 0 {
            break;
        }
    }

    let finished = costs.len() as u32;
    let within = budget.map(|b| {
        if runs == 0 {
            0.0
        } else {
            costs.iter().filter(|&&c| c <= b).count() as f64 / f64::from(runs)
        }
    });
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (mean_cost, cost_std_dev) = if costs.is_empty() {
        (None, None)
    } else {
        let m = mean(&costs);
        let var = costs.iter().map(|c| (c - m) * (c - m)).sum::<f64>() / costs.len() as f64;
        (Some(m), Some(var.sqrt()))
    };
    let mean_attempts = (!attempts_done.is_empty()).then(|| {
        attempts_done.iter().map(|&a| f64::from(a)).sum::<f64>() / attempts_done.len() as f64
    });
    costs.sort_by(f64::total_cmp);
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
        mean_attempts,
        mean_cost,
        cost_std_dev,
        p10_cost: percentile(&costs, 0.10),
        p50_cost: percentile(&costs, 0.50),
        p90_cost: percentile(&costs, 0.90),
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

    #[test]
    fn nearest_rank() {
        let v: Vec<f64> = (1..=10).map(f64::from).collect();
        assert_eq!(percentile(&v, 0.5), Some(5.0));
        assert_eq!(percentile(&v, 0.9), Some(9.0));
        assert_eq!(percentile(&v, 0.1), Some(1.0));
        assert_eq!(percentile(&[], 0.5), None);
    }
}
