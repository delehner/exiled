//! The engine as the rest of the app sees it (ADR 0009): `domain::CraftPlanner`.
//!
//! - A `domain::CraftTarget` (from a build slot or a checked item) becomes the engine's
//!   [`Target`]: the base by name, each stat line by its template against the mod texts of
//!   the data (numbers as `#`, sign ignored; the same matching as [`Engine::from_parsed`]),
//!   `max_tier` as the requirement when there is one, else `min` as the lowest roll.
//! - The optimizer ([`Engine::optimize`]) ranks every strategy the data allows (and the MDP
//!   policy); each [`Ranked`] becomes a `domain::CraftPlanSummary` in the base unit of
//!   `domain::Rates`.
//! - Nothing here reads files or the network: the shell loads the league and passes the
//!   poe2scout rates.

use std::sync::atomic::Ordering;
use std::time::Duration;

use ::domain::{
    BuildProfile, CraftError, CraftPlanOption, CraftPlanSummary, CraftPlanner, CraftPlans,
    CraftRequest, CraftRisk, CraftSkipped, CraftTarget, Figures, Rates, StatKind, StatTarget,
    ToolError, ToolOutput, WeightsOrigin as DomainWeights,
};

use crate::data::{Affix, ModDef, ModKind};
use crate::engine::{Engine, Error};
use crate::evaluate::Prices;
use crate::from_parsed::normalize;
use crate::loader::League;
use crate::strategies::{OptimizeRequest, Optimized, Ranked, Risk, Tiers, meets, rollable};
use crate::target::{Requirement, Target};
use crate::weights::WeightsOrigin;

/// Plans compared by default.
const DEFAULT_TOP: usize = 5;
/// Wall-clock budget of one search by default: long enough for the exact walk and the
/// policy on real pools, short enough to keep the Craft view responsive.
const DEFAULT_TIME_BUDGET: Duration = Duration::from_secs(8);
/// Item level used when nothing narrows it (the highest a drop has in 1.0 endgame maps).
const MAX_ITEM_LEVEL: u32 = 82;

/// The crafting engine behind `domain::CraftPlanner`, with the label of its data.
#[derive(Debug, Clone)]
pub struct EnginePlanner {
    engine: Engine,
    data_version: String,
}

/// A `domain::CraftTarget` mapped onto the data.
#[derive(Debug, Clone, PartialEq)]
pub struct MappedTarget {
    pub target: Target,
    /// Base name (what a base price is looked up by).
    pub base_name: String,
    pub item_level: u32,
    /// Stat templates no mod of the data has (left out).
    pub unmatched: Vec<String>,
}

/// `domain::Rates` as the engine's [`Prices`]: currencies by poe2scout name, in the base
/// unit (the base unit itself is 1).
pub struct RatesPrices<'a>(pub &'a dyn Rates);

impl Prices for RatesPrices<'_> {
    fn price(&self, item: &str) -> Option<f64> {
        if item == self.0.base_unit() {
            return Some(1.0);
        }
        self.0.value_of(item).filter(|v| v.is_finite() && *v >= 0.0)
    }
}

impl EnginePlanner {
    pub fn new(engine: Engine, data_version: impl Into<String>) -> Self {
        Self {
            engine,
            data_version: data_version.into(),
        }
    }

    /// The engine for a loaded league folder; the label names the league, the game version
    /// and the extraction date (shown next to every estimate).
    pub fn from_league(league: &League) -> Result<Self, Error> {
        let engine = Engine::new(league.dataset.clone())?;
        let m = &league.manifest;
        Ok(Self::new(
            engine,
            format!(
                "{} (game {}, extracted {})",
                m.league, m.game_version, m.extracted
            ),
        ))
    }

