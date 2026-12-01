//! The crafting boundary: what other features ask the crafting engine and what they get
//! back. The engine (`crates/crafting`, issue #57) keeps its own detailed model (mod pools,
//! methods, simulator, decision tree); it implements [`CraftPlanner`] by converting from
//! these types, so upgrades, the UI and the agent never depend on its internals.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use crate::build::{ItemEffect, SlotTarget, StatTarget};
use crate::price::Rates;
use crate::telemetry::WeightsOrigin;

/// The item to craft: a base and the stats it must reach.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftTarget {
    /// The build slot it is for, when it comes from the build.
    pub slot: Option<String>,
    pub item_class: Option<String>,
    pub base_type: Option<String>,
    /// Item level of the bases the craft starts from: the source item's own level when it
    /// has one, else `None` and the engine picks the lowest that rolls every wanted tier.
    pub min_item_level: Option<u32>,
    /// Stats to reach: only lines a craft rolls or an essence gives
    /// ([`crate::StatKind::is_craftable`]). A stat with `max_tier` is reached by any roll of that tier or
    /// better; one without it is mapped by the planner from its rolled `values` to the tier
    /// they fall in (never an exact value). `origin` says how the planner gets it: a
    /// fractured mod comes from a base that has it fractured, a desecrated one from
    /// desecration, one marked crafted from the essence that gives it (or it is left out, said
    /// in the plan's notes).
    pub stats: Vec<StatTarget>,
    /// Broadened targets: each wants at least `count` mods out of its members, whichever they
    /// are (change `craft-flexible-targets`). A stat in `stats` is the group of one mod;
    /// old targets without this field load with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<CraftGroup>,
    /// What the target leaves out and why (runes, enchants, implicits, corruption;
    /// the planner adds what it did with a line marked crafted), for the view to say so.
    #[serde(default)]
    pub notes: Vec<String>,
    /// What the item's runes, enchants and implicits do to what it can hold (more affixes,
    /// mod families that roll on it). Fixed on the item: the planner counts them in the
    /// affix caps and the mod pool, and no currency removes them.
    #[serde(default)]
    pub effects: Vec<ItemEffect>,
}

impl CraftTarget {
    /// The craft target for a slot of the build, or `None` for a unique (bought, never
    /// crafted), on a base of the PoB item's level when it has one. Implicit, rune and
    /// enchant lines are dropped (said in `notes`), as is corruption; a line marked crafted stays,
    /// with its origin, for the planner (PoB marks essence mods crafted: the planner plans
    /// them through their essence or says it left them out). When a stat has a `max_tier`, the tier is the requirement and the exact
    /// roll (`min`) is dropped: any roll of that tier serves the build, and asking for the
    /// exact roll would make most crafts look impossible. Without a tier, `min` and
    /// `values` stay for the planner to map onto the tier they fall in.
    pub fn from_slot(target: &SlotTarget) -> Option<Self> {
        if target.is_unique() {
            return None;
        }
        let mut notes = Vec::new();
        let mut stats = Vec::new();
        let mut fixed = 0;
        for s in &target.stats {
            if !s.kind.is_craftable() {
                fixed += 1;
                continue;
            }
            stats.push(StatTarget {
                min: if s.max_tier.is_some() { None } else { s.min },
                ..s.clone()
            });
        }
        if fixed > 0 {
            notes.push(
                "Runes, enchants and implicits are not crafted: socket the runes separately."
                    .into(),
            );
        }
        if target.corrupted {
            notes.push(
                "The source item is corrupted: the crafted item won't be (corruption can't be planned)."
                    .into(),
            );
        }
        Some(Self {
            slot: target.slot().map(str::to_string),
            item_class: target.item_class.clone(),
            base_type: target.base_type.clone(),
            min_item_level: target.item_level,
            stats,
            groups: Vec::new(),
            notes,
            effects: target.effects.clone(),
        })
    }

    /// The craft target for a checked item (the hotkey's parsed item): its rolled lines,
    /// as [`CraftTarget::from_slot`] reads a build slot, on its base and item level. `None`
    /// for uniques and for items that are not crafted (currency, gems).
    pub fn from_item(item: &item_parser::Item) -> Option<Self> {
        use item_parser::Rarity;
        if !matches!(item.rarity, Rarity::Normal | Rarity::Magic | Rarity::Rare) {
            return None;
        }
        Self::from_slot(&SlotTarget::from_item(Vec::new(), item))
    }
}

