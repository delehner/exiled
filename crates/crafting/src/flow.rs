//! A strategy as flow steps for the overlay's chart: the same tree that was priced and
//! written as the guide, with what the simulation saw at each step.

use std::collections::HashMap;

use domain::{FlowKind, FlowMethodKind, FlowMod, FlowOutcome, FlowStep};

use crate::data::{Affix, Effect, MethodDef, ModKind};
use crate::engine::{Ctx, Engine, ReqC};
use crate::evaluate::Trace;
use crate::mdp::{NodeKind, Outcome, PolicyTrie};
use crate::strategy::{Step, Strategy};
use crate::target::{Item, Target};

/// Most mods listed for a random addition.
const POOL_LIMIT: usize = 6;

pub(crate) struct Walk<'a> {
    engine: &'a Engine,
    start: &'a Item,
    ctx: &'a Ctx,
    goal: &'a [ReqC],
    use_price: &'a [f64],
    trace: &'a Trace,
    /// Some earlier step changes the item's mods: later pools are not the starting item's.
    mods_changed: bool,
    pool_done: bool,
    next: u32,
    out: Vec<FlowStep>,
}

pub(crate) fn build(
    engine: &Engine,
    start: &Item,
    strategy: &Strategy,
    _target: &Target,
    (ctx, goal, use_price): (&Ctx, &[ReqC], &[f64]),
    trace: &Trace,
) -> Vec<FlowStep> {
    let mut w = Walk {
        engine,
        start,
        ctx,
        goal,
        use_price,
        trace,
        mods_changed: false,
        pool_done: false,
        next: 0,
        out: Vec::new(),
    };
    w.steps(&strategy.steps, 0, false);
    w.out
}

