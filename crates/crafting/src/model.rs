//! What the exact evaluator walks: item states and the outcomes of one method use.
//!
//! Two models implement [`Model`]:
//! - [`Concrete`]: every mod on the item, exactly as the engine applies methods. Exact, but
//!   the number of states grows like pool^mods, so it is only used for small pools (and as
//!   the reference in tests).
//! - [`crate::lumped::Lumped`]: states relative to the target, where mods that don't matter
//!   collapse into counts. Scales to real pools; approximate where noted there.

use std::fmt::Debug;
use std::hash::Hash;

use crate::data::Affix;
use crate::engine::{ApplyError, Ctx, Engine, ReqC, RollSplit, State};

pub(crate) trait Model {
    type S: Clone + Eq + Hash + Ord + Debug;

    fn start(&self) -> Self::S;

    /// Every outcome of one use of `method`, with its probability.
    fn apply(&self, s: &Self::S, method: usize) -> Result<Vec<(Self::S, f64)>, ApplyError>;

    /// Bit `i` set when requirement `i` (of the list the model was built with) is met.
    fn sat(&self, s: &Self::S) -> u64;

    fn has_free(&self, s: &Self::S, affix: Affix) -> bool;

    /// Removable mods meeting none of the requirements in `target` (bits), of `affix` only
    /// when set.
    fn unwanted(&self, s: &Self::S, affix: Option<Affix>, target: u64) -> u32;

    /// Requirements (bits) met by a fractured mod.
    fn fractured_sat(&self, s: &Self::S) -> u64;

    /// The item has a desecrated mod.
    fn has_desecrated(&self, s: &Self::S) -> bool;

    /// True when the model approximates (see [`crate::lumped`]).
    fn approximate(&self) -> bool;
}

/// Exact model over concrete items.
pub(crate) struct Concrete<'a> {
    pub(crate) engine: &'a Engine,
    pub(crate) ctx: &'a Ctx,
    pub(crate) start: &'a State,
    pub(crate) reqs: &'a [ReqC],
    pub(crate) split: &'a RollSplit,
    /// Requirements `..n_target` are the target's slots, each filled by a different mod.
    pub(crate) n_target: usize,
}

impl Model for Concrete<'_> {
    type S = State;

    fn start(&self) -> State {
        self.start.clone()
    }

    fn apply(&self, s: &State, method: usize) -> Result<Vec<(State, f64)>, ApplyError> {
        self.engine
            .apply_exact(self.ctx, s, method, self.split, None, self.reqs)
    }

    fn sat(&self, s: &State) -> u64 {
        self.engine.met_mask(self.ctx, self.reqs, self.n_target, s)
    }

    fn has_free(&self, s: &State, affix: Affix) -> bool {
        self.engine.has_free(self.ctx, s, affix)
    }

    fn unwanted(&self, s: &State, affix: Option<Affix>, target: u64) -> u32 {
        s.mods
            .iter()
            .filter(|i| !i.fractured && affix.is_none_or(|a| self.engine.affix_of(i.m) == a))
            .filter(|i| {
                !self
                    .reqs
                    .iter()
                    .enumerate()
                    .any(|(k, r)| target & (1 << k) != 0 && self.engine.req_met_by(self.ctx, r, i))
            })
            .count() as u32
    }

    fn fractured_sat(&self, s: &State) -> u64 {
        self.reqs
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                s.mods
                    .iter()
                    .any(|i| i.fractured && self.engine.req_met_by(self.ctx, r, i))
            })
            .fold(0, |acc, (k, _)| acc | (1 << k))
    }

    fn has_desecrated(&self, s: &State) -> bool {
        self.engine.has_desecrated(s)
    }

    fn approximate(&self) -> bool {
        false
    }
}