/// A broadened craft target: "at least `count` of these mods", any of the `members` (each
/// with its own optional tier or minimum value). Each mod of the item counts for at most one
/// group slot, and two members of the same mod group can't both roll, so `count` can't
/// exceed the number of distinct mod groups among the members.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftGroup {
    /// At least this many mods (1 = any one of the members).
    #[serde(default = "one")]
    pub count: u32,
    pub members: Vec<StatTarget>,
    /// The preset the members came from (`craft_presets`), for the UI; the planner reads
    /// `members` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// How the plan's steps name the group, in the player's language; `None` = built from
    /// the members.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

fn one() -> u32 {
    1
}

/// What the player asks of a craft plan beyond the target (Craft view: budget, the
/// currencies they want to use, how many plans to compare). All money in
/// [`Rates::base_unit`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CraftRequest {
    /// Report each plan's chance to finish within this much (base unit).
    pub budget: Option<f64>,
    /// Only use these currencies (price names, e.g. "Exalted Orb"); empty = any with a
    /// price.
    pub currencies: Vec<String>,
    /// How many plans to return (0 = the planner's default).
    pub top: usize,
    /// Wall-clock budget for the whole search in milliseconds (`None` = the planner's
    /// default); what is not priced in time is listed in [`CraftPlans::skipped`].
    pub time_budget_ms: Option<u64>,
    /// When a stat's tier comes from its rolled value (no tier in the item text), also
    /// accept this many tiers below it (0 = that tier or better).
    pub tier_tolerance: u32,
    /// What a base with the target's fractured mod costs (base unit), when the player knows
    /// it; `None` = unknown (the plan counts a plain base and lists it as unpriced).
    pub fractured_base_price: Option<f64>,
    /// Set from another thread to stop early (the Craft view's Cancel); never serialised.
    #[serde(skip)]
    pub cancel: Option<Arc<AtomicBool>>,
}

impl PartialEq for CraftRequest {
    fn eq(&self, other: &Self) -> bool {
        self.budget == other.budget
            && self.currencies == other.currencies
            && self.top == other.top
            && self.time_budget_ms == other.time_budget_ms
            && self.tier_tolerance == other.tier_tolerance
            && self.fractured_base_price == other.fractured_base_price
    }
}

/// How much the total cost of a plan spreads around its mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CraftRisk {
    /// Standard deviation under half the mean.
    Low,
    /// Up to once the mean.
    Medium,
    /// More than the mean: some crafts cost several times the average.
    High,
    #[default]
    Unknown,
}

/// One of the ranked plans for a target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftPlanOption {
    /// Stable id of the strategy (`"essence_spam:<id>"`, `"policy"`...).
    pub id: String,
    /// The optimal policy (best action for every item state) rather than a fixed recipe.
    pub policy: bool,
    /// Chance the craft finishes within [`CraftRequest::budget`].
    pub chance_within_budget: Option<f64>,
    pub risk: CraftRisk,
    /// Modelling notes the player should know (assumptions, unconfirmed mechanics).
    pub notes: Vec<String>,
    /// `notes` as codes for the overlay's language, one per note.
    #[serde(default)]
    pub note_texts: Vec<crate::Text>,
    pub plan: CraftPlanSummary,
}

/// A strategy the planner did not rank, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftSkipped {
    pub id: String,
    pub reason: String,
    /// `reason` as a code for the overlay's language.
    #[serde(default)]
    pub reason_text: Option<crate::Text>,
}

/// The ranked plans for a target: cheapest expected cost first. All costs are estimates
/// in `base_unit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftPlans {
    /// The target as planned (item level filled in when the planner chose it).
    pub target: CraftTarget,
    pub base_unit: String,
    pub options: Vec<CraftPlanOption>,
    pub skipped: Vec<CraftSkipped>,
    /// Target stats the crafting data has no mod for: left out of the plans.
    pub unmatched: Vec<String>,
    /// The time budget or a cancel stopped the search before every strategy was priced.
    pub timed_out: bool,
    pub data_version: String,
    pub weights: WeightsOrigin,
}

impl CraftPlans {
    /// The cheapest plan, when there is one.
    pub fn best(&self) -> Option<&CraftPlanSummary> {
        self.options.first().map(|o| &o.plan)
    }
}

