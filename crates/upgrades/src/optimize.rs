//! The build-wide plan: one option per slot (keep, buy, craft, the checked item) that
//! maximizes the build's gain within the budget, the chance it fits, and the order to
//! invest in.
//!
//! ## Model
//!
//! The gain of a choice of options is the value of the whole build (see
//! [`crate::stats`]) minus its value with every slot kept. Most stats add up slot by
//! slot; resistances and attributes don't: they count only up to the build's total (the
//! sum of what the PoB gear has, i.e. the resistance cap and the attribute requirements
//! the build was made with), so a ring with spare fire resistance can cover the boots'
//! share but nothing past the build's need. Life and energy shield count only where the
//! build wants them (a life build gets nothing from energy shield).
//!
//! ## Solver
//!
//! 1. **Exact DP.** A multiple-choice knapsack over the slots, costs rounded **down** to
//!    1/[`BUCKETS`] of the budget, maximizing a relaxation where each option's pooled
//!    stats count on their own (capped at the build's need). Both roundings relax the
//!    problem, so the DP value is an upper bound; when the DP answer fits the budget with
//!    the exact costs and its real value equals the bound, it is optimal
//!    ([`Solver::ExactDp`]). The checked item can go in one slot only, so the DP runs
//!    once per slot that could take it.
//! 2. **Tabu search.** Otherwise, the same DP with costs rounded **up** (its answer always
//!    fits) seeds a deterministic tabu search on the real value with exact costs: each
//!    move changes one slot's option; the slot is tabu
//!    for [`TENURE`] moves unless the move beats the best found ([`Solver::DpTabu`]).
//!    Ties break by lower cost, then slot order, then option order.
//!
//! ## Risk
//!
//! Buys have one price; crafts are random. The expected view counts crafts at their mean,
//! the conservative one at their p90. The chance the plan fits the budget samples every
//! craft's cost (log-normal from its p50 and p90, else from its mean and standard
//! deviation) with a fixed seed, so the same inputs give the same number.

use domain::{InvestmentPlan, InvestmentStep, RiskView, Solver, UpgradeSuggestion};

use crate::compare::comparison;
use crate::options::{CraftCost, Money, SlotOptions};
use crate::stats::{Pool, StatVec, pool};

/// Cost resolution of the DP: the budget in this many steps.
pub const BUCKETS: usize = 1000;
/// Moves a slot stays tabu.
pub const TENURE: usize = 3;
/// Tabu search moves at most.
pub const MAX_MOVES: usize = 300;
/// Moves without a new best before the tabu search stops.
const PATIENCE: usize = 60;
/// Samples for the chance the plan fits the budget.
pub const SAMPLES: usize = 20_000;
const SEED: u64 = 0x05EE_D0FE_11ED;
const EPS: f64 = 1e-9;

/// One pooled stat across the build.
#[derive(Debug, Clone)]
struct PoolNeed {
    key: String,
    /// What the build's gear has in total.
    need: f64,
    /// Value of one "slot's worth" (need / slots that want it), so a build that meets
    /// every slot exactly is worth the same as the sum of its slots.
    unit: f64,
    weight: f64,
}

pub(crate) struct Problem<'a> {
    slots: &'a [SlotOptions],
    pools: Vec<PoolNeed>,
    /// Additive value per slot and option.
    additive: Vec<Vec<f64>>,
}

impl<'a> Problem<'a> {
    pub fn new(slots: &'a [SlotOptions]) -> Self {
        let mut pools: Vec<(PoolNeed, usize)> = Vec::new();
        for slot in slots {
            for want in &slot.wants.0 {
                if pool(&want.key) == Pool::None || want.amount <= 0.0 {
                    continue;
                }
                match pools.iter_mut().find(|(p, _)| p.key == want.key) {
                    Some((p, count)) => {
                        p.need += want.amount;
                        p.weight = p.weight.max(want.weight);
                        *count += 1;
                    }
                    None => pools.push((
                        PoolNeed {
                            key: want.key.clone(),
                            need: want.amount,
                            unit: 0.0,
                            weight: want.weight,
                        },
                        1,
                    )),
                }
            }
        }
        let pools = pools
            .into_iter()
            .map(|(mut p, count)| {
                p.unit = p.need / count as f64;
                p
            })
            .collect();
        let additive = slots
            .iter()
            .map(|s| {
                s.options
                    .iter()
                    .map(|o| s.wants.additive_value(&o.stats))
                    .collect()
            })
            .collect();
        Self {
            slots,
            pools,
            additive,
        }
    }

