//! Pricing every applicable strategy for a target and ranking them, plus the best policy from
//! the MDP solver for comparison.

use std::time::{Duration, Instant};

use serde::Serialize;

use super::policy::{EngineMdp, LumpedProcess};
use super::{Candidate, PartialBase, Skipped, candidates_in, guaranteed, meets, rollable};
use crate::data::{Affix, Effect, ModKind};
use crate::engine::{Engine, Error};
use crate::evaluate::{Prices, SimOptions};
use crate::mdp::{self, Solution, SolveOptions};
use crate::target::{Item, Target};

/// What to optimize.
#[derive(Debug, Clone)]
pub struct OptimizeRequest {
    pub target: Target,
    /// Item level of the bases the crafts start from.
    pub item_level: u32,
    /// What a normal base costs.
    pub base_price: f64,
    /// Report the chance each plan finishes within this much.
    pub budget: Option<f64>,
    /// Price names the player can use (currencies, omens, essences); `None` = any with a
    /// price. Methods with an unpriced cost are never used.
    pub available: Option<Vec<String>>,
    /// Partly crafted items for sale, each priced as a "buy and finish" plan.
    pub partial_bases: Vec<PartialBase>,
    /// How many plans to return.
    pub top: usize,
    /// Simulation for every plan (fixed seed: same input, same output). Its `time_budget`
    /// is cut to what is left of the optimizer's.
    pub sim: SimOptions,
    /// Wall-clock budget for the whole optimization; plans not reached in time are skipped
    /// (listed in `skipped`), never blocking the caller for longer.
    pub time_budget: Option<Duration>,
    /// Also solve the MDP (best action for every item state).
    pub policy: bool,
    /// States the MDP may enumerate before giving up.
    pub policy_max_states: usize,
    /// What a failed item sells for when the policy starts over: 0 to `base_price`.
    pub salvage: f64,
    /// Requirements (indices into `target.requirements`) the player's item has fractured:
    /// plans may also start from a base with the first of them fractured.
    pub fractured: Vec<usize>,
    /// What such a fractured base costs; `None` = unknown, `base_price` is used.
    pub fractured_base_price: Option<f64>,
    /// Requirements the player's item got from desecration: plans desecrate for them.
    pub desecrated: Vec<usize>,
}

impl OptimizeRequest {
    pub fn new(target: Target, item_level: u32, base_price: f64) -> Self {
        Self {
            target,
            item_level,
            base_price,
            budget: None,
            available: None,
            partial_bases: Vec::new(),
            top: 5,
            sim: SimOptions {
                runs: 500,
                max_attempts: 5_000,
                max_steps: 2_000_000,
                time_budget: Some(Duration::from_secs(1)),
                ..SimOptions::default()
            },
            time_budget: Some(Duration::from_secs(5)),
            policy: true,
            policy_max_states: 20_000,
            salvage: 0.0,
            fractured: Vec::new(),
            fractured_base_price: None,
            desecrated: Vec::new(),
        }
    }
}

/// Spread of the total cost relative to its mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    /// Standard deviation under half the mean.
    Low,
    /// Up to once the mean.
    Medium,
    /// More than the mean: expect some crafts to cost several times the average.
    High,
    Unknown,
}

impl Risk {
    fn of(mean: Option<f64>, std_dev: Option<f64>) -> Self {
        match (mean, std_dev) {
            (Some(m), Some(s)) if m > 0.0 => {
                let cv = s / m;
                if cv < 0.5 {
                    Risk::Low
                } else if cv <= 1.0 {
                    Risk::Medium
                } else {
                    Risk::High
                }
            }
            _ => Risk::Unknown,
        }
    }
}