/// How a plan's figures were computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Figures {
    /// Exact, from walking every outcome of an attempt.
    Exact,
    /// From simulating whole crafts (seeded Monte Carlo); used when the exact walk is too
    /// large.
    Simulated,
}

/// A craft plan as other features show it. All costs are in [`Rates::base_unit`] of the
/// rates the plan was made with, and are estimates (plan, section 7). Mirrors the engine's
/// `Evaluation` (#70): `expected_cost`/`cost_std_dev` from the exact figures when there
/// are any, else from the simulation; percentiles from the simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftPlanSummary {
    pub target: CraftTarget,
    /// Strategy name as the engine labels it (e.g. "Essence spam").
    pub method: String,
    /// `method` as a code for the overlay's language.
    #[serde(default)]
    pub method_text: Option<crate::Text>,
    pub base_unit: String,
    /// Expected total cost (base item + currencies) until the target is hit, **excluding
    /// everything listed in `unpriced`** (counted as free). `None` when the target can't
    /// be reached this way.
    pub expected_cost: Option<f64>,
    /// Standard deviation of the total cost (the risk).
    pub cost_std_dev: Option<f64>,
    /// 10th, 50th and 90th percentile of the total cost (simulation), same exclusions as
    /// `expected_cost`.
    pub p10: Option<f64>,
    pub p50: Option<f64>,
    pub p90: Option<f64>,
    /// Chance one attempt reaches the target.
    pub success_chance: Option<f64>,
    pub expected_attempts: Option<f64>,
    pub figures: Figures,
    /// Readable steps with decision points ("if X, stop; else continue with Y").
    pub steps: Vec<String>,
    /// `steps` as codes for the overlay's language, one per step (empty when unknown).
    #[serde(default)]
    pub step_texts: Vec<crate::Text>,
    /// Items without a price, counted as free: currencies, and the base's name when no
    /// base price was given and none is known (engine's `Evaluation::missing_prices`).
    pub unpriced: Vec<String>,
    /// Where the crafting data came from, its league and version (`data/`).
    pub data_version: String,
    /// Where the probabilities came from (dataset, uniform, learned locally, server
    /// aggregates).
    pub weights: WeightsOrigin,
    /// The plan as a flow chart: one node per step of the strategy, in guide order, with
    /// what each step does and its odds and cost. For the optimal policy, which is a table
    /// of item states, the most common path of its simulated attempts with the branches at
    /// each decision (`FlowStep::outcome`).
    #[serde(default)]
    pub flow: Vec<FlowStep>,
    /// The simulated total cost at the 5th, 10th ... 95th percentile (19 values, same
    /// exclusions as `expected_cost`), to draw the spread; empty when not simulated.
    #[serde(default)]
    pub cost_quantiles: Vec<f64>,
    /// The flow's shares come from few simulated attempts or a simulation that stopped early:
    /// they are rough.
    #[serde(default)]
    pub flow_approximate: bool,
}

/// What a flow step is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowKind {
    /// Use a method once.
    Use,
    /// Use a method until a condition holds, at most `max_uses` times.
    UseUntil,
    /// A decision point: the steps under it (deeper `depth`) run when it holds, the
    /// `otherwise` ones when it does not.
    Decision,
    /// The steps under it run again while the condition does not hold.
    Repeat,
    /// Preview with Hinekora's Lock, then apply the first outcome that is good enough.
    Foresee,
    /// Give up on this item and start over with a new base.
    Restart,
    /// End the attempt here.
    Stop,
    /// Other ways the policy goes from the step above, each too rare to draw
    /// (`reach` is their sum).
    Other,
}

/// How the step above turned out, for the branches of a policy's flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowOutcome {
    /// The item got more of the target's mods.
    Progress,
    /// Nothing changed on the target mods.
    Same,
    /// The item lost target mods.
    Regress,
}

/// Which kind of currency a step uses, for the icon and the explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowMethodKind {
    Currency,
    Essence,
    Omen,
    Bones,
}

/// A mod a step can add, with the chance it is the one picked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowMod {
    /// The mod's name in the game data.
    pub label: String,
    pub probability: f64,
    /// It is one of the target's mods.
    pub wanted: bool,
}