    fn pooled_value(&self, total: impl Fn(&str) -> f64) -> f64 {
        self.pools
            .iter()
            .map(|p| p.weight * total(&p.key).clamp(0.0, p.need) / p.unit)
            .sum()
    }

    /// The real value of a choice (one option index per slot).
    pub fn value(&self, choice: &[usize]) -> f64 {
        let additive: f64 = choice
            .iter()
            .enumerate()
            .map(|(s, &o)| self.additive[s][o])
            .sum();
        additive
            + self.pooled_value(|key| {
                choice
                    .iter()
                    .enumerate()
                    .filter_map(|(s, &o)| self.slots[s].options[o].stats.get(key))
                    .sum()
            })
    }

    /// Upper bound of an option's share of [`Problem::value`].
    fn relaxed(&self, s: usize, o: usize) -> f64 {
        let stats = &self.slots[s].options[o].stats;
        self.additive[s][o] + self.pooled_value(|key| stats.get(key).copied().unwrap_or(0.0))
    }

    fn keep_all(&self) -> Vec<usize> {
        vec![0; self.slots.len()]
    }

    fn cost(&self, s: usize, o: usize, conservative: bool) -> Option<f64> {
        self.slots[s].options[o].cost(conservative)
    }

    fn total_cost(&self, choice: &[usize], conservative: bool) -> f64 {
        choice
            .iter()
            .enumerate()
            .map(|(s, &o)| self.cost(s, o, conservative).unwrap_or(0.0))
            .sum()
    }

    fn exclusive_count(&self, choice: &[usize]) -> usize {
        choice
            .iter()
            .enumerate()
            .filter(|(s, o)| self.slots[*s].options[**o].exclusive)
            .count()
    }
}