/// One ranked plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ranked {
    pub id: String,
    pub name: String,
    /// The MDP's best policy rather than a template.
    pub policy: bool,
    /// Expected total cost until the target is hit, bases included.
    pub expected_cost: Option<f64>,
    /// `expected_cost` is exact (else from the simulation).
    pub exact: bool,
    /// Chance one attempt hits (templates).
    pub p_hit: Option<f64>,
    pub cost_std_dev: Option<f64>,
    pub p10_cost: Option<f64>,
    pub p50_cost: Option<f64>,
    pub p90_cost: Option<f64>,
    /// 5th, 10th ... 95th percentile of the total cost (templates).
    pub quantiles: Vec<f64>,
    /// The strategy as flow steps (templates), built for the plans kept.
    pub flow: Vec<domain::FlowStep>,
    pub flow_approximate: bool,
    #[serde(skip)]
    pub(crate) traced: Option<(crate::strategy::Strategy, crate::evaluate::Trace)>,
    pub p_within_budget: Option<f64>,
    pub risk: Risk,
    pub start: Item,
    /// The plan starts from a bought base with a fractured target mod.
    pub fractured_base: bool,
    pub guide: String,
    /// `guide`'s non-empty lines as codes for the overlay's language (`crate::texts`).
    pub guide_texts: Vec<domain::Text>,
    pub notes: Vec<String>,
}

/// The ranking.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Optimized {
    pub source: String,
    pub league: String,
    /// Cheapest expected cost first (the policy included when it was solved).
    pub ranked: Vec<Ranked>,
    pub skipped: Vec<Skipped>,
    /// The MDP solution, when solved in time.
    pub policy: Option<Solution>,
    /// The time budget ran out before everything was priced.
    pub timed_out: bool,
}

/// Share of the time budget the policies' solving may use (they go first; the templates get
/// the rest). Each policy's simulation then takes up to `POLICY_SIM_TIME` more, inside the
/// whole budget.
const POLICY_SHARE: f64 = 0.6;

/// Why a candidate was left out when the search's time budget ran out before it was priced.
const TIME_RAN_OUT: &str = "time budget ran out";

/// Time each policy's simulation may take after it is solved (for the flow and the spread of
/// its cost), inside the whole search's budget.
const POLICY_SIM_TIME: Duration = Duration::from_millis(1_000);

/// Where a policy starts: a fresh base, or a bought base with the fractured target mod.
struct PolicyStart {
    start: Item,
    /// What starting over costs (one more such base).
    base_price: f64,
    id: &'static str,
    name: &'static str,
}

/// Quantile `q` of the total cost under a geometric number of attempts with a mean cost per
/// attempt (used when the simulation could not finish its crafts).
fn geometric_quantile(p: f64, cost_per_attempt: f64, q: f64) -> Option<f64> {
    if !(p > 0.0 && p <= 1.0) {
        return None;
    }
    if p >= 1.0 {
        return Some(cost_per_attempt);
    }
    let n = ((1.0 - q).ln() / (1.0 - p).ln()).ceil().max(1.0);
    Some(n * cost_per_attempt)
}