/// One node of the plan's flow chart. Figures come from a seeded simulation of the
/// strategy (estimates), per attempt from a fresh base.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowStep {
    pub id: u32,
    /// How deep it sits under a decision or repeat (0 = main line).
    pub depth: u32,
    /// Under the `otherwise` side of the decision above it (or its "no preview" side).
    #[serde(default)]
    pub otherwise: bool,
    pub kind: FlowKind,
    /// The method used (`Use`, `UseUntil`, `Foresee`).
    pub method: Option<String>,
    pub method_kind: Option<FlowMethodKind>,
    /// What the method does, in short codes the overlay explains: `add_random`,
    /// `add_prefix`, `add_suffix`, `add_guaranteed`, `remove_random`, `fracture`,
    /// `reroll`, `set_rarity`, `foresee`, `add_desecrated`.
    #[serde(default)]
    pub effects: Vec<String>,
    /// The condition of a decision, repeat, until or foresee, as the guide words it.
    #[serde(default)]
    pub condition: Option<crate::Text>,
    pub max_uses: Option<u32>,
    /// Price of one use, in the plan's base unit (`None` when a currency has no price).
    pub unit_cost: Option<f64>,
    /// Mods a guaranteed step always adds.
    #[serde(default)]
    pub guaranteed: Vec<String>,
    /// Mods a random addition picks from, on the starting item (only when this is the first
    /// random addition and nothing before it changes the item's mods).
    #[serde(default)]
    pub pool: Vec<FlowMod>,
    /// Share of attempts that get to this step.
    pub reach: Option<f64>,
    /// Uses of the method per attempt that reaches it (for a foresight, previews).
    pub uses: Option<f64>,
    /// Foresight only: share of previews after which an option was applied.
    #[serde(default)]
    pub taken: Option<f64>,
    /// Share of uses that raise the number of target mods on the item.
    pub progress: Option<f64>,
    /// Expected cost of this step per attempt (uses times unit price).
    pub cost: Option<f64>,
    /// Share of attempts that end here with the target on the item.
    pub ends_hit: Option<f64>,
    /// Share of attempts that end here without it (start over with a new base).
    pub ends_miss: Option<f64>,
    /// Policy flows: how the step above turned out for this branch to be taken
    /// (`None` for the first step of an attempt and for template flows).
    #[serde(default)]
    pub outcome: Option<FlowOutcome>,
    /// Policy flows: chance of this branch once the step above is done.
    #[serde(default)]
    pub branch_chance: Option<f64>,
}

impl CraftPlanSummary {
    /// Without the overlay's message codes: what the agent reads is the English.
    pub fn english_only(&mut self) {
        self.method_text = None;
        self.step_texts.clear();
    }
}

/// A side of the item an affix count is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSide {
    Prefix,
    Suffix,
    /// Prefixes and suffixes together.
    Total,
}

/// One reason a target can't be crafted, with the rows of the target it is about (`stats`:
/// indices into [`CraftTarget::stats`]) and the rows to leave out to fix it (`drop`), so the
/// view can mark them and offer to plan without them. The overlay writes the sentence from
/// the code and the values; [`CraftIssue::english`] is for logs and the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CraftIssue {
    /// More mods than a rare holds (a hybrid counts once).
    TooManyAffixes {
        side: IssueSide,
        have: u32,
        max: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
        /// Broadened groups (indices into `CraftTarget.groups`) whose slots count here.
        #[serde(default)]
        groups: Vec<usize>,
        /// The groups to leave out to fix it.
        #[serde(default)]
        drop_groups: Vec<usize>,
    },
    /// A broadened group wants more mods than its members have different mod groups to give
    /// (two mods of one group never roll together); `available` is 0 when none can roll here.
    GroupTooFew {
        count: u32,
        available: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
        groups: Vec<usize>,
        drop_groups: Vec<usize>,
    },
    /// A group's count is 0 or above `max`.
    GroupCount {
        count: u32,
        max: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
        groups: Vec<usize>,
        drop_groups: Vec<usize>,
    },
    /// More broadened groups than the planner takes.
    TooManyGroups {
        have: u32,
        max: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
        groups: Vec<usize>,
        drop_groups: Vec<usize>,
    },
    /// The slots of the target (plain mods and groups) can't all be filled by different mods:
    /// `slots` slots but only `mods` different mod groups can fill them.
    GroupsShortage {
        slots: u32,
        mods: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
        groups: Vec<usize>,
        drop_groups: Vec<usize>,
    },
    /// Two rows are mods of one group: an item can't have both.
    SameGroup {
        a: String,
        b: String,
        stats: Vec<usize>,
        drop: Vec<usize>,
    },
    /// The base can't roll the mod at all.
    NotInPool {
        template: String,
        base: String,
        stats: Vec<usize>,
        drop: Vec<usize>,
    },
    /// The base rolls it, but only from a higher item level.
    LevelTooLow {
        template: String,
        level: u32,
        needs: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
    },
    /// The base rolls it, but never at the tier asked (`best` is the best there is).
    TierUnreachable {
        template: String,
        best: u32,
        stats: Vec<usize>,
        drop: Vec<usize>,
    },
    /// The row is a desecrated mod and no desecration method of the data applies to the base.
    NoDesecration {
        template: String,
        stats: Vec<usize>,
        drop: Vec<usize>,
    },
}

