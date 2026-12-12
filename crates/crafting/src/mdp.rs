//! Crafting as a Markov decision process: the cheapest way to the target, whatever the item
//! looks like on the way.
//!
//! The templates in [`crate::strategies`] fix the steps in advance; the solver here picks,
//! for every item state, the action with the lowest expected cost to the target (stochastic
//! shortest path), including "start over with a new base" (optionally selling the item).
//!
//! It works on anything implementing [`Process`]: the crafting engine (states are items) or a
//! small hand-built process in tests. States are enumerated from the start up to
//! [`SolveOptions::max_states`]; values come from value iteration with the restart value found
//! by a Dinkelbach-style fixed point (each round solves with a guessed restart value, then
//! jumps to the fixed point of the policy it found), so tiny success chances do not slow it
//! down. Everything is deterministic: states are ordered, the simulation is seeded.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::hash::Hash;
use std::time::Instant;

use serde::Serialize;

use crate::engine::Error;
use crate::rng::Rng;

/// One action in one state: what it costs and where it leads.
#[derive(Debug, Clone, PartialEq)]
pub struct Action<S> {
    /// Stable id (a method id for the crafting engine).
    pub id: String,
    /// Display name.
    pub name: String,
    pub cost: f64,
    /// Next states with their probabilities (summing to 1).
    pub outcomes: Vec<(S, f64)>,
}

/// A stochastic shortest path problem.
pub trait Process {
    type State: Clone + Eq + Hash + Ord + Debug;

    /// What the first attempt starts from.
    fn start(&self) -> Self::State;
    /// Cost of getting a starting item (the base), paid once per attempt.
    fn entry_cost(&self) -> f64;
    fn is_goal(&self, s: &Self::State) -> bool;
    /// The actions usable in `s` (none = stuck, unless restarting is allowed).
    fn actions(&self, s: &Self::State) -> Vec<Action<Self::State>>;
    /// What abandoning `s` for a new attempt costs on top of the new base: usually 0, or
    /// minus what the item sells for. `None` = no restart from `s`.
    fn restart_cost(&self, s: &Self::State) -> Option<f64>;
    /// The state in words, for the guide.
    fn describe(&self, s: &Self::State) -> String;
    /// How many target mods the state holds, to tell progress from setbacks in the flow.
    fn progress(&self, _s: &Self::State) -> usize {
        0
    }
}

#[derive(Debug, Clone)]
pub struct SolveOptions {
    /// Give up with [`Error::TooLarge`] past this many states.
    pub max_states: usize,
    /// Relative tolerance on values.
    pub tolerance: f64,
    /// Sweeps per value iteration; past it the result says `converged: false`.
    pub max_sweeps: usize,
    /// Stop (with [`Error::TooLarge`]) when this instant passes.
    pub deadline: Option<Instant>,
    /// Policy simulation, for the cost spread and the chance within budget.
    pub runs: u32,
    pub seed: u64,
    /// Actions per simulated attempt before it counts as unfinished.
    pub max_actions: u32,
    pub budget: Option<f64>,
    /// Guide lines (most visited states first).
    pub guide_lines: usize,
    /// Most attempts (start to hit or restart) the policy simulation runs.
    pub max_attempts: u64,
    /// Time the policy simulation may take after solving (a bound of its own, apart from
    /// `deadline`, which only bounds the solving); `None` = until `sim_limit`/`deadline`.
    pub sim_time: Option<std::time::Duration>,
    /// The simulation never runs past this instant.
    pub sim_limit: Option<Instant>,
    /// Set from another thread to stop (with [`Error::TooLarge`]), like the deadline.
    pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl Default for SolveOptions {
    fn default() -> Self {
        Self {
            max_states: 50_000,
            tolerance: 1e-9,
            max_sweeps: 20_000,
            deadline: None,
            runs: 2_000,
            seed: 0x5EED,
            max_actions: 100_000,
            budget: None,
            guide_lines: 20,
            max_attempts: 5_000_000,
            sim_time: None,
            sim_limit: None,
            cancel: None,
        }
    }
}

/// What the policy does in one state.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Decision {
    /// The item meets the target.
    Done,
    Use {
        id: String,
        name: String,
    },
    /// Start over with a new base (selling this one when the problem says it sells).
    Restart,
    /// No action and no restart: the target can't be reached from here.
    Stuck,
}