impl Walk<'_> {
    fn steps(&mut self, steps: &[Step], depth: u32, otherwise: bool) {
        for step in steps {
            let id = self.next;
            self.next += 1;
            let mut node = self.node(id, depth, otherwise, FlowKind::Use);
            match step {
                Step::Use { method } => self.method(&mut node, method),
                Step::UseUntil {
                    method,
                    until,
                    max_uses,
                } => {
                    node.kind = FlowKind::UseUntil;
                    node.max_uses = Some(*max_uses);
                    node.condition = self.engine.condition_text(until).ok();
                    self.method(&mut node, method);
                }
                Step::If {
                    condition,
                    then,
                    otherwise: other,
                } => {
                    node.kind = FlowKind::Decision;
                    node.condition = self.engine.condition_text(condition).ok();
                    self.out.push(node);
                    self.steps(then, depth + 1, false);
                    self.steps(other, depth + 1, true);
                    continue;
                }
                Step::Repeat {
                    steps: inner,
                    until,
                    max_times,
                } => {
                    node.kind = FlowKind::Repeat;
                    node.max_uses = Some(*max_times);
                    node.condition = self.engine.condition_text(until).ok();
                    self.out.push(node);
                    // Unrolled copies share the numbers of the first.
                    let first = self.next;
                    self.steps(inner, depth + 1, false);
                    self.next = first + crate::strategy::node_count(inner);
                    continue;
                }
                Step::Foresee {
                    lock,
                    accept,
                    otherwise: other,
                    ..
                } => {
                    node.kind = FlowKind::Foresee;
                    node.condition = self.engine.condition_text(accept).ok();
                    self.method(&mut node, lock);
                    self.out.push(node);
                    self.steps(other, depth + 1, true);
                    continue;
                }
                Step::Restart => node.kind = FlowKind::Restart,
                Step::Stop => node.kind = FlowKind::Stop,
            }
            self.out.push(node);
        }
    }

    fn node(&self, id: u32, depth: u32, otherwise: bool, kind: FlowKind) -> FlowStep {
        let i = id as usize;
        let t = self.trace;
        let attempts = t.attempts as f64;
        let share = |n: u64| (t.attempts > 0).then(|| (n as f64 / attempts).min(1.0));
        let reach = t.reach.get(i).copied().unwrap_or(0);
        let applied = t.uses[i];
        let locks = t.locks[i];
        FlowStep {
            id,
            depth,
            otherwise,
            kind,
            method: None,
            method_kind: None,
            effects: Vec::new(),
            condition: None,
            max_uses: None,
            unit_cost: None,
            guaranteed: Vec::new(),
            pool: Vec::new(),
            reach: share(reach),
            uses: (reach > 0)
                .then_some((if locks > 0 { locks } else { applied }) as f64 / reach as f64),
            taken: (locks > 0).then_some(applied as f64 / locks as f64),
            progress: if applied > 0 {
                Some(t.progress[i] as f64 / applied as f64)
            } else {
                None
            },
            cost: (t.attempts > 0 && t.spent[i] > 0.0).then(|| t.spent[i] / attempts),
            ends_hit: share(t.ends_hit.get(i).copied().unwrap_or(0)),
            ends_miss: share(t.ends_miss.get(i).copied().unwrap_or(0)),
            outcome: None,
            branch_chance: None,
        }
    }

    /// Fills in what is known about the method of a step.
    fn method(&mut self, node: &mut FlowStep, id: &str) {
        let Ok(mi) = self.engine.method(id) else {
            return;
        };
        let def = &self.engine.methods()[mi];
        node.method = Some(def.name.clone());
        node.method_kind = Some(method_kind(def));
        node.effects = effects(def);
        let price = self.use_price.get(mi).copied().filter(|p| *p > 0.0);
        node.unit_cost = price;
        node.guaranteed = self.guaranteed(def);
        let random = def
            .effects
            .iter()
            .any(|e| matches!(e, Effect::AddRandom { .. }));
        if random && !self.pool_done && !self.mods_changed {
            self.pool_done = true;
            node.pool = self.pool(id);
        }
        if def
            .effects
            .iter()
            .any(|e| !matches!(e, Effect::SetRarity { .. } | Effect::Foresee))
        {
            self.mods_changed = true;
        }
    }

    fn guaranteed(&self, def: &MethodDef) -> Vec<String> {
        let mut tags = self.ctx.tags.clone();
        tags.sort();
        let mut out = Vec::new();
        for e in &def.effects {
            if let Effect::AddGuaranteed { mods } = e
                && let Some(g) = mods
                    .iter()
                    .find(|g| g.tags.iter().all(|t| tags.contains(t)))
                && let Some(m) = self.engine.data().mods.iter().find(|m| m.id == g.mod_id)
            {
                out.push(m.text.clone());
            }
        }
        out
    }

    /// The mods the first random addition picks from, by group.
    fn pool(&self, method: &str) -> Vec<FlowMod> {
        let Ok(chances) = self.engine.pool_for(self.start, method) else {
            return Vec::new();
        };
        let mut by_group: HashMap<String, (String, f64, bool)> = HashMap::new();
        for c in &chances {
            let Some(m) = self.engine.mod_pos(&c.id) else {
                continue;
            };
            let def = &self.engine.data().mods[m];
            let key = def
                .groups
                .first()
                .cloned()
                .unwrap_or_else(|| def.id.clone());
            let wanted = self
                .goal
                .iter()
                .any(|r| self.engine.req_kind_matches(self.ctx, r, m));
            let e = by_group
                .entry(key)
                .or_insert((def.text.clone(), 0.0, false));
            e.1 += c.probability;
            e.2 |= wanted;
        }
        let mut out: Vec<FlowMod> = by_group
            .into_values()
            .map(|(label, probability, wanted)| FlowMod {
                label,
                probability,
                wanted,
            })
            .collect();
        out.sort_by(|a, b| {
            b.wanted
                .cmp(&a.wanted)
                .then(b.probability.total_cmp(&a.probability))
                .then(a.label.cmp(&b.label))
        });
        out.truncate(POOL_LIMIT);
        out
    }
}

fn method_kind(def: &MethodDef) -> FlowMethodKind {
    let name = def.name.to_lowercase();
    if def.id.contains('+') || name.contains("omen") {
        FlowMethodKind::Omen
    } else if name.contains("essence") {
        FlowMethodKind::Essence
    } else if def.effects.iter().any(|e| {
        matches!(
            e,
            Effect::AddRandom {
                pool: ModKind::Desecrated,
                ..
            }
        )
    }) {
        FlowMethodKind::Bones
    } else {
        FlowMethodKind::Currency
    }
}