impl CraftIssue {
    /// The rows the issue is about.
    pub fn stats(&self) -> &[usize] {
        match self {
            Self::TooManyAffixes { stats, .. }
            | Self::GroupTooFew { stats, .. }
            | Self::GroupCount { stats, .. }
            | Self::TooManyGroups { stats, .. }
            | Self::GroupsShortage { stats, .. }
            | Self::SameGroup { stats, .. }
            | Self::NotInPool { stats, .. }
            | Self::LevelTooLow { stats, .. }
            | Self::TierUnreachable { stats, .. }
            | Self::NoDesecration { stats, .. } => stats,
        }
    }

    /// The rows to leave out to fix this issue.
    pub fn drop(&self) -> &[usize] {
        match self {
            Self::TooManyAffixes { drop, .. }
            | Self::GroupTooFew { drop, .. }
            | Self::GroupCount { drop, .. }
            | Self::TooManyGroups { drop, .. }
            | Self::GroupsShortage { drop, .. }
            | Self::SameGroup { drop, .. }
            | Self::NotInPool { drop, .. }
            | Self::LevelTooLow { drop, .. }
            | Self::TierUnreachable { drop, .. }
            | Self::NoDesecration { drop, .. } => drop,
        }
    }

    /// The broadened groups (indices into the target's `groups`) the issue is about.
    pub fn groups(&self) -> &[usize] {
        match self {
            Self::TooManyAffixes { groups, .. }
            | Self::GroupTooFew { groups, .. }
            | Self::GroupCount { groups, .. }
            | Self::TooManyGroups { groups, .. }
            | Self::GroupsShortage { groups, .. } => groups,
            _ => &[],
        }
    }

    /// The groups to leave out to fix this issue.
    pub fn drop_groups(&self) -> &[usize] {
        match self {
            Self::TooManyAffixes { drop_groups, .. }
            | Self::GroupTooFew { drop_groups, .. }
            | Self::GroupCount { drop_groups, .. }
            | Self::TooManyGroups { drop_groups, .. }
            | Self::GroupsShortage { drop_groups, .. } => drop_groups,
            _ => &[],
        }
    }

    /// The issue in English.
    pub fn english(&self) -> String {
        match self {
            Self::TooManyAffixes {
                side, have, max, ..
            } => match side {
                IssueSide::Total => format!("{have} affixes but a rare holds {max}"),
                IssueSide::Prefix => format!("{have} prefixes but a rare holds {max}"),
                IssueSide::Suffix => format!("{have} suffixes but a rare holds {max}"),
            },
            Self::GroupTooFew {
                count, available, ..
            } => format!(
                "a group wants {count} mods but only {available} of its mods can roll together"
            ),
            Self::GroupCount { count, max, .. } => {
                format!("a group wants {count} mods: it must be from 1 to {max}")
            }
            Self::TooManyGroups { have, max, .. } => {
                format!("{have} broadened groups but at most {max} are planned")
            }
            Self::GroupsShortage { slots, mods, .. } => format!(
                "the target needs {slots} different mods but only {mods} can fill its slots"
            ),
            Self::SameGroup { a, b, .. } => format!("{a} and {b} share a mod group"),
            Self::NotInPool { template, base, .. } => format!("{template} can't roll on {base}"),
            Self::LevelTooLow {
                template,
                level,
                needs,
                ..
            } => format!("{template} needs item level {needs} (the item is {level})"),
            Self::TierUnreachable { template, best, .. } => {
                format!("{template} never rolls that tier here: the best is T{best}")
            }
            Self::NoDesecration { template, .. } => {
                format!("no supported method adds desecrated {template}")
            }
        }
    }