/// One line of the policy, for the guide.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PolicyLine {
    pub state: String,
    pub decision: Decision,
    /// Expected cost from this state to the target (new bases included).
    pub expected_cost: f64,
    /// Share of simulated visits, the order of the guide.
    pub visit_share: f64,
}

/// The solved process.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Solution {
    /// Expected total cost from buying the first base to the target; `None` = unreachable.
    pub expected_cost: Option<f64>,
    pub states: usize,
    /// Value iteration met the tolerance.
    pub converged: bool,
    /// Mean of the sampled total costs (finished crafts), a check on `expected_cost`.
    pub sim_mean: Option<f64>,
    pub p10_cost: Option<f64>,
    pub p50_cost: Option<f64>,
    pub p90_cost: Option<f64>,
    /// The 5th, 10th ... 95th percentile of the total cost (19 values), empty when the
    /// simulation saw too few hits to say.
    pub quantiles: Vec<f64>,
    /// Share of simulated crafts finished within the budget (unfinished ones count as over).
    pub p_within_budget: Option<f64>,
    /// Simulated crafts that reached the target.
    pub finished: u32,
    pub runs: u32,
    /// The most visited states and what to do there.
    pub guide: Vec<PolicyLine>,
    /// What the simulated attempts did, step by step (the policy's flow).
    #[serde(skip)]
    pub trie: Option<PolicyTrie>,
}

/// How an action turned out, for the flow's branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// First step of an attempt.
    Start,
    /// The item got more of the target's mods.
    Progress,
    /// Nothing changed on the target.
    Same,
    /// The item lost target mods.
    Regress,
}

/// What a node of the simulated attempts is.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    /// An action used, repeatedly while nothing changed (an index into `PolicyTrie::actions`).
    Action(u32),
    /// The attempt ended with the target.
    Hit,
    /// The attempt ended by starting over.
    Restart,
    /// The attempt ended with nothing to do (or too many actions).
    Stuck,
}

/// One node of the simulated attempts: the same action sequence and outcomes.
#[derive(Debug, Clone, PartialEq)]
pub struct TrieNode {
    pub parent: Option<usize>,
    /// How the parent's last use turned out.
    pub outcome: Outcome,
    pub kind: NodeKind,
    /// Attempts that got here.
    pub reach: u64,
    /// Of those, attempts that ended with the target.
    pub hits: u64,
    /// Uses of the action in all attempts.
    pub uses: u64,
    /// Uses that gave the item more target mods.
    pub progress: u64,
    /// Total cost of the uses.
    pub spent: f64,
}

/// The simulated attempts as a tree of what the policy did, for the flow chart.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyTrie {
    /// Attempts simulated (each from a fresh base to a hit or a restart).
    pub attempts: u64,
    /// Attempts that ended with the target.
    pub hits: u64,
    /// Attempts that ended stuck (no action, no restart, or too many actions).
    pub stuck: u64,
    /// Some attempts were not traced (the tree reached its node limit).
    pub truncated: bool,
    /// `(id, name)` of the actions used.
    pub actions: Vec<(String, String)>,
    /// Node 0 is the start; the others are in creation order (parents first).
    pub nodes: Vec<TrieNode>,
}

/// (id, name, cost, outcomes as (state index, p)).
type Edge = (String, String, f64, Vec<(usize, f64)>);

struct Graph<S> {
    states: Vec<S>,
    goal: Vec<bool>,
    restart: Vec<Option<f64>>,
    /// Per state: (id, name, cost, outcomes as (state index, p)).
    actions: Vec<Vec<Edge>>,
}

/// Every value to +∞ but the goals' (0): value iteration then works down from above.
fn reset<S>(g: &Graph<S>, v: &mut [f64]) {
    for (x, goal) in v.iter_mut().zip(&g.goal) {
        *x = if *goal { 0.0 } else { f64::INFINITY };
    }
}

/// Cost given to actions priced at 0 (or less) in the solver.
const FREE_ACTION_COST: f64 = 1e-9;