impl Engine {
    /// Prices every strategy that fits the target and returns the cheapest first, with the
    /// MDP's best policy alongside. Deterministic for the same input; bounded by
    /// `time_budget` (what is left unpriced is listed in `skipped`).
    pub fn optimize(
        &self,
        request: &OptimizeRequest,
        prices: &dyn Prices,
    ) -> Result<Optimized, Error> {
        if !(request.base_price.is_finite() && request.base_price >= 0.0) {
            return Err(Error::InvalidStrategy(
                "the base price must be a finite amount, at least 0".into(),
            ));
        }
        // Selling a failed item for more than a new base would make starting over earn money.
        if !(request.salvage.is_finite()
            && request.salvage >= 0.0
            && request.salvage <= request.base_price)
        {
            return Err(Error::InvalidStrategy(
                "salvage must be between 0 and the base price".into(),
            ));
        }
        if request.budget.is_some_and(|b| !b.is_finite() || b < 0.0) {
            return Err(Error::InvalidStrategy(
                "the budget must be a finite amount, at least 0".into(),
            ));
        }
        let started = Instant::now();
        let deadline = request.time_budget.map(|d| started + d);
        // The policies go first with part of the budget (`POLICY_SHARE`), so the templates'
        // simulations of a hard target can't leave them no time; the templates get the rest.
        let late = || deadline.is_some_and(|d| Instant::now() >= d);
        let t = &request.target;
        let mut out = Optimized {
            source: self.data().source.clone(),
            league: self.data().league.clone(),
            ranked: Vec::new(),
            skipped: Vec::new(),
            policy: None,
            timed_out: false,
        };

        // A target no rare can hold is refused before anything else.
        let all_caps = self.caps(&t.base)?;
        let caps = all_caps.top();
        // Flasks and charms never reach rare: their cap is the magic item's.
        let magic_only = caps == all_caps.magic && all_caps.rare != caps;
        for affix in [Affix::Prefix, Affix::Suffix] {
            let need = t
                .requirements
                .iter()
                .filter(|r| self.group_affix(&r.group) == Some(affix))
                .count() as u32;
            if need > caps.of(affix) {
                out.skipped.push(Skipped {
                    id: "*".into(),
                    reason: format!(
                        "the target needs {need} {}es, {} holds {}",
                        affix.label(),
                        if magic_only { "a magic item" } else { "a rare" },
                        caps.of(affix)
                    ),
                });
                return Ok(out);
            }
        }

        let allowed = |method: &str| -> bool {
            let Some(def) = self.methods().iter().find(|m| m.id == method) else {
                return false;
            };
            self.usable_on(&t.base, method)
                && def.cost_items().iter().all(|c| {
                    prices.price(&c.item).is_some()
                        && request
                            .available
                            .as_ref()
                            .is_none_or(|a| a.iter().any(|x| x == &c.item))
                })
        };

        let (mut cands, skipped) = candidates_in(
            self,
            &super::Context {
                target: t,
                item_level: request.item_level,
                base_price: request.base_price,
                partial: &request.partial_bases,
                allowed: &allowed,
                fractured: request.fractured.first().copied(),
                fractured_base_price: request.fractured_base_price,
                desecrated: request.desecrated.first().copied(),
            },
        )?;
        out.skipped.extend(skipped);

        // No template warm start for the policies: the templates' expected costs are far
        // above the policy's (the plain template is ~48M ex for the real crossbow, the
        // policy ~14k), and a restart value that high costs more value-iteration rounds than
        // starting from 0 (measured: the fresh policy then ran out of time). A warm start
        // from a run of the same start (a ranked plan from it) is still used.

        if request.policy {
            // With a fractured target mod, a second policy starts from a base that has it;
            // each gets its share of the policies' time.
            let fractured = request.fractured.first().and_then(|&f| {
                super::fractured_start(self, t, request.item_level, f).map(|start| PolicyStart {
                    start,
                    base_price: request
                        .fractured_base_price
                        .unwrap_or(request.base_price)
                        .max(request.salvage),
                    id: "policy_fractured",
                    name: "Best policy from the fractured base (decides at every step)",
                })
            });
            let fresh = PolicyStart {
                start: Item::normal(t.base.clone(), request.item_level),
                base_price: request.base_price,
                id: "policy",
                name: "Best policy (decides at every step)",
            };
            // The fractured start first: one mod fixed, fewer states, so it usually finishes early
            // and leaves the fresh one more time.
            let starts: Vec<PolicyStart> = fractured
                .into_iter()
                .chain(std::iter::once(fresh))
                .collect();
            let n = starts.len() as f64;
            for (i, from) in starts.into_iter().enumerate() {
                let until = request
                    .time_budget
                    .map(|d| started + d.mul_f64(POLICY_SHARE * (i as f64 + 1.0) / n));
                self.solve_policy(request, prices, (until, deadline), &allowed, from, &mut out)?;
            }
        }

        // Plans built around the player's item (fractured base, desecration) first: they are
        // the likeliest to be cheap, and the budget may not reach every template.
        cands.sort_by_key(|c| {
            !(c.start.mods.iter().any(|m| m.fractured) || c.id.starts_with("desecrate_for"))
        });
        for c in cands {
            if late() {
                out.timed_out = true;
                out.skipped.push(Skipped {
                    id: c.id,
                    reason: TIME_RAN_OUT.into(),
                });
                continue;
            }
            self.price_into(c, request, prices, deadline, &allowed, &mut out)?;
        }

        out.ranked.sort_by(|a, b| {
            let key = |r: &Ranked| r.expected_cost.unwrap_or(f64::INFINITY);
            key(a).total_cmp(&key(b)).then_with(|| a.id.cmp(&b.id))
        });
        out.ranked.truncate(request.top.max(1));
        for r in &mut out.ranked {
            if let Some((strategy, trace)) = r.traced.take() {
                r.flow_approximate = trace.approximate;
                r.flow = self
                    .flow_of(&r.start, &strategy, &request.target, prices, &trace)
                    .unwrap_or_default();
            }
        }
        Ok(out)
    }