/// Solves the allocation for one view. `budget` in the base unit; `None` = no limit.
pub(crate) fn solve(
    problem: &Problem,
    conservative: bool,
    budget: Option<f64>,
) -> (Vec<usize>, Solver) {
    let Some(budget) = budget else {
        let start = problem
            .slots
            .iter()
            .enumerate()
            .map(|(s, slot)| {
                best_by(slot.options.len(), |o| {
                    let opt = &slot.options[o];
                    (!opt.exclusive && opt.cost(conservative).is_some())
                        .then(|| (problem.relaxed(s, o), opt.cost(conservative)))
                })
            })
            .collect();
        let choice = tabu(problem, conservative, f64::INFINITY, start);
        return (choice, Solver::Unbounded);
    };
    // Costs rounded down: a relaxation of the budget too, so when its answer fits with the
    // exact costs and its real value equals the relaxed one, it is optimal.
    let (choice, relaxed) = best_dp(problem, conservative, budget, Rounding::Down);
    if problem.total_cost(&choice, conservative) <= budget + EPS
        && (problem.value(&choice) - relaxed).abs() <= 1e-7
    {
        return (choice, Solver::ExactDp);
    }
    // Costs rounded up: always fits; the tabu search improves it with exact costs.
    let (start, _) = best_dp(problem, conservative, budget, Rounding::Up);
    (tabu(problem, conservative, budget, start), Solver::DpTabu)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rounding {
    Down,
    Up,
}

/// The DP over every slot that may take the checked item (or none): best relaxed value,
/// then lowest cost.
fn best_dp(
    problem: &Problem,
    conservative: bool,
    budget: f64,
    rounding: Rounding,
) -> (Vec<usize>, f64) {
    let holders: Vec<Option<usize>> = std::iter::once(None)
        .chain(
            problem
                .slots
                .iter()
                .enumerate()
                .filter(|(_, s)| s.options.iter().any(|o| o.exclusive))
                .map(|(s, _)| Some(s)),
        )
        .collect();
    let mut best: Option<(Vec<usize>, f64)> = None;
    for holder in holders {
        let (choice, relaxed) = dp(problem, conservative, budget, holder, rounding);
        let better = match &best {
            None => true,
            Some((current, value)) => {
                relaxed > value + EPS
                    || ((relaxed - value).abs() <= EPS
                        && problem.total_cost(&choice, conservative)
                            < problem.total_cost(current, conservative) - EPS)
            }
        };
        if better {
            best = Some((choice, relaxed));
        }
    }
    best.unwrap_or_else(|| (problem.keep_all(), 0.0))
}

/// Index of the best `Some((value, cost))`: highest value, then lowest cost, then first.
fn best_by(n: usize, score: impl Fn(usize) -> Option<(f64, Option<f64>)>) -> usize {
    let mut best = 0;
    let mut best_score: Option<(f64, f64)> = None;
    for o in 0..n {
        let Some((value, cost)) = score(o) else {
            continue;
        };
        let cost = cost.unwrap_or(f64::INFINITY);
        let better = match best_score {
            None => true,
            Some((v, c)) => value > v + EPS || ((value - v).abs() <= EPS && cost < c - EPS),
        };
        if better {
            best = o;
            best_score = Some((value, cost));
        }
    }
    best
}

/// Multiple-choice knapsack on the relaxed values. Returns the choice and its relaxed
/// value.
fn dp(
    problem: &Problem,
    conservative: bool,
    budget: f64,
    holder: Option<usize>,
    rounding: Rounding,
) -> (Vec<usize>, f64) {
    let n = problem.slots.len();
    let step = budget / BUCKETS as f64;
    // Cost of each allowed option in buckets (rounded up), else `None`.
    let buckets: Vec<Vec<Option<usize>>> = (0..n)
        .map(|s| {
            problem.slots[s]
                .options
                .iter()
                .enumerate()
                .map(|(o, opt)| {
                    if o == 0 {
                        return Some(0);
                    }
                    if opt.exclusive && holder != Some(s) {
                        return None;
                    }
                    let cost = opt.cost(conservative)?;
                    if cost > budget + EPS {
                        return None;
                    }
                    if cost <= 0.0 || step <= 0.0 {
                        return (cost <= 0.0).then_some(0);
                    }
                    let exact = cost / step;
                    let b = match rounding {
                        Rounding::Up => (exact - 1e-9).ceil(),
                        Rounding::Down => (exact + 1e-9).floor(),
                    }
                    .max(0.0) as usize;
                    (b <= BUCKETS).then_some(b)
                })
                .collect()
        })
        .collect();
    // best[b]: best relaxed value of the slots so far with cost at most b buckets.
    let mut best = vec![0.0f64; BUCKETS + 1];
    let mut picks: Vec<Vec<usize>> = Vec::with_capacity(n);
    for (s, slot_buckets) in buckets.iter().enumerate() {
        let relaxed: Vec<f64> = (0..slot_buckets.len())
            .map(|o| problem.relaxed(s, o))
            .collect();
        let mut next = vec![f64::NEG_INFINITY; BUCKETS + 1];
        let mut pick = vec![0usize; BUCKETS + 1];
        for b in 0..=BUCKETS {
            let mut best_cost = usize::MAX;
            for (o, cost) in slot_buckets.iter().enumerate() {
                let Some(c) = *cost else { continue };
                if c > b {
                    continue;
                }
                let value = best[b - c] + relaxed[o];
                if value > next[b] + EPS || ((value - next[b]).abs() <= EPS && c < best_cost) {
                    next[b] = value;
                    pick[b] = o;
                    best_cost = c;
                }
            }
        }
        best = next;
        picks.push(pick);
    }
    let mut choice = vec![0; n];
    let mut b = BUCKETS;
    for s in (0..n).rev() {
        let o = picks[s][b];
        choice[s] = o;
        b -= buckets[s][o].unwrap_or(0);
    }
    let relaxed = (0..n).map(|s| problem.relaxed(s, choice[s])).sum();
    (choice, relaxed)
}

/// Deterministic tabu search on the real value with exact costs.
fn tabu(problem: &Problem, conservative: bool, budget: f64, start: Vec<usize>) -> Vec<usize> {
    let n = problem.slots.len();
    let feasible = |choice: &[usize]| {
        problem.exclusive_count(choice) <= 1
            && problem.total_cost(choice, conservative) <= budget + EPS
            && choice
                .iter()
                .enumerate()
                .all(|(s, &o)| o == 0 || problem.cost(s, o, conservative).is_some())
    };
    let mut current = if feasible(&start) {
        start
    } else {
        problem.keep_all()
    };
    let mut best = current.clone();
    let mut best_value = problem.value(&best);
    let mut best_cost = problem.total_cost(&best, conservative);
    let mut tabu_until = vec![0usize; n];
    let mut since_best = 0;
    for iteration in 1..=MAX_MOVES {
        let mut chosen: Option<(usize, usize, f64, f64)> = None;
        for s in 0..n {
            for o in 0..problem.slots[s].options.len() {
                if o == current[s] {
                    continue;
                }
                let mut candidate = current.clone();
                candidate[s] = o;
                if !feasible(&candidate) {
                    continue;
                }
                let value = problem.value(&candidate);
                let cost = problem.total_cost(&candidate, conservative);
                if tabu_until[s] >= iteration && value <= best_value + EPS {
                    continue;
                }
                let better = match chosen {
                    None => true,
                    Some((_, _, v, c)) => {
                        value > v + EPS || ((value - v).abs() <= EPS && cost < c - EPS)
                    }
                };
                if better {
                    chosen = Some((s, o, value, cost));
                }
            }
        }
        let Some((s, o, value, cost)) = chosen else {
            break;
        };
        current[s] = o;
        tabu_until[s] = iteration + TENURE;
        if value > best_value + EPS || ((value - best_value).abs() <= EPS && cost < best_cost) {
            best = current.clone();
            best_value = value;
            best_cost = cost;
            since_best = 0;
        } else {
            since_best += 1;
            if since_best >= PATIENCE {
                break;
            }
        }
    }
    best
}

/// The plan for a choice: steps in the order to invest, totals and the chance to fit.
pub(crate) fn plan(
    problem: &Problem,
    choice: &[usize],
    solver: Solver,
    view: RiskView,
    budget: Option<f64>,
    money: &Money,
) -> InvestmentPlan {
    let conservative = view == RiskView::Conservative;
    let mut current = problem.keep_all();
    let keep_value = problem.value(&current);
    let mut remaining: Vec<usize> = (0..choice.len()).filter(|&s| choice[s] != 0).collect();
    let mut steps = Vec::new();
    let mut cumulative = 0.0;
    while !remaining.is_empty() {
        let before = problem.value(&current);
        // Highest marginal gain per cost first; free steps first; ties by gain, slot.
        let mut pick: Option<(usize, f64, f64)> = None;
        for (i, &s) in remaining.iter().enumerate() {
            let mut with = current.clone();
            with[s] = choice[s];
            let gain = problem.value(&with) - before;
            let cost = problem.cost(s, choice[s], conservative).unwrap_or(0.0);
            let rate = if cost > 0.0 {
                gain / cost
            } else {
                f64::INFINITY
            };
            let better = match pick {
                None => true,
                Some((j, r, g)) => {
                    let s_j = remaining[j];
                    let same_rate =
                        (rate.is_infinite() && r.is_infinite()) || (rate - r).abs() <= EPS;
                    rate > r + EPS
                        || (same_rate && (gain > g + EPS || ((gain - g).abs() <= EPS && s < s_j)))
                }
            };
            if better {
                pick = Some((i, rate, gain));
            }
        }
        let Some((i, _, gain)) = pick else { break };
        let s = remaining.remove(i);
        current[s] = choice[s];
        let slot = &problem.slots[s];
        let option = &slot.options[choice[s]];
        let cost = option.cost(conservative).unwrap_or(0.0);
        cumulative += cost;
        steps.push(InvestmentStep {
            suggestion: UpgradeSuggestion {
                comparison: comparison(&slot.slot, &slot.wants, known(slot.keep()), &option.stats),
                source: option
                    .source
                    .clone()
                    .unwrap_or(domain::UpgradeSource::Checked { price: None }),
                cost: Some(cost),
                gain_per_divine: per_divine(gain, cost, money.divine_price),
            },
            marginal_gain: gain,
            cumulative_cost: cumulative,
            guide: option.guide.clone(),
            guide_texts: option.guide_texts.clone(),
        });
    }
    let total_cost = problem.total_cost(choice, conservative);
    let crafts: Vec<CraftCost> = choice
        .iter()
        .enumerate()
        .filter_map(|(s, &o)| problem.slots[s].options[o].craft)
        .collect();
    let fixed: f64 = choice
        .iter()
        .enumerate()
        .filter(|(s, o)| problem.slots[*s].options[**o].craft.is_none())
        .map(|(s, &o)| problem.cost(s, o, conservative).unwrap_or(0.0))
        .sum();
    let unpriced = problem
        .slots
        .iter()
        .flat_map(|s| {
            s.unpriced.iter().cloned().chain(
                s.options
                    .iter()
                    .filter(|o| !o.is_keep() && o.cost(conservative).is_none())
                    .map(|o| o.label.clone()),
            )
        })
        .collect();
    InvestmentPlan {
        view,
        budget,
        base_unit: money.base_unit.clone(),
        divine_price: money.divine_price,
        steps,
        total_cost,
        total_gain: problem.value(choice) - keep_value,
        fit_chance: budget.map(|b| fit_chance(fixed, &crafts, b)),
        solver,
        unpriced,
    }
}

pub(crate) fn known(stats: &StatVec) -> Option<&StatVec> {
    (!stats.is_empty()).then_some(stats)
}

/// `gain` per divine of `cost` (base unit); `None` for free options or without a divine
/// price.
pub(crate) fn per_divine(gain: f64, cost: f64, divine_price: Option<f64>) -> Option<f64> {
    let divine = divine_price.filter(|d| *d > 0.0)?;
    (cost > 0.0).then_some(gain / (cost / divine))
}

/// Chance that `fixed` plus the crafts' random costs is at most `budget`.
pub(crate) fn fit_chance(fixed: f64, crafts: &[CraftCost], budget: f64) -> f64 {
    if crafts.is_empty() {
        return if fixed <= budget + EPS { 1.0 } else { 0.0 };
    }
    let mut rng = SplitMix64(SEED);
    let mut fits = 0usize;
    for _ in 0..SAMPLES {
        let total: f64 = fixed + crafts.iter().map(|c| sample(c, &mut rng)).sum::<f64>();
        if total <= budget + EPS {
            fits += 1;
        }
    }
    fits as f64 / SAMPLES as f64
}

/// z of the 90th percentile of a standard normal.
const Z90: f64 = 1.281_551_565_545;

fn sample(cost: &CraftCost, rng: &mut SplitMix64) -> f64 {
    if let (Some(p50), Some(p90)) = (cost.p50, cost.p90)
        && p50 > 0.0
        && p90 > p50
    {
        let sigma = (p90 / p50).ln() / Z90;
        return (p50.ln() + sigma * rng.normal()).exp();
    }
    if let Some(sd) = cost.std_dev
        && sd > 0.0
        && cost.mean > 0.0
    {
        let var = (1.0 + (sd / cost.mean).powi(2)).ln();
        let mu = cost.mean.ln() - var / 2.0;
        return (mu + var.sqrt() * rng.normal()).exp();
    }
    cost.mean
}

/// Small seeded generator (SplitMix64), so the fit chance is reproducible without a
/// dependency.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1].
    fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 1.0) / (1u64 << 53) as f64
    }

    /// Standard normal (Box-Muller).
    fn normal(&mut self) -> f64 {
        let u1 = self.unit();
        let u2 = self.unit();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_costs_fit_or_not() {
        assert_eq!(fit_chance(10.0, &[], 10.0), 1.0);
        assert_eq!(fit_chance(10.5, &[], 10.0), 0.0);
    }

    #[test]
    fn lognormal_from_percentiles_matches_them() {
        let craft = CraftCost {
            mean: 120.0,
            std_dev: Some(80.0),
            p50: Some(100.0),
            p90: Some(250.0),
        };
        // Budget at the p50: about half the crafts fit; at the p90, about 9 in 10.
        let half = fit_chance(0.0, &[craft], 100.0);
        assert!((half - 0.5).abs() < 0.02, "{half}");
        let ninety = fit_chance(0.0, &[craft], 250.0);
        assert!((ninety - 0.9).abs() < 0.02, "{ninety}");
        // Same inputs, same number.
        assert_eq!(fit_chance(0.0, &[craft], 100.0), half);
    }

    #[test]
    fn divines_need_a_price_and_a_cost() {
        assert_eq!(per_divine(2.0, 400.0, Some(200.0)), Some(1.0));
        assert_eq!(per_divine(2.0, 0.0, Some(200.0)), None);
        assert_eq!(per_divine(2.0, 400.0, None), None);
    }
}
