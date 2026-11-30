//! A strategy as flow steps for the overlay's chart: the same tree that was priced and
//! written as the guide, with what the simulation saw at each step.

use std::collections::HashMap;

use domain::{FlowKind, FlowMethodKind, FlowMod, FlowStep};

use crate::data::{Affix, Effect, MethodDef, ModKind};
use crate::engine::{Ctx, Engine, ReqC};
use crate::evaluate::Trace;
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
                .then(|| (if locks > 0 { locks } else { applied }) as f64 / reach as f64),
            taken: (locks > 0).then(|| applied as f64 / locks as f64),
            progress: (applied > 0).then(|| t.progress[i] as f64 / applied as f64),
            cost: (t.attempts > 0 && t.spent[i] > 0.0).then(|| t.spent[i] / attempts),
            ends_hit: share(t.ends_hit.get(i).copied().unwrap_or(0)),
            ends_miss: share(t.ends_miss.get(i).copied().unwrap_or(0)),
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