    /// Prices one candidate into `out` (ranked, or skipped with the reason).
    fn price_into(
        &self,
        c: Candidate,
        request: &OptimizeRequest,
        prices: &dyn Prices,
        deadline: Option<Instant>,
        allowed: &dyn Fn(&str) -> bool,
        out: &mut Optimized,
    ) -> Result<(), Error> {
        if let Some(m) = c.strategy.methods().into_iter().find(|m| !allowed(m)) {
            out.skipped.push(Skipped {
                id: c.id,
                reason: format!("`{m}` is not available or has no price"),
            });
            return Ok(());
        }
        if let Err(reason) = self.reachable(&c, &request.target) {
            out.skipped.push(Skipped { id: c.id, reason });
            return Ok(());
        }
        match self.price_candidate(&c, request, prices, deadline)? {
            Ok(r) => out.ranked.push(r),
            Err(reason) => {
                out.timed_out |= reason == TIME_RAN_OUT;
                out.skipped.push(Skipped { id: c.id, reason });
            }
        }
        Ok(())
    }

    /// Whether every requirement can come from one of the candidate's methods.
    fn reachable(&self, c: &Candidate, t: &Target) -> Result<(), String> {
        let tags = self.base_tags(&t.base).map_err(|e| e.to_string())?;
        let tiers = self.base_tiers(&t.base).map_err(|e| e.to_string())?;
        let ilvl = c.start.item_level;
        let methods = c.strategy.methods();
        let defs: Vec<_> = self
            .methods()
            .iter()
            .filter(|m| methods.contains(&m.id.as_str()))
            .collect();
        let pools: Vec<ModKind> = defs
            .iter()
            .flat_map(|m| m.effects.iter())
            .flat_map(|e| match e {
                Effect::AddRandom {
                    pool, with_regular, ..
                } => {
                    let mut kinds = vec![*pool];
                    if *with_regular {
                        kinds.push(ModKind::Regular);
                    }
                    kinds
                }
                _ => Vec::new(),
            })
            .collect();
        let on_item: Vec<&str> = c.start.mods.iter().map(|m| m.id.as_str()).collect();
        for r in &t.requirements {
            let from_pool =
                self.data().mods.iter().any(|d| {
                    meets(&tiers, d, r) && pools.iter().any(|&k| rollable(d, tags, ilvl, k))
                });
            let from_guaranteed = defs
                .iter()
                .any(|m| guaranteed(self, m, tags).is_some_and(|d| meets(&tiers, d, r)));
            let already = self
                .data()
                .mods
                .iter()
                .any(|d| on_item.contains(&d.id.as_str()) && meets(&tiers, d, r));
            if !(from_pool || from_guaranteed || already) {
                return Err(format!(
                    "nothing in it can give {}",
                    self.label(r).unwrap_or_default()
                ));
            }
        }
        Ok(())
    }