    /// The same planner with other mod weights (`Engine::with_weights`); the plans'
    /// `WeightsOrigin` follows them.
    pub fn with_weights(mut self, weights: std::sync::Arc<dyn crate::WeightSource>) -> Self {
        self.engine = self.engine.with_weights(weights);
        self
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn data_version(&self) -> &str {
        &self.data_version
    }

    /// The league the data is for.
    pub fn league(&self) -> &str {
        &self.engine.data().league
    }

    /// Maps `target` onto the data: base by name, stats by template.
    pub fn map_target(&self, target: &CraftTarget) -> Result<MappedTarget, CraftError> {
        let data = self.engine.data();
        let base_name = target.base_type.as_deref().ok_or(CraftError::UnknownBase)?;
        let base = data
            .bases
            .iter()
            .find(|b| b.name == base_name)
            .ok_or(CraftError::UnknownBase)?;
        let tags = self.engine.base_tags(&base.id).map_err(to_craft_error)?;
        // Tiers are re-ranked per base, as the optimizer compares them.
        let tiers = self.engine.base_tiers(&base.id).map_err(to_craft_error)?;

        let mut requirements: Vec<Requirement> = Vec::new();
        let mut unmatched = Vec::new();
        for stat in &target.stats {
            match self.requirement(tags, &tiers, stat)? {
                Some(r) => {
                    // Two lines of one hybrid mod are one requirement.
                    if !requirements.iter().any(|x| x.group == r.group) {
                        requirements.push(r);
                    }
                }
                None => unmatched.push(stat.template.clone()),
            }
        }
        if requirements.is_empty() {
            return Err(CraftError::Unsupported(if target.stats.is_empty() {
                "pick at least one stat to craft for".into()
            } else {
                "none of the target's stats is in the crafting data".into()
            }));
        }

        let item_level = match target.min_item_level {
            Some(level) => level.clamp(1, 100),
            None => requirements
                .iter()
                .map(|r| {
                    data.mods
                        .iter()
                        .filter(|d| {
                            meets(&tiers, d, r) && rollable(d, tags, u32::MAX, ModKind::Regular)
                        })
                        .map(|d| d.level)
                        .min()
                        .unwrap_or(MAX_ITEM_LEVEL)
                })
                .max()
                .unwrap_or(1)
                .clamp(1, MAX_ITEM_LEVEL),
        };
        Ok(MappedTarget {
            target: Target {
                base: base.id.clone(),
                requirements,
            },
            base_name: base.name.clone(),
            item_level,
            unmatched,
        })
    }

    /// The requirement for one stat line, `None` when the data has no mod with that text,
    /// [`CraftError::Unreachable`] when it has one but the base can't roll it.
    fn requirement(
        &self,
        tags: &[String],
        tiers: &Tiers,
        stat: &StatTarget,
    ) -> Result<Option<Requirement>, CraftError> {
        let want = normalize(&stat.template);
        let side = match stat.kind {
            StatKind::Prefix => Some(Affix::Prefix),
            StatKind::Suffix => Some(Affix::Suffix),
            _ => None,
        };
        // (mod, line index of the matching text)
        let matches: Vec<(&ModDef, usize)> = self
            .engine
            .data()
            .mods
            .iter()
            .filter(|d| d.kind == ModKind::Regular && side.is_none_or(|a| d.affix == a))
            .filter_map(|d| {
                d.text
                    .split('\n')
                    .position(|line| normalize(line) == want)
                    .map(|i| (d, i))
            })
            .collect();
        if matches.is_empty() {
            return Ok(None);
        }
        let on_base: Vec<&(&ModDef, usize)> = matches
            .iter()
            .filter(|(d, _)| rollable(d, tags, u32::MAX, ModKind::Regular))
            .collect();
        // Prefer plain mods (one line) over hybrids, then the group with most tiers, then by
        // name for a stable choice.
        let Some((def, line)) = on_base.iter().copied().min_by(|a, b| {
            let lines = |d: &ModDef| d.text.split('\n').count();
            let tiers = |d: &ModDef| {
                on_base
                    .iter()
                    .filter(|(x, _)| x.groups.first() == d.groups.first())
                    .count()
            };
            lines(a.0)
                .cmp(&lines(b.0))
                .then(tiers(b.0).cmp(&tiers(a.0)))
                .then(a.0.groups.first().cmp(&b.0.groups.first()))
        }) else {
            return Err(CraftError::Unreachable);
        };
        let Some(group) = def.groups.first() else {
            return Ok(None);
        };
        let stat_id = (*line > 0)
            .then(|| def.stats.get(*line).map(|s| s.id.clone()))
            .flatten();
        let min_value = match (stat.max_tier, stat.min) {
            (None, Some(v)) if v.is_finite() => Some(v.ceil() as i32),
            _ => None,
        };
        let requirement = Requirement {
            group: group.clone(),
            max_tier: stat.max_tier,
            stat: stat_id,
            min_value,
            label: Some(label(stat)),
        };
        // A minimum above every roll of the group on this base can't be met.
        let reachable = on_base.iter().any(|(d, _)| meets(tiers, d, &requirement));
        if !reachable {
            return Err(CraftError::Unreachable);
        }
        Ok(Some(requirement))
    }

    /// The optimizer's ranking for a mapped target.
    fn optimize(
        &self,
        mapped: &MappedTarget,
        rates: &dyn Rates,
        base_price: f64,
        request: &CraftRequest,
    ) -> Result<Optimized, CraftError> {
        let mut opt = OptimizeRequest::new(mapped.target.clone(), mapped.item_level, base_price);
        opt.budget = request.budget.filter(|b| b.is_finite() && *b > 0.0);
        if !request.currencies.is_empty() {
            opt.available = Some(request.currencies.clone());
        }
        opt.top = if request.top == 0 {
            DEFAULT_TOP
        } else {
            request.top.min(20)
        };
        opt.time_budget = Some(
            request
                .time_budget_ms
                .map(Duration::from_millis)
                .unwrap_or(DEFAULT_TIME_BUDGET)
                .min(Duration::from_secs(60)),
        );
        opt.sim.cancel = request.cancel.clone();
        self.engine
            .optimize(&opt, &RatesPrices(rates))
            .map_err(to_craft_error)
    }
}

impl CraftPlanner for EnginePlanner {
    fn plan(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
    ) -> Result<CraftPlanSummary, CraftError> {
        let plans = self.plans(target, rates, base_price, &CraftRequest::default())?;
        plans
            .options
            .into_iter()
            .next()
            .map(|o| o.plan)
            .ok_or(CraftError::Unreachable)
    }

