//! Crafting engine for exiled (Phase 4 of `docs/plan.md`): pure Rust, no Tauri, no network.
//!
//! - [`data`]: the JSON shape of a league's crafting data. Game rules are data: affix caps,
//!   what each currency does ([`data::Effect`], a few generic operations), minimum modifier
//!   levels, essence mods. Nothing league-specific is in the code.
//! - [`Engine`]: validated data; the eligible mod pool ([`Engine::pool`]) and the exact outcome
//!   of one use of a method ([`Engine::step`]).
//! - [`strategy`]: what to use and when to stop or start over, as a serialisable tree.
//! - [`Engine::evaluate`]: chance per attempt, expected attempts and cost (exact when the
//!   strategy is small enough), and a seeded Monte Carlo for the spread (p10/p50/p90).
//! - [`Engine::guide`]: the same tree as readable steps with decision points.
//! - [`strategies`]: the strategy library (templates built from what the data offers: omen
//!   pairs, essences, alloys, bones, fracturing, foresight) and [`Engine::optimize`], which
//!   prices them all and ranks them next to the best policy from [`mdp`] (stochastic
//!   shortest path over item states, solved on concrete items or on the lumped [`Mdp`]).
//! - [`domain`]: `domain::CraftPlanner` for the rest of the app (ADR 0009): a build slot or a
//!   checked item as the engine's target, the optimizer's ranking as `CraftPlanSummary`s in
//!   the base unit of the poe2scout rates ([`EnginePlanner`]).
//! - [`weights`]: pluggable mod weights ([`Engine::with_weights`]) with a [`Confidence`] on
//!   each chance; [`Engine::infer`]: which method explains an observed before/after change.
//!
//! Every probability is an estimate from the data's weights (game files carry no real
//! weights; see `docs/research/crafting-data.md`): show them as such, with the data source.

pub mod bounded;
pub mod custom;
pub mod data;
pub mod domain;
mod engine;
mod evaluate;
mod flow;
mod from_parsed;
mod guide;
mod infer;
pub mod loader;
pub mod lumped;
pub mod mdp;
mod model;
pub mod presets;
pub mod remote;
mod rng;
pub mod strategies;
pub mod strategy;
mod target;
pub mod texts;
pub mod weights;

pub use data::{Affix, Dataset, Rarity};
pub use domain::{EnginePlanner, MappedTarget, RatesPrices, craft_plan_tool};
pub use engine::{Blocked, Engine, Error, ModChance, StepChance};
pub use evaluate::{
    Estimate, Evaluation, ExactModel, FnPrices, Prices, SimOptions, SimStop, Simulation, Usage,
};
pub use from_parsed::{Mapped, normalize};
pub use infer::Inference;
pub use loader::{League, LoadError};
pub use lumped::{Mdp, MdpAction, MdpState};
pub use mdp::{Decision, PolicyTrie, Process, Solution, SolveOptions};
pub use rng::Rng;
pub use strategies::{Candidate, OptimizeRequest, Optimized, PartialBase, Ranked, Risk, Skipped};
pub use strategy::{Condition, Step, Strategy};
pub use target::{Alternative, Item, ItemMod, Requirement, Target};
pub use weights::{Confidence, TemplateWeights, Weight, WeightKind, WeightSource, WeightsOrigin};