    /// Prices one candidate: `Ok(Err(reason))` when it can't hit or can't be estimated.
    fn price_candidate(
        &self,
        c: &Candidate,
        request: &OptimizeRequest,
        prices: &dyn Prices,
        deadline: Option<Instant>,
    ) -> Result<Result<Ranked, String>, Error> {
        let budgeted = self.evaluate_budget(
            &c.start,
            &c.strategy,
            &request.target,
            prices,
            Some(c.base_price),
            &request.sim,
            request.budget,
            deadline,
        )?;
        let (ev, within) = (budgeted.evaluation, budgeted.within);
        if !ev.unreachable.is_empty() {
            return Ok(Err(format!("can't roll {}", ev.unreachable.join(", "))));
        }
        let sim = &ev.simulated;
        let sim_complete = sim.runs > 0 && !sim.censored && sim.stopped.is_none();
        let (expected, std_dev, exact, p_hit) = match &ev.exact {
            Some(e) => {
                if e.p_hit <= 0.0 {
                    return Ok(Err("never reaches the target".into()));
                }
                (e.expected_cost, e.cost_std_dev, true, Some(e.p_hit))
            }
            // Wald's mean is unbiased even when some crafts were cut off.
            None if sim.hits > 0 => (sim.mean_cost, sim.cost_std_dev, false, Some(sim.p_hit)),
            // The deadline stopped the exact walk and left the simulation nothing usable: the
            // candidate is left out as out of time, the plans ranked so far stand.
            None if budgeted.exact_cut => return Ok(Err(TIME_RAN_OUT.into())),
            None if sim.attempts > 0 => {
                return Ok(Err(
                    "no hit in the simulation (too unlikely to estimate)".into()
                ));
            }
            None => {
                return Ok(Err(
                    "too many states to evaluate exactly and no time left to simulate".into(),
                ));
            }
        };
        let (p10, p50, p90) = match (&ev.exact, sim_complete) {
            (_, true) => (sim.p10_cost, sim.p50_cost, sim.p90_cost),
            (Some(e), false) => (
                geometric_quantile(e.p_hit, e.cost_per_attempt, 0.1),
                geometric_quantile(e.p_hit, e.cost_per_attempt, 0.5),
                geometric_quantile(e.p_hit, e.cost_per_attempt, 0.9),
            ),
            (None, false) => (None, None, None),
        };
        let quantiles = match (&ev.exact, sim_complete) {
            (_, true) => sim.quantiles.clone(),
            (Some(e), false) => (1..20)
                .map(|i| geometric_quantile(e.p_hit, e.cost_per_attempt, f64::from(i) * 0.05))
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default(),
            (None, false) => Vec::new(),
        };
        let mut guide = self.guide(&c.strategy, &request.target, &c.start)?;
        let mut guide_texts = self.guide_texts(
            &c.strategy,
            crate::texts::coded("name", &c.name),
            &request.target,
            &c.start,
        )?;
        for n in &c.notes {
            guide.push_str("Note: ");
            guide.push_str(n);
            guide.push('\n');
            guide_texts.push(crate::texts::coded("line", &format!("Note: {n}")));
        }
        Ok(Ok(Ranked {
            id: c.id.clone(),
            name: c.name.clone(),
            policy: false,
            expected_cost: expected,
            exact,
            p_hit,
            cost_std_dev: std_dev,
            p10_cost: p10,
            p50_cost: p50,
            p90_cost: p90,
            quantiles,
            flow: Vec::new(),
            flow_approximate: false,
            traced: ev.trace.map(|t| (c.strategy.clone(), t)),
            p_within_budget: within,
            risk: Risk::of(expected, std_dev),
            start: c.start.clone(),
            fractured_base: c.start.mods.iter().any(|m| m.fractured),
            guide,
            guide_texts,
            notes: c.notes.clone(),
        }))
    }

    fn policy_flow(&self, trie: &crate::mdp::PolicyTrie) -> (Vec<domain::FlowStep>, bool) {
        crate::flow::policy(self, trie)
    }