/// States from which the goal can be reached (through actions, or by starting over when the
/// start can reach it).
fn can_reach_goal<S>(g: &Graph<S>) -> Vec<bool> {
    let n = g.states.len();
    let mut back: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (s, acts) in g.actions.iter().enumerate() {
        for (_, _, _, outs) in acts {
            for &(t, _) in outs {
                back[t].push(s);
            }
        }
    }
    let mut reach = g.goal.clone();
    let mut queue: Vec<usize> = (0..n).filter(|&s| reach[s]).collect();
    let mut restarts_added = false;
    loop {
        while let Some(t) = queue.pop() {
            for &s in &back[t] {
                if !reach[s] {
                    reach[s] = true;
                    queue.push(s);
                }
            }
        }
        if restarts_added || !reach[0] {
            break;
        }
        restarts_added = true;
        for s in 0..n {
            if !reach[s] && g.restart[s].is_some() {
                reach[s] = true;
                queue.push(s);
            }
        }
    }
    reach
}

/// Past the deadline or cancelled.
fn timed_out(opts: &SolveOptions) -> bool {
    opts.deadline.is_some_and(|d| Instant::now() >= d)
        || opts
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed))
}

fn enumerate<M: Process>(mdp: &M, opts: &SolveOptions) -> Result<Graph<M::State>, Error> {
    let start = mdp.start();
    let mut index: HashMap<M::State, usize> = HashMap::new();
    let mut g = Graph {
        states: vec![start.clone()],
        goal: Vec::new(),
        restart: Vec::new(),
        actions: Vec::new(),
    };
    index.insert(start, 0);
    let mut i = 0;
    while i < g.states.len() {
        if i % 64 == 0 && timed_out(opts) {
            return Err(Error::TooLarge);
        }
        let s = g.states[i].clone();
        let goal = mdp.is_goal(&s);
        g.goal.push(goal);
        g.restart
            .push(if goal { None } else { mdp.restart_cost(&s) });
        let mut acts = Vec::new();
        if !goal {
            for a in mdp.actions(&s) {
                let mut outs: BTreeMap<usize, f64> = BTreeMap::new();
                for (t, p) in a.outcomes {
                    let next = match index.get(&t) {
                        Some(&j) => j,
                        None => {
                            if g.states.len() >= opts.max_states {
                                return Err(Error::TooLarge);
                            }
                            let j = g.states.len();
                            index.insert(t.clone(), j);
                            g.states.push(t);
                            j
                        }
                    };
                    *outs.entry(next).or_default() += p;
                }
                // A free action gets a tiny cost: a loop of free actions must not look like
                // a craft that finishes for nothing.
                let cost = if a.cost > 0.0 {
                    a.cost
                } else {
                    FREE_ACTION_COST
                };
                acts.push((
                    a.id,
                    a.name,
                    cost,
                    outs.into_iter().filter(|(_, p)| *p > 0.0).collect(),
                ));
            }
        }
        g.actions.push(acts);
        i += 1;
    }
    Ok(g)
}