fn effects(def: &MethodDef) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in &def.effects {
        let code = match e {
            Effect::SetRarity { .. } => "set_rarity",
            Effect::AddRandom {
                pool: ModKind::Desecrated,
                ..
            } => "add_desecrated",
            Effect::AddRandom {
                affix: Some(Affix::Prefix),
                ..
            } => "add_prefix",
            Effect::AddRandom {
                affix: Some(Affix::Suffix),
                ..
            } => "add_suffix",
            Effect::AddRandom { .. } => "add_random",
            Effect::RemoveRandom { .. } => "remove_random",
            Effect::Fracture => "fracture",
            Effect::Foresee => "foresee",
            Effect::RerollValues => "reroll",
            Effect::AddGuaranteed { .. } => "add_guaranteed",
        };
        if !out.iter().any(|c| c == code) {
            out.push(code.to_string());
        }
    }
    out
}

/// A branch taken in a smaller share of the attempts (of all attempts for a route that goes
/// on, of those reaching its step for an ending) is folded into "other cases".
const RARE_BRANCH: f64 = 0.05;
/// Most steps drawn for a policy.
const MAX_POLICY_STEPS: usize = 40;
/// Deepest nesting of side branches.
const MAX_SIDE_DEPTH: u32 = 3;
/// Attempts below which a policy's figures are rough.
const ROUGH_ATTEMPTS: u64 = 5_000;
/// Hits below which a policy's figures are rough.
const ROUGH_HITS: u64 = 100;

/// Whether the simulated attempts of a policy are too few for steady figures.
pub(crate) fn policy_is_rough(trie: &PolicyTrie) -> bool {
    trie.attempts < ROUGH_ATTEMPTS || trie.hits < ROUGH_HITS
}

/// The simulated attempts of a policy as flow steps: the route that most often reaches the
/// target as the main line, the other common outcomes of each step as branches (rare ones
/// folded into one "other cases" step), each step with its chance, uses and cost per attempt.
/// The flow and whether it was cut short (too many steps, or an untraced part of the attempts).
pub(crate) fn policy(engine: &Engine, trie: &PolicyTrie) -> (Vec<FlowStep>, bool) {
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); trie.nodes.len()];
    for (i, n) in trie.nodes.iter().enumerate() {
        if let Some(p) = n.parent {
            kids[p].push(i);
        }
    }
    let mut p = PolicyWalk {
        engine,
        trie,
        kids,
        out: Vec::new(),
        cut: trie.truncated,
    };
    p.children(0, 0, false);
    (p.out, p.cut)
}

struct PolicyWalk<'a> {
    engine: &'a Engine,
    trie: &'a PolicyTrie,
    kids: Vec<Vec<usize>>,
    out: Vec<FlowStep>,
    cut: bool,
}