    /// Several issues in English, joined.
    pub fn english_all(issues: &[CraftIssue]) -> String {
        issues
            .iter()
            .map(CraftIssue::english)
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Why no plan came out.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CraftError {
    #[error("no crafting data for this base or item class")]
    UnknownBase,
    #[error("no crafting data for this league")]
    NoData,
    #[error("the target can't be reached with the supported methods")]
    Unreachable,
    /// The target can't be crafted, and why, row by row (`stats` of every issue are indices
    /// into the target's stats).
    #[error("the target can't be reached: {}", CraftIssue::english_all(.0))]
    Infeasible(Vec<CraftIssue>),
    #[error("not supported yet: {0}")]
    Unsupported(String),
    /// The item class can't be crafted with currency at all (`uncraftable_class`): the class
    /// label as the game shows it (`Relics`).
    #[error("{0} can't be crafted with currency")]
    NotCraftable(String),
}

/// The label of an item class that currency can't craft (Sanctum relics: their modifiers
/// come from the Sanctum and no orb changes them), else `None`. Matches the `Item Class:`
/// line of the item text, singular or plural.
pub fn uncraftable_class(item_class: &str) -> Option<&'static str> {
    match item_class.trim().to_ascii_lowercase().as_str() {
        "relic" | "relics" => Some("Relics"),
        _ => None,
    }
}

/// The crafting engine as other features use it. Pure and synchronous: callers pass the
/// rates (live poe2scout prices) and run it off the UI thread if it is slow.
pub trait CraftPlanner: Send + Sync {
    /// The best plan for `target` with the methods the engine supports. `base_price` is
    /// the price of the starting base in the base unit, when the caller knows it (e.g. a
    /// checked base); `None` lets the engine look it up, and lists the base in
    /// [`CraftPlanSummary::unpriced`] when it can't.
    fn plan(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
    ) -> Result<CraftPlanSummary, CraftError>;

    /// Every plan worth comparing for `target`, cheapest first, with the request's budget,
    /// currencies and limits. The default wraps [`CraftPlanner::plan`] (one plan).
    fn plans(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
        request: &CraftRequest,
    ) -> Result<CraftPlans, CraftError> {
        let _ = request;
        let plan = self.plan(target, rates, base_price)?;
        Ok(CraftPlans {
            target: plan.target.clone(),
            base_unit: plan.base_unit.clone(),
            data_version: plan.data_version.clone(),
            weights: plan.weights,
            skipped: Vec::new(),
            unmatched: Vec::new(),
            timed_out: false,
            options: vec![CraftPlanOption {
                note_texts: Vec::new(),
                id: plan.method.clone(),
                policy: false,
                chance_within_budget: None,
                risk: CraftRisk::Unknown,
                notes: Vec::new(),
                plan,
            }],
        })
    }
}

/// A shared planner is a planner (the shell keeps one `Arc` and hands it to the Craft view,
/// the agent and the upgrades optimizer, e.g. `upgrades::PlannerOptions`).
impl<T: CraftPlanner + ?Sized> CraftPlanner for Arc<T> {
    fn plan(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
    ) -> Result<CraftPlanSummary, CraftError> {
        (**self).plan(target, rates, base_price)
    }