/// Values for a fixed restart value: a restart costs its own cost, a new base and `lambda`
/// (the guessed value of the start state). Gauss-Seidel from `v`; returns whether it
/// converged.
fn value_iteration<S>(
    g: &Graph<S>,
    reach: &[bool],
    entry: f64,
    lambda: f64,
    v: &mut [f64],
    choice: &mut [Option<usize>],
    opts: &SolveOptions,
) -> Result<bool, Error> {
    let n = g.states.len();
    for sweep in 0..opts.max_sweeps {
        if sweep % 16 == 0 && timed_out(opts) {
            return Err(Error::TooLarge);
        }
        let mut delta: f64 = 0.0;
        for s in (0..n).rev() {
            if g.goal[s] {
                v[s] = 0.0;
                continue;
            }
            if !reach[s] {
                v[s] = f64::INFINITY;
                choice[s] = None;
                continue;
            }
            let mut best = g.restart[s].map_or(f64::INFINITY, |r| r + entry + lambda);
            let mut pick = None;
            for (k, (_, _, c, outs)) in g.actions[s].iter().enumerate() {
                let q = c + outs.iter().map(|&(t, p)| p * v[t]).sum::<f64>();
                if q < best && (best.is_infinite() || q < best - 1e-12 * best.abs().max(1.0)) {
                    best = q;
                    pick = Some(k);
                }
            }
            if best.is_finite() {
                let d = (best - v[s]).abs() / best.abs().max(1.0);
                delta = delta.max(d);
            } else if v[s].is_finite() {
                delta = f64::INFINITY;
            }
            v[s] = best;
            choice[s] = pick;
        }
        if delta <= opts.tolerance {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Probability of eventually restarting from each state under the policy (and of finishing),
/// iterated to the tolerance.
fn restart_probability<S>(
    g: &Graph<S>,
    choice: &[Option<usize>],
    opts: &SolveOptions,
) -> Result<Vec<f64>, Error> {
    let n = g.states.len();
    let mut q = vec![0.0; n];
    for sweep in 0..opts.max_sweeps {
        if sweep % 16 == 0 && timed_out(opts) {
            return Err(Error::TooLarge);
        }
        let mut delta: f64 = 0.0;
        for s in (0..n).rev() {
            let new = if g.goal[s] {
                0.0
            } else {
                match choice[s] {
                    Some(k) => g.actions[s][k].3.iter().map(|&(t, p)| p * q[t]).sum(),
                    None => {
                        if g.restart[s].is_some() {
                            1.0
                        } else {
                            0.0
                        }
                    }
                }
            };
            delta = delta.max((new - q[s]).abs());
            q[s] = new;
        }
        if delta <= opts.tolerance {
            break;
        }
    }
    Ok(q)
}

/// Solves `mdp`. `warm_start`: a known expected total cost (e.g. the best template's), used
/// as the first restart value.
pub fn solve<M: Process>(
    mdp: &M,
    opts: &SolveOptions,
    warm_start: Option<f64>,
) -> Result<Solution, Error> {
    let g = enumerate(mdp, opts)?;
    let n = g.states.len();
    let entry = mdp.entry_cost();
    let reach = can_reach_goal(&g);
    let unsolved = |converged| Solution {
        expected_cost: None,
        states: n,
        converged,
        sim_mean: None,
        p10_cost: None,
        p50_cost: None,
        p90_cost: None,
        quantiles: Vec::new(),
        p_within_budget: None,
        finished: 0,
        runs: 0,
        guide: Vec::new(),
        trie: None,
    };
    if !reach[0] {
        // No sequence of actions reaches the target: say so instead of a huge number.
        return Ok(unsolved(true));
    }
    let mut v = vec![0.0; n];
    let mut choice = vec![None; n];
    let can_restart = g.restart.iter().any(Option::is_some);

    let mut lambda = warm_start.map_or(0.0, |w| (w - entry).max(0.0));
    let mut converged = false;
    let mut settled = !can_restart;
    for _round in 0..100 {
        // From above: a loop of (nearly) free actions then costs its way out instead of
        // creeping up from 0 one tiny cost per sweep.
        reset(&g, &mut v);
        converged = value_iteration(&g, &reach, entry, lambda, &mut v, &mut choice, opts)?;
        if !can_restart {
            break;
        }
        // Fixed point of the current policy: V(start) = a + q·λ ⇒ λ* = a / (1 - q).
        let q = restart_probability(&g, &choice, opts)?;
        let f = v[0];
        if !f.is_finite() {
            break;
        }
        let q0 = q[0];
        let next = if q0 >= 1.0 - 1e-15 {
            f64::INFINITY
        } else {
            (f - q0 * lambda) / (1.0 - q0)
        };
        if !next.is_finite() {
            // The policy found never finishes at this λ: raise λ and retry.
            lambda = if lambda <= 0.0 {
                entry.max(1.0)
            } else {
                lambda * 2.0
            };
            if lambda > 1e300 {
                return Ok(unsolved(false));
            }
            continue;
        }
        if (next - lambda).abs() <= opts.tolerance * next.abs().max(1.0) {
            lambda = next;
            reset(&g, &mut v);
            converged &= value_iteration(&g, &reach, entry, lambda, &mut v, &mut choice, opts)?;
            settled = true;
            break;
        }
        lambda = next;
    }

    // Rounds ran out before the restart value settled: the figures are not trustworthy.
    converged &= settled;
    let expected = (v[0].is_finite()).then_some(entry + v[0]);
    let mut sol = Solution {
        expected_cost: expected,
        states: n,
        converged,
        sim_mean: None,
        p10_cost: None,
        p50_cost: None,
        p90_cost: None,
        quantiles: Vec::new(),
        p_within_budget: None,
        finished: 0,
        runs: 0,
        guide: Vec::new(),
        trie: None,
    };
    if expected.is_none() {
        return Ok(sol);
    }
    simulate_policy(mdp, &g, &v, &choice, opts, entry, &mut sol);
    Ok(sol)
}

/// Past the simulation's own deadline, or cancelled.
fn sim_late(opts: &SolveOptions, until: Option<Instant>) -> bool {
    until.is_some_and(|d| Instant::now() >= d)
        || opts
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed))
}

/// Deepest tree of attempts kept: past it the attempts still count, but stop being traced.
const MAX_TRIE_NODES: usize = 30_000;
/// Hits after which more attempts add little (also needs `ENOUGH_ATTEMPTS`).
const ENOUGH_HITS: u64 = 3_000;
const ENOUGH_ATTEMPTS: u64 = 20_000;
/// Hits needed to quote percentiles.
const MIN_HITS_FOR_QUANTILES: u64 = 10;
/// Cost samples drawn for the percentiles (at least).
const MIN_SAMPLES: u32 = 2_000;
/// Failed attempts costs kept to draw from when there are few of them.
const KEPT_COSTS: usize = 4_096;

/// How one attempt ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Hit,
    Restart,
    Stuck,
}