    fn solve_policy(
        &self,
        request: &OptimizeRequest,
        prices: &dyn Prices,
        // (this policy's share of the budget, the whole search's deadline)
        (deadline, total): (Option<Instant>, Option<Instant>),
        allowed: &dyn Fn(&str) -> bool,
        from: PolicyStart,
        out: &mut Optimized,
    ) -> Result<(), Error> {
        let PolicyStart {
            start,
            base_price,
            id,
            name,
        } = from;
        let fractured_base = start.mods.iter().any(|m| m.fractured);
        let warm = out
            .ranked
            .iter()
            .filter(|r| r.start == start)
            .filter_map(|r| r.expected_cost)
            .min_by(f64::total_cmp);
        let opts = SolveOptions {
            cancel: request.sim.cancel.clone(),
            max_states: request.policy_max_states,
            deadline,
            runs: request.sim.runs,
            seed: request.sim.seed,
            budget: request.budget,
            sim_time: Some(POLICY_SIM_TIME),
            sim_limit: total,
            ..SolveOptions::default()
        };
        // Concrete items first (every method, exact); past the state limit, the lumped model
        // with the methods it follows.
        let concrete = EngineMdp::new(
            self,
            &start,
            &request.target,
            prices,
            base_price,
            request.salvage,
            allowed,
        )?;
        let mut lumped_note = None;
        let solved = match mdp::solve(&concrete, &opts, warm) {
            Err(Error::TooLarge) if deadline.is_none_or(|d| Instant::now() < d) => {
                let ids: Vec<&str> = self
                    .methods()
                    .iter()
                    .enumerate()
                    .filter(|(i, m)| {
                        !self.foresees(*i) && allowed(&m.id) && crate::lumped::supports(self, *i)
                    })
                    .map(|(_, m)| m.id.as_str())
                    .collect();
                match self.mdp(
                    &start,
                    &request.target,
                    &ids,
                    prices,
                    request.policy_max_states,
                ) {
                    Ok(model) => {
                        lumped_note = Some(if model.approximate {
                            "Solved on lumped item states (mods the target doesn't need counted, not named; junk exclusivity approximated); omen effects beyond side and count, desecration and fracturing are left to the templates."
                        } else {
                            "Solved on lumped item states (mods the target doesn't need counted, not named); omen effects beyond side and count, desecration and fracturing are left to the templates."
                        });
                        let p = LumpedProcess {
                            mdp: &model,
                            base_price,
                            salvage: request.salvage,
                        };
                        mdp::solve(&p, &opts, warm)
                    }
                    Err(e) => Err(e),
                }
            }
            other => other,
        };
        match solved {
            Ok(sol) => {
                if !sol.converged {
                    out.skipped.push(Skipped {
                        id: id.into(),
                        reason: "the policy's values did not settle; the templates still rank"
                            .into(),
                    });
                } else if let Some(cost) = sol.expected_cost {
                    let (flow, rough, p_hit) = match &sol.trie {
                        Some(t) => {
                            let (flow, cut) = self.policy_flow(t);
                            (
                                flow,
                                cut || crate::flow::policy_is_rough(t),
                                (t.hits > 0).then_some(t.hits as f64 / t.attempts as f64),
                            )
                        }
                        None => (Vec::new(), false, None),
                    };
                    out.ranked.push(Ranked {
                        id: id.into(),
                        name: name.into(),
                        policy: true,
                        expected_cost: Some(cost),
                        exact: true,
                        p_hit,
                        cost_std_dev: None,
                        p10_cost: sol.p10_cost,
                        p50_cost: sol.p50_cost,
                        p90_cost: sol.p90_cost,
                        quantiles: sol.quantiles.clone(),
                        flow,
                        flow_approximate: rough,
                        traced: None,
                        p_within_budget: sol.p_within_budget,
                        risk: Risk::Unknown,
                        start,
                        fractured_base,
                        guide_texts: mdp::render(&sol)
                            .lines()
                            .filter(|l| !l.trim().is_empty())
                            .map(|l| crate::texts::coded("line", l))
                            .collect(),
                        guide: mdp::render(&sol),
                        notes: vec![
                            lumped_note
                                .unwrap_or("Solved over every item state reachable with the available currencies (Hinekora's Lock is left to the templates).")
                                .into(),
                            super::NOTE_OMEN.into(),
                            super::NOTE_WEIGHTS.into(),
                        ],
                    });
                } else {
                    out.skipped.push(Skipped {
                        id: id.into(),
                        reason: "the target can't be reached with these currencies".into(),
                    });
                }
                if out.policy.is_none() || !fractured_base {
                    out.policy = Some(sol);
                }
            }
            Err(Error::TooLarge) => {
                // Only the whole search running out (or a cancel) makes it incomplete: a
                // policy past its own share just leaves the rest to the templates.
                out.timed_out |= total.is_some_and(|d| Instant::now() >= d)
                    || request
                        .sim
                        .cancel
                        .as_ref()
                        .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed));
                out.skipped.push(Skipped {
                    id: id.into(),
                    reason: "too many item states or out of time; the templates still rank".into(),
                });
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

#[cfg(test)]
mod quantile_tests {
    use super::geometric_quantile;

    #[test]
    fn geometric_fallback_quantiles() {
        // p = 0.5: the median is one attempt, the 90th percentile four (1 - 0.5^4 >= 0.9).
        assert_eq!(geometric_quantile(0.5, 10.0, 0.5), Some(10.0));
        assert_eq!(geometric_quantile(0.5, 10.0, 0.9), Some(40.0));
        // A sure hit costs one attempt at every percentile.
        assert_eq!(geometric_quantile(1.0, 7.0, 0.95), Some(7.0));
        // Impossible or invalid chances give nothing.
        assert_eq!(geometric_quantile(0.0, 7.0, 0.5), None);
        assert_eq!(geometric_quantile(1.5, 7.0, 0.5), None);
        // Percentiles never decrease.
        let q: Vec<f64> = (1..20)
            .map(|i| geometric_quantile(0.1, 3.0, f64::from(i) * 0.05).unwrap())
            .collect();
        assert!(q.windows(2).all(|w| w[0] <= w[1]));
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::TIME_RAN_OUT;
    use crate::strategies::candidates;
    use crate::{Engine, OptimizeRequest, Requirement, Target};
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    fn engine() -> Engine {
        Engine::from_json(include_str!("../../tests/fixtures/synthetic_ops.json")).expect("valid")
    }

    fn prices() -> HashMap<String, f64> {
        [
            ("Orb of Transmutation", 1.0),
            ("Orb of Augmentation", 1.0),
            ("Regal Orb", 3.0),
            ("Exalted Orb", 8.0),
            ("Orb of Alchemy", 2.0),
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

    /// A candidate whose evaluation starts past the deadline is left out as out of time (the
    /// exact walk cut and the simulation given nothing), never priced past the budget; with
    /// time, the same candidate is priced.
    #[test]
    fn a_candidate_past_the_deadline_is_skipped_as_out_of_time() {
        let e = engine();
        let (cands, _) = candidates(&e, &target(), 50, 2.0, &[]).unwrap();
        let c = cands
            .iter()
            .find(|c| c.id.starts_with("chaos_spam"))
            .expect("a chaos spam candidate");
        let req = OptimizeRequest::new(target(), 50, 2.0);
        let started = Instant::now();
        let late = e
            .price_candidate(c, &req, &prices(), Some(Instant::now()))
            .unwrap();
        assert_eq!(late.err().as_deref(), Some(TIME_RAN_OUT));
        assert!(started.elapsed() < Duration::from_millis(500));
        let in_time = e
            .price_candidate(
                c,
                &req,
                &prices(),
                Some(Instant::now() + Duration::from_secs(30)),
            )
            .unwrap()
            .expect("priced with time");
        assert!(
            in_time
                .expected_cost
                .is_some_and(|x| x.is_finite() && x > 0.0)
        );
    }
}
