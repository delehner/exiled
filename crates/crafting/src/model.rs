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
}

impl Model for Concrete<'_> {
    type S = State;

    fn start(&self) -> State {
        self.start.clone()
    }

    fn apply(&self, s: &State, method: usize) -> Result<Vec<(State, f64)>, ApplyError> {
        self.engine
            .apply_exact(self.ctx, s, method, self.split, None)
    }

    fn sat(&self, s: &State) -> u64 {
        self.reqs
            .iter()
            .enumerate()
            .filter(|(_, r)| self.engine.req_met(self.ctx, r, s))
            .fold(0, |acc, (i, _)| acc | (1 << i))
    }

    fn has_free(&self, s: &State, affix: Affix) -> bool {
        self.engine.has_free(s, affix)
    }

    fn approximate(&self) -> bool {
        false
    }
}