impl PolicyWalk<'_> {
    fn share(&self, n: u64) -> Option<f64> {
        (self.trie.attempts > 0).then(|| (n as f64 / self.trie.attempts as f64).min(1.0))
    }

    /// Emits what follows node `at`: its side branches, then the main line.
    fn children(&mut self, at: usize, depth: u32, otherwise: bool) {
        let mut kids = self.kids[at].clone();
        // Nodes of an attempt cut by the clock keep no counts.
        kids.retain(|&i| self.trie.nodes[i].reach > 0);
        if kids.is_empty() {
            return;
        }
        let nodes = &self.trie.nodes;
        // The route that most often ends with the target is the main line; with no hit at
        // all, the most common action.
        let key = |&i: &usize| {
            let n = &nodes[i];
            (
                n.hits,
                !matches!(n.kind, NodeKind::Restart) as u64,
                n.reach,
                std::cmp::Reverse(i),
            )
        };
        // Attempts that ended stuck are "other cases", never a line of their own.
        let mut folded = 0u64;
        kids.retain(|&i| {
            let stuck = matches!(nodes[i].kind, NodeKind::Stuck);
            if stuck {
                folded += nodes[i].reach;
            }
            !stuck
        });
        let main = kids.iter().copied().max_by_key(key);
        kids.retain(|i| Some(*i) != main);
        kids.sort_by_key(|&i| (std::cmp::Reverse(nodes[i].reach), i));
        for i in kids {
            let n = &nodes[i];
            let of_step = n.reach as f64 / nodes[at].reach.max(1) as f64;
            let of_all = self.share(n.reach).unwrap_or(0.0);
            // An ending is one line: kept when it is a fair part of the step's attempts.
            // A route that goes on is drawn only when it matters among all attempts.
            let ending = !matches!(n.kind, NodeKind::Action(_));
            let keep = if ending {
                of_step >= RARE_BRANCH
            } else {
                of_all >= RARE_BRANCH && depth < MAX_SIDE_DEPTH
            };
            if keep && self.out.len() < MAX_POLICY_STEPS {
                self.node(i, depth + 1, true);
            } else {
                self.cut |= keep;
                folded += n.reach;
            }
        }
        if let Some(m) = main {
            // The main line and the other cases keep room within the limit.
            if folded > 0 && self.out.len() + 2 <= MAX_POLICY_STEPS {
                self.other(at, folded, depth + 1);
                folded = 0;
            }
            if self.out.len() < MAX_POLICY_STEPS {
                self.node(m, depth, otherwise);
            } else {
                self.cut = true;
            }
        }
        if folded > 0 {
            if self.out.len() < MAX_POLICY_STEPS {
                self.other(at, folded, depth + 1);
            } else {
                self.cut = true;
            }
        }
    }

    fn other(&mut self, parent: usize, reach: u64, depth: u32) {
        let id = self.out.len() as u32;
        let mut s = blank(id, depth, true, FlowKind::Other);
        s.reach = self.share(reach);
        s.branch_chance = Some(reach as f64 / self.trie.nodes[parent].reach.max(1) as f64);
        self.out.push(s);
    }

    fn node(&mut self, i: usize, depth: u32, otherwise: bool) {
        let n = &self.trie.nodes[i];
        let id = self.out.len() as u32;
        let kind = match n.kind {
            NodeKind::Action(_) => FlowKind::Use,
            NodeKind::Hit => FlowKind::Stop,
            NodeKind::Restart => FlowKind::Restart,
            NodeKind::Stuck => FlowKind::Other,
        };
        let mut s = blank(id, depth, otherwise, kind);
        s.reach = self.share(n.reach);
        s.outcome = match n.outcome {
            Outcome::Start => None,
            Outcome::Progress => Some(FlowOutcome::Progress),
            Outcome::Same => Some(FlowOutcome::Same),
            Outcome::Regress => Some(FlowOutcome::Regress),
        };
        let above = n.parent.map_or(0, |p| self.trie.nodes[p].reach);
        s.branch_chance = (above > 0).then(|| (n.reach as f64 / above as f64).min(1.0));
        match n.kind {
            NodeKind::Action(a) => {
                let (mid, name) = &self.trie.actions[a as usize];
                s.uses = (n.reach > 0).then_some(n.uses as f64 / n.reach as f64);
                s.progress = (n.uses > 0).then_some(n.progress as f64 / n.uses as f64);
                s.cost = (n.spent > 0.0).then_some(n.spent / self.trie.attempts.max(1) as f64);
                s.unit_cost = (n.uses > 0 && n.spent > 0.0).then_some(n.spent / n.uses as f64);
                s.method = Some(name.clone());
                match self.engine.method(mid) {
                    Ok(mi) => {
                        let def = &self.engine.methods()[mi];
                        s.method_kind = Some(method_kind(def));
                        s.effects = effects(def);
                    }
                    Err(_) => s.method_kind = Some(FlowMethodKind::Currency),
                }
                let ends = |kind: &NodeKind| {
                    self.kids[i]
                        .iter()
                        .filter(|&&k| &self.trie.nodes[k].kind == kind)
                        .map(|&k| self.trie.nodes[k].reach)
                        .sum::<u64>()
                };
                s.ends_hit = self.share(ends(&NodeKind::Hit)).filter(|v| *v > 0.0);
                s.ends_miss = self.share(ends(&NodeKind::Restart)).filter(|v| *v > 0.0);
            }
            NodeKind::Hit => s.ends_hit = self.share(n.reach),
            NodeKind::Restart | NodeKind::Stuck => s.ends_miss = self.share(n.reach),
        }
        self.out.push(s);
        self.children(i, depth, otherwise);
    }
}

fn blank(id: u32, depth: u32, otherwise: bool, kind: FlowKind) -> FlowStep {
    FlowStep {
        id,
        depth,
        otherwise,
        kind,
        method: None,
        method_kind: None,
        effects: Vec::new(),
        condition: None,
        max_uses: None,
        unit_cost: None,
        guaranteed: Vec::new(),
        pool: Vec::new(),
        reach: None,
        uses: None,
        taken: None,
        progress: None,
        cost: None,
        ends_hit: None,
        ends_miss: None,
        outcome: None,
        branch_chance: None,
    }
}