    fn plans(
        &self,
        target: &CraftTarget,
        rates: &dyn Rates,
        base_price: Option<f64>,
        request: &CraftRequest,
    ) -> Result<CraftPlans, CraftError> {
        let mapped = self.map_target(target)?;
        let mut unpriced = Vec::new();
        let base_price = match base_price.filter(|p| p.is_finite() && *p >= 0.0) {
            Some(p) => p,
            None => match RatesPrices(rates).price(&mapped.base_name) {
                Some(p) => p,
                None => {
                    unpriced.push(mapped.base_name.clone());
                    0.0
                }
            },
        };
        let optimized = self.optimize(&mapped, rates, base_price, request)?;
        let cancelled = request
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed));
        let planned = CraftTarget {
            min_item_level: Some(mapped.item_level),
            ..target.clone()
        };
        let weights = weights_origin(self.engine.weights_origin());
        let options = optimized
            .ranked
            .iter()
            .map(|r| CraftPlanOption {
                id: r.id.clone(),
                policy: r.policy,
                chance_within_budget: r.p_within_budget,
                risk: risk(r.risk),
                notes: r.notes.clone(),
                plan: self.summary(&planned, r, rates, &unpriced, weights),
            })
            .collect();
        Ok(CraftPlans {
            target: planned,
            base_unit: rates.base_unit().to_string(),
            options,
            skipped: optimized
                .skipped
                .into_iter()
                .map(|s| CraftSkipped {
                    id: s.id,
                    reason: s.reason,
                })
                .collect(),
            unmatched: mapped.unmatched,
            timed_out: optimized.timed_out || cancelled,
            data_version: self.data_version.clone(),
            weights,
        })
    }
}