    fn plans(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
        request: &CraftRequest,
    ) -> Result<CraftPlans, CraftError> {
        (**self).plans(target, rates, base_price, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{StatKind, StatOrigin};

    fn stat(kind: StatKind, min: f64, max_tier: Option<u32>) -> StatTarget {
        StatTarget {
            template: "+# to maximum Life".into(),
            min: Some(min),
            values: vec![min],
            max_tier,
            kind,
            origin: StatOrigin::Rolled,
            weight: 1.0,
            hybrid: None,
        }
    }

    #[test]
    fn craft_target_keeps_rolled_lines_and_prefers_tiers() {
        let mut slot = target(false);
        slot.stats = vec![
            stat(StatKind::Implicit, 10.0, None),
            stat(StatKind::Prefix, 85.0, Some(3)),
            stat(StatKind::Explicit, 40.0, None),
        ];
        let craft = CraftTarget::from_slot(&slot).unwrap();
        assert_eq!(craft.stats.len(), 2);
        assert_eq!(craft.stats[0].min, None);
        assert_eq!(craft.stats[0].max_tier, Some(3));
        assert_eq!(craft.stats[1].min, Some(40.0));
    }

    fn target(unique: bool) -> SlotTarget {
        SlotTarget {
            slots: vec!["Ring 1".into()],
            name: "Ring".into(),
            item_class: Some("Rings".into()),
            base_type: Some("Gold Ring".into()),
            rarity: Some(if unique { "unique" } else { "rare" }.into()),
            unique_name: unique.then(|| "Some Unique".to_string()),
            stats: Vec::new(),
            item_level: None,
            corrupted: false,
            effects: Vec::new(),
        }
    }

    #[test]
    fn checked_item_becomes_a_target_at_its_item_level() {
        let item = item_parser::parse(
            "Item Class: Rings\nRarity: Rare\nGrim Loop\nGold Ring\n--------\nItem Level: 79\n--------\n+30% to Fire Resistance\n",
        )
        .unwrap();
        let craft = CraftTarget::from_item(&item).unwrap();
        assert_eq!(craft.min_item_level, Some(79));
        assert_eq!(craft.base_type.as_deref(), Some("Gold Ring"));
        assert_eq!(craft.slot, None);
        assert_eq!(craft.stats.len(), 1);
    }

    #[test]
    fn unique_checked_item_is_not_crafted() {
        let item = item_parser::parse(
            "Item Class: Rings\nRarity: Unique\nSome Unique\nGold Ring\n--------\nItem Level: 79\n--------\n+30% to Fire Resistance\n",
        )
        .unwrap();
        assert!(CraftTarget::from_item(&item).is_none());
    }

    #[test]
    fn uniques_are_not_crafted() {
        assert!(CraftTarget::from_slot(&target(true)).is_none());
        let craft = CraftTarget::from_slot(&target(false)).unwrap();
        assert_eq!(craft.slot.as_deref(), Some("Ring 1"));
        assert_eq!(craft.base_type.as_deref(), Some("Gold Ring"));
    }

    #[test]
    fn crossbow_keeps_origins_and_item_level_and_drops_runes_and_implicits() {
        let text = include_str!(
            "../../item_parser/tests/fixtures/rare_crossbow_fractured_corrupted_simple.txt"
        );
        let item = item_parser::parse(text).unwrap();
        let craft = CraftTarget::from_item(&item).unwrap();
        assert_eq!(craft.min_item_level, Some(86));
        let origin = |t: &str| {
            craft
                .stats
                .iter()
                .find(|s| s.template == t)
                .map(|s| s.origin)
        };
        assert_eq!(
            origin("#% increased Elemental Damage with Attacks"),
            Some(StatOrigin::Fractured)
        );
        assert_eq!(
            origin("Adds # to # Lightning Damage"),
            Some(StatOrigin::Desecrated)
        );
        assert_eq!(
            origin("Adds # to # Physical Damage"),
            Some(StatOrigin::Rolled)
        );
        // The line marked crafted stays (the planner finds its essence); the runes and the
        // implicit are not targets.
        assert_eq!(
            origin("#% chance to gain Onslaught on Killing Hits with this Weapon"),
            Some(StatOrigin::Crafted)
        );
        assert_eq!(craft.stats.len(), 6);
        assert!(craft.stats.iter().all(|s| s.kind.is_craftable()));
        let lightning = craft
            .stats
            .iter()
            .find(|s| s.template == "Adds # to # Lightning Damage")
            .unwrap();
        assert_eq!(lightning.values, [9.0, 313.0]);
        let notes = craft.notes.join(" ");
        assert!(notes.contains("socket the runes"), "{notes}");
        assert!(notes.contains("corrupted"), "{notes}");
    }
}

#[cfg(test)]
mod uncraftable_tests {
    use super::*;

    #[test]
    fn relics_are_not_craftable_with_currency() {
        assert_eq!(uncraftable_class("Relics"), Some("Relics"));
        assert_eq!(uncraftable_class(" relic "), Some("Relics"));
        assert_eq!(uncraftable_class("Life Flasks"), None);
        assert_eq!(
            CraftError::NotCraftable("Relics".into()).to_string(),
            "Relics can't be crafted with currency"
        );
    }
}
