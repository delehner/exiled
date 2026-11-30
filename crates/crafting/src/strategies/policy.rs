//! The crafting engine as an [`Mdp`]: states are items, actions are methods (omen pairs and
//! essences included) with their price.

use crate::engine::{Ctx, Engine, Error, ReqC, RollSplit, State};
use crate::evaluate::Prices;
use crate::mdp::{Action, Process};
use crate::target::{Item, Target};

pub(crate) struct EngineMdp<'a> {
    engine: &'a Engine,
    ctx: Ctx,
    start: State,
    reqs: Vec<ReqC>,
    split: RollSplit,
    /// (method index, price of one use).
    actions: Vec<(usize, f64)>,
    base_price: f64,
    /// What a failed item sells for when starting over.
    salvage: f64,
}

impl<'a> EngineMdp<'a> {
    /// `allowed`: whether a method may be used (available and priced).
    pub(crate) fn new(
        engine: &'a Engine,
        start: &Item,
        target: &Target,
        prices: &dyn Prices,
        base_price: f64,
        salvage: f64,
        allowed: &dyn Fn(&str) -> bool,
    ) -> Result<Self, Error> {
        let (ctx, st) = engine.load(start)?;
        let reqs = engine.target_reqs(start, target)?;
        let split = engine.roll_split(&ctx, &reqs);
        let mut actions = Vec::new();
        for (i, def) in engine.methods().iter().enumerate() {
            if engine.foresees(i) || !allowed(&def.id) {
                continue;
            }
            let mut price = 0.0;
            let mut priced = true;
            for c in def.cost_items() {
                match prices.price(&c.item) {
                    Some(p) => price += p * f64::from(c.count),
                    None => priced = false,
                }
            }
            if priced {
                actions.push((i, price));
            }
        }
        Ok(Self {
            engine,
            ctx,
            start: st,
            reqs,
            split,
            actions,
            base_price,
            salvage,
        })
    }
}

impl Process for EngineMdp<'_> {
    type State = State;

    fn start(&self) -> State {
        self.start.clone()
    }

    fn entry_cost(&self) -> f64 {
        self.base_price
    }

    fn is_goal(&self, s: &State) -> bool {
        self.engine.all_met(&self.ctx, &self.reqs, s)
    }

    fn actions(&self, s: &State) -> Vec<Action<State>> {
        let mut out = Vec::new();
        for &(m, cost) in &self.actions {
            let Ok(dist) = self
                .engine
                .apply_exact(&self.ctx, s, m, &self.split, None, &self.reqs)
            else {
                continue;
            };
            if dist.len() == 1 && dist[0].0 == *s {
                continue;
            }
            let def = &self.engine.methods()[m];
            out.push(Action {
                id: def.id.clone(),
                name: def.name.clone(),
                cost,
                outcomes: dist,
            });
        }
        out
    }

    fn restart_cost(&self, s: &State) -> Option<f64> {
        // Starting over from an untouched base would only buy the same base again.
        (*s != self.start).then_some(-self.salvage)
    }

    fn progress(&self, s: &State) -> usize {
        self.reqs
            .iter()
            .filter(|r| self.engine.req_met(&self.ctx, r, s))
            .count()
    }

    fn describe(&self, s: &State) -> String {
        let met = self.progress(s);
        let mods: Vec<String> = s
            .mods
            .iter()
            .map(|i| {
                let id = &self.engine.data().mods[i.m].id;
                if i.fractured {
                    format!("{id} (fractured)")
                } else {
                    id.clone()
                }
            })
            .collect();
        let list = if mods.is_empty() {
            "no mods".to_string()
        } else {
            mods.join(", ")
        };
        format!(
            "{} with {list} ({met} of {} target mods)",
            s.rarity.label(),
            self.reqs.len()
        )
    }
}

/// The engine's lumped [`Mdp`](crate::lumped::Mdp) as a [`Process`] (states are indices).
pub(crate) struct LumpedProcess<'a> {
    pub(crate) mdp: &'a crate::lumped::Mdp,
    pub(crate) base_price: f64,
    pub(crate) salvage: f64,
}

impl Process for LumpedProcess<'_> {
    type State = usize;

    fn start(&self) -> usize {
        self.mdp.start
    }

    fn entry_cost(&self) -> f64 {
        self.base_price
    }

    fn is_goal(&self, s: &usize) -> bool {
        self.mdp.states[*s].hit
    }

    fn actions(&self, s: &usize) -> Vec<Action<usize>> {
        self.mdp.transitions[*s]
            .iter()
            .zip(&self.mdp.actions)
            .filter_map(|(t, a)| {
                let outs = t.as_ref()?;
                if outs.len() == 1 && outs[0].0 == *s {
                    return None;
                }
                Some(Action {
                    id: a.method.clone(),
                    name: a.name.clone(),
                    cost: a.cost,
                    outcomes: outs.clone(),
                })
            })
            .collect()
    }

    fn restart_cost(&self, s: &usize) -> Option<f64> {
        (*s != self.mdp.start).then_some(-self.salvage)
    }

    fn progress(&self, s: &usize) -> usize {
        self.mdp.states[*s].met.iter().filter(|m| **m).count()
    }

    fn describe(&self, s: &usize) -> String {
        let st = &self.mdp.states[*s];
        let met = st.met.iter().filter(|m| **m).count();
        format!(
            "{} with {} prefixes and {} suffixes ({met} of {} target mods: {})",
            st.rarity.label(),
            st.prefixes,
            st.suffixes,
            st.met.len(),
            st.met
                .iter()
                .enumerate()
                .map(|(i, m)| format!("#{} {}", i + 1, if *m { "yes" } else { "no" }))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}