impl EnginePlanner {
    fn summary(
        &self,
        target: &CraftTarget,
        r: &Ranked,
        rates: &dyn Rates,
        unpriced: &[String],
        weights: DomainWeights,
    ) -> CraftPlanSummary {
        let finite = |v: Option<f64>| v.filter(|x| x.is_finite());
        let p_hit = finite(r.p_hit).filter(|p| *p > 0.0 && *p <= 1.0);
        CraftPlanSummary {
            target: target.clone(),
            method: r.name.clone(),
            base_unit: rates.base_unit().to_string(),
            expected_cost: finite(r.expected_cost),
            cost_std_dev: finite(r.cost_std_dev),
            p10: None,
            p50: finite(r.p50_cost),
            p90: finite(r.p90_cost),
            success_chance: p_hit,
            expected_attempts: p_hit.map(|p| 1.0 / p),
            figures: if r.exact {
                Figures::Exact
            } else {
                Figures::Simulated
            },
            steps: r
                .guide
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect(),
            unpriced: unpriced.to_vec(),
            data_version: self.data_version.clone(),
            weights,
        }
    }
}

/// The agent's `craft_plan` tool (`domain::tools`): the best plan for a build slot, the
/// same planner and numbers as the Craft view with its default request. Local apart from
/// the poe2scout rates the caller passes; never a trade search.
pub fn craft_plan_tool(
    planner: &dyn CraftPlanner,
    profile: Option<&BuildProfile>,
    slot: &str,
    rates: &dyn Rates,
) -> Result<ToolOutput, ToolError> {
    let profile = profile.ok_or(ToolError::NoBuild)?;
    let target = profile.slot(slot).ok_or_else(|| ToolError::UnknownSlot {
        slot: slot.to_string(),
    })?;
    let craft = CraftTarget::from_slot(target).ok_or_else(|| ToolError::Failed {
        message: format!("{slot} holds a unique: it is bought, never crafted"),
    })?;
    planner
        .plan(&craft, rates, None)
        .map(|plan| ToolOutput::CraftPlan(Box::new(plan)))
        .map_err(|e| ToolError::Failed {
            message: format!("no craft plan for {slot}: {e}"),
        })
}

fn label(stat: &StatTarget) -> String {
    match (stat.max_tier, stat.min) {
        (Some(t), _) => format!("{} (tier {t} or better)", stat.template),
        (None, Some(v)) => format!("{} (at least {v})", stat.template),
        (None, None) => stat.template.clone(),
    }
}

fn risk(r: Risk) -> CraftRisk {
    match r {
        Risk::Low => CraftRisk::Low,
        Risk::Medium => CraftRisk::Medium,
        Risk::High => CraftRisk::High,
        Risk::Unknown => CraftRisk::Unknown,
    }
}

fn weights_origin(w: WeightsOrigin) -> DomainWeights {
    match w {
        WeightsOrigin::Uniform => DomainWeights::Uniform,
        WeightsOrigin::Data => DomainWeights::Data,
        WeightsOrigin::Local => DomainWeights::Local,
        WeightsOrigin::Server => DomainWeights::Server,
    }
}

fn to_craft_error(e: Error) -> CraftError {
    match e {
        Error::Unknown { kind: "base", .. } => CraftError::UnknownBase,
        Error::InvalidData(_) => CraftError::NoData,
        Error::TooLarge => CraftError::Unsupported("too many item states to plan".into()),
        other => CraftError::Unsupported(other.to_string()),
    }
}