/// A standard normal draw (Box-Muller).
fn normal(rng: &mut Rng) -> f64 {
    let u = rng.unit().max(f64::MIN_POSITIVE);
    (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * rng.unit()).cos()
}

/// Simulates attempts of the policy from a fresh base: each ends with the target, by starting
/// over, or stuck. The attempts give the flow (what the policy does, as a tree) and, since
/// every attempt is independent, the total cost of a craft: the failed attempts before the
/// first hit are drawn as a geometric count of attempt costs. A craft that takes tens of
/// thousands of attempts costs a few draws, not tens of thousands of simulated crafts.
fn simulate_policy<M: Process>(
    mdp: &M,
    g: &Graph<M::State>,
    v: &[f64],
    choice: &[Option<usize>],
    opts: &SolveOptions,
    entry: f64,
    sol: &mut Solution,
) {
    let mut rng = Rng::new(opts.seed);
    let n = g.states.len();
    let mut visits = vec![0u64; n];
    let until = match (opts.sim_time, opts.sim_limit, opts.deadline) {
        (Some(t), limit, _) => {
            let d = Instant::now() + t;
            Some(limit.map_or(d, |l| l.min(d)))
        }
        (None, limit, deadline) => limit.or(deadline),
    };
    let progress: Vec<usize> = g.states.iter().map(|s| mdp.progress(s)).collect();

    let mut ids: HashMap<&str, u32> = HashMap::new();
    let mut actions: Vec<(String, String)> = Vec::new();
    let act: Vec<Vec<u32>> = g
        .actions
        .iter()
        .map(|list| {
            list.iter()
                .map(|(id, name, _, _)| {
                    *ids.entry(id.as_str()).or_insert_with(|| {
                        actions.push((id.clone(), name.clone()));
                        actions.len() as u32 - 1
                    })
                })
                .collect()
        })
        .collect();

    let mut nodes = vec![TrieNode {
        parent: None,
        outcome: Outcome::Start,
        kind: NodeKind::Restart,
        reach: 0,
        hits: 0,
        uses: 0,
        progress: 0,
        spent: 0.0,
    }];
    // (parent, outcome, action | HIT | RESTART) → node.
    const HIT: u32 = u32::MAX;
    const RESTART: u32 = u32::MAX - 1;
    const STUCK: u32 = u32::MAX - 2;
    let mut index: HashMap<(usize, Outcome, u32), usize> = HashMap::new();
    let mut truncated = false;
    let mut child = |nodes: &mut Vec<TrieNode>,
                     truncated: &mut bool,
                     parent: usize,
                     outcome: Outcome,
                     key: u32| {
        if let Some(&i) = index.get(&(parent, outcome, key)) {
            return Some(i);
        }
        if nodes.len() >= MAX_TRIE_NODES {
            *truncated = true;
            return None;
        }
        nodes.push(TrieNode {
            parent: Some(parent),
            outcome,
            kind: match key {
                HIT => NodeKind::Hit,
                RESTART => NodeKind::Restart,
                STUCK => NodeKind::Stuck,
                a => NodeKind::Action(a),
            },
            reach: 0,
            hits: 0,
            uses: 0,
            progress: 0,
            spent: 0.0,
        });
        index.insert((parent, outcome, key), nodes.len() - 1);
        Some(nodes.len() - 1)
    };

    // What the attempts cost: every failed one with the base that replaces it.
    let (mut attempts, mut hits, mut stuck) = (0u64, 0u64, 0u64);
    let (mut fail_n, mut fail_sum, mut fail_sq) = (0u64, 0.0f64, 0.0f64);
    let mut fail_kept: Vec<f64> = Vec::new();
    let mut hit_costs: Vec<f64> = Vec::new();
    let mut path: Vec<usize> = Vec::new();
    // (node, cost, gave progress) of each use in the attempt, to roll it back if cut.
    let mut done: Vec<(usize, f64, bool)> = Vec::new();
    while attempts < opts.max_attempts {
        if attempts % 256 == 0 && attempts > 0 && sim_late(opts, until) {
            break;
        }
        if hits >= ENOUGH_HITS && attempts >= ENOUGH_ATTEMPTS {
            break;
        }
        attempts += 1;
        nodes[0].reach += 1;
        path.clear();
        done.clear();
        let mut s = 0usize;
        let mut cost = 0.0;
        let mut open: Option<usize> = None;
        let mut tracking = true;
        let mut last = Outcome::Start;
        let mut end = End::Stuck;
        let mut cut = false;
        let mut restart_cost = 0.0;
        for step in 0..opts.max_actions {
            if step % 4096 == 4095 && sim_late(opts, until) {
                cut = true;
                break;
            }
            visits[s] += 1;
            if g.goal[s] {
                end = End::Hit;
                break;
            }
            let Some(k) = choice[s] else {
                if let Some(r) = g.restart[s] {
                    end = End::Restart;
                    restart_cost = r;
                }
                break;
            };
            let (_, _, c, outs) = &g.actions[s][k];
            cost += c;
            let key = act[s][k];
            if tracking {
                let same = open.is_some_and(|o| {
                    last == Outcome::Same && nodes[o].kind == NodeKind::Action(key)
                });
                if !same {
                    open = child(&mut nodes, &mut truncated, open.unwrap_or(0), last, key);
                    if let Some(o) = open {
                        nodes[o].reach += 1;
                        path.push(o);
                    }
                }
                match open {
                    Some(o) => {
                        nodes[o].uses += 1;
                        nodes[o].spent += c;
                        done.push((o, *c, false));
                    }
                    None => tracking = false,
                }
            }
            let mut pick = rng.unit();
            let mut next = outs[outs.len() - 1].0;
            for &(t, p) in outs {
                if pick < p {
                    next = t;
                    break;
                }
                pick -= p;
            }
            let class = if progress[next] > progress[s] {
                Outcome::Progress
            } else if progress[next] < progress[s] {
                Outcome::Regress
            } else {
                Outcome::Same
            };
            if class == Outcome::Progress
                && tracking
                && let Some(o) = open
            {
                nodes[o].progress += 1;
                if let Some(d) = done.last_mut() {
                    d.2 = true;
                }
            }
            last = class;
            s = next;
        }
        if cut {
            // Stopped by the clock mid-attempt: not an outcome of the policy.
            attempts -= 1;
            nodes[0].reach -= 1;
            for &i in &path {
                nodes[i].reach -= 1;
            }
            for &(i, c, progressed) in &done {
                nodes[i].uses -= 1;
                nodes[i].spent -= c;
                if progressed {
                    nodes[i].progress -= 1;
                }
            }
            break;
        }
        if end == End::Stuck {
            stuck += 1;
            if tracking
                && let Some(t) = child(&mut nodes, &mut truncated, open.unwrap_or(0), last, STUCK)
            {
                nodes[t].reach += 1;
            }
            continue;
        }
        if tracking {
            let key = if end == End::Hit { HIT } else { RESTART };
            if let Some(t) = child(&mut nodes, &mut truncated, open.unwrap_or(0), last, key) {
                nodes[t].reach += 1;
                path.push(t);
            }
            if end == End::Hit {
                for &i in &path {
                    nodes[i].hits += 1;
                }
                nodes[0].hits += 1;
            }
        }
        match end {
            End::Hit => {
                hits += 1;
                if hit_costs.len() < KEPT_COSTS * 16 {
                    hit_costs.push(cost);
                }
            }
            _ => {
                let c = cost + restart_cost + entry;
                fail_n += 1;
                fail_sum += c;
                fail_sq += c * c;
                if fail_kept.len() < KEPT_COSTS {
                    fail_kept.push(c);
                }
            }
        }
    }

    sol.trie = Some(PolicyTrie {
        attempts,
        hits,
        stuck,
        truncated,
        actions,
        nodes,
    });

    // Total costs of whole crafts: a geometric number of failed attempts, then one that ends
    // (a hit, or stuck: unfinished).
    let runs = MIN_SAMPLES.max(opts.runs);
    let ended = (hits + stuck) as f64;
    let mut costs: Vec<f64> = Vec::new();
    let mut within = 0u32;
    if hits > 0 && attempts > 0 {
        // Chance the next attempt is not a failed one.
        let q = ended / attempts as f64;
        let p_hit_given_end = hits as f64 / ended;
        let fail_mean = if fail_n > 0 {
            fail_sum / fail_n as f64
        } else {
            0.0
        };
        let fail_sd = if fail_n > 1 {
            ((fail_sq / fail_n as f64 - fail_mean * fail_mean).max(0.0)).sqrt()
        } else {
            0.0
        };
        for _ in 0..runs {
            let failures = if q >= 1.0 {
                0.0
            } else {
                ((-rng.unit()).ln_1p() / (-q).ln_1p()).floor().max(0.0)
            };
            if rng.unit() >= p_hit_given_end {
                continue;
            }
            let failed = if failures <= 64.0 {
                (0..failures as u64)
                    .map(|_| fail_kept[rng.below(fail_kept.len() as u64) as usize])
                    .sum::<f64>()
            } else {
                (failures * fail_mean + fail_sd * failures.sqrt() * normal(&mut rng)).max(0.0)
            };
            let last = hit_costs[rng.below(hit_costs.len() as u64) as usize];
            let total = entry + failed + last;
            if opts.budget.is_some_and(|b| total <= b) {
                within += 1;
            }
            costs.push(total);
        }
    }
    sol.runs = runs;
    sol.finished = costs.len() as u32;
    sol.sim_mean = (!costs.is_empty()).then(|| costs.iter().sum::<f64>() / costs.len() as f64);
    costs.sort_by(f64::total_cmp);
    // `i` twentieths: unfinished crafts sit above every finished one.
    let pct = |i: usize| -> Option<f64> {
        let rank = (i * runs as usize).div_ceil(20).max(1);
        (hits >= MIN_HITS_FOR_QUANTILES && rank <= costs.len()).then(|| costs[rank - 1])
    };
    sol.p10_cost = pct(2);
    sol.p50_cost = pct(10);
    sol.p90_cost = pct(18);
    let all: Option<Vec<f64>> = (1..20).map(pct).collect();
    sol.quantiles = all.unwrap_or_default();
    if opts.budget.is_some() && hits >= MIN_HITS_FOR_QUANTILES {
        sol.p_within_budget = Some(f64::from(within) / f64::from(runs));
    }
    let total: u64 = visits.iter().sum();
    let mut order: Vec<usize> = (0..g.states.len()).filter(|&s| visits[s] > 0).collect();
    order.sort_by(|&a, &b| visits[b].cmp(&visits[a]).then(a.cmp(&b)));
    sol.guide = order
        .into_iter()
        .take(opts.guide_lines)
        .map(|s| PolicyLine {
            state: mdp.describe(&g.states[s]),
            decision: if g.goal[s] {
                Decision::Done
            } else {
                match choice[s] {
                    Some(k) => Decision::Use {
                        id: g.actions[s][k].0.clone(),
                        name: g.actions[s][k].1.clone(),
                    },
                    None if g.restart[s].is_some() => Decision::Restart,
                    None => Decision::Stuck,
                }
            },
            expected_cost: v[s],
            visit_share: visits[s] as f64 / total.max(1) as f64,
        })
        .collect();
}

/// The policy as readable lines.
pub fn render(sol: &Solution) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    match sol.expected_cost {
        Some(c) => {
            let _ = writeln!(out, "Best policy: expected cost {c:.2}");
        }
        None => {
            out.push_str("The target can't be reached with these currencies.\n");
            return out;
        }
    }
    for line in &sol.guide {
        let what = match &line.decision {
            Decision::Done => "done, stop.".to_string(),
            Decision::Use { name, .. } => format!("use {name}."),
            Decision::Restart => "start over with a new base.".to_string(),
            Decision::Stuck => "stuck: start over.".to_string(),
        };
        let _ = writeln!(
            out,
            "- If the item is {}: {what} (expected cost from here {:.2})",
            line.state, line.expected_cost
        );
    }
    out.push_str("- Any other item: start over with a new base.\n");
    out
}
