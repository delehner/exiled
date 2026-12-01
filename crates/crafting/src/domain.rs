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

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::time::Duration;

use ::domain::{
    BuildProfile, CraftError, CraftGroup, CraftPlanOption, CraftPlanSummary, CraftPlanner,
    CraftPlans, CraftRequest, CraftRisk, CraftSkipped, CraftTarget, Figures, Rates, StatKind,
    StatOrigin, StatTarget, ToolError, ToolOutput, WeightsOrigin as DomainWeights,
};

use crate::data::{Affix, Effect, ModDef, ModKind};
use crate::engine::{Engine, Error};
use crate::evaluate::Prices;
use crate::from_parsed::normalize;
use crate::loader::League;
use crate::strategies::{OptimizeRequest, Optimized, Ranked, Risk, Tiers, meets, rollable};
use crate::target::{Alternative, Requirement, Target};
use crate::weights::WeightsOrigin;

/// How an unpriced fractured base is listed in `unpriced`.
const FRACTURED_BASE: &str = "fractured base (priced as a plain base)";

fn opt_fractured_unpriced(request: &CraftRequest) -> bool {
    !request
        .fractured_base_price
        .is_some_and(|p| p.is_finite() && p >= 0.0)
}

/// Plans compared by default.
const DEFAULT_TOP: usize = 5;
/// Wall-clock budget of one search by default: long enough for the exact walk and the
/// policy on real pools, short enough to keep the Craft view responsive.
const DEFAULT_TIME_BUDGET: Duration = Duration::from_secs(20);
/// Item level used when nothing narrows it (the highest a drop has in 1.0 endgame maps).
const MAX_ITEM_LEVEL: u32 = 82;
/// Most mods one broadened group may ask for (an item has six affixes).
const MAX_GROUP_COUNT: u32 = 6;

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
    /// The target's stats as planned: a rolled value replaced by the tier it maps to.
    pub stats: Vec<StatTarget>,
    /// Requirements (indices into `target.requirements`) the source item has fractured: the
    /// plans may start from a base that has them fractured.
    pub fractured: Vec<usize>,
    /// Requirements the source item got from desecration: the plans desecrate for them.
    pub desecrated: Vec<usize>,
    /// What the mapping decided that the player should know (a line marked crafted).
    pub notes: Vec<String>,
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

    /// Maps `target` onto the data: base by name, stats by template, each rolled value to
    /// the tier it falls in (`tier_tolerance` tiers below it accepted), the item level of
    /// the target (else the lowest that rolls every wanted tier).
    pub fn map_target(
        &self,
        target: &CraftTarget,
        tier_tolerance: u32,
    ) -> Result<MappedTarget, CraftError> {
        let data = self.engine.data();
        if target.groups.len() > crate::custom::MAX_STATS
            || target
                .groups
                .iter()
                .any(|g| g.members.len() > crate::custom::MAX_MEMBERS)
        {
            return Err(CraftError::Unsupported(
                "the target has too many broadened groups".into(),
            ));
        }
        let base_name = target.base_type.as_deref().ok_or(CraftError::UnknownBase)?;
        let base = data
            .bases
            .iter()
            .find(|b| b.name == base_name)
            .ok_or(CraftError::UnknownBase)?;
        let tags = self.engine.base_tags(&base.id).map_err(to_craft_error)?;
        // Tiers are re-ranked per base, as the optimizer compares them.
        let tiers = self.engine.base_tiers(&base.id).map_err(to_craft_error)?;
        let item_level = target.min_item_level.map(|l| l.clamp(1, 100));

        let mut requirements: Vec<Requirement> = Vec::new();
        let mut unmatched = Vec::new();
        let mut stats = Vec::new();
        let mut fractured = Vec::new();
        let mut desecrated = Vec::new();
        let mut notes = Vec::new();
        for stat in &target.stats {
            // An essence-only mod: no tier, no value (the essence gives its one mod).
            let mut from_essence = false;
            let found = if stat.origin == StatOrigin::Crafted {
                // Marked crafted on the source (PoB marks essence mods so): the mod it is
                // when it rolls, else the essence that gives it, else left out.
                match self.requirement(tags, &tiers, stat, item_level, tier_tolerance) {
                    Ok(Some(found)) => {
                        notes.push(format!(
                            "\"{}\" is marked crafted on the source item: planned as the mod it is (rolled or from an essence).",
                            stat.template
                        ));
                        Some(found)
                    }
                    Ok(None) | Err(CraftError::Unreachable) => {
                        match self.essence_requirement(tags, stat) {
                            Some((r, names)) => {
                                notes.push(format!(
                                    "\"{}\" is marked crafted on the source item: only {names} gives it, so the plans use that essence.",
                                    stat.template
                                ));
                                from_essence = true;
                                Some((r, None))
                            }
                            None => {
                                notes.push(format!(
                                    "Crafted mod left out: {} (no essence in the crafting data gives it).",
                                    stat.template
                                ));
                                continue;
                            }
                        }
                    }
                    Err(e) => return Err(e),
                }
            } else {
                self.requirement(tags, &tiers, stat, item_level, tier_tolerance)?
            };
            match found {
                Some((r, tier)) => {
                    // Two lines of one hybrid mod are one requirement.
                    let index = match requirements.iter().position(|x| x.group == r.group) {
                        Some(i) => i,
                        None => {
                            requirements.push(r);
                            requirements.len() - 1
                        }
                    };
                    match stat.origin {
                        StatOrigin::Fractured if !fractured.contains(&index) => {
                            fractured.push(index)
                        }
                        StatOrigin::Desecrated if !desecrated.contains(&index) => {
                            desecrated.push(index)
                        }
                        _ => {}
                    }
                    stats.push(StatTarget {
                        max_tier: if from_essence {
                            None
                        } else {
                            tier.or(stat.max_tier)
                        },
                        min: if from_essence || tier.is_some() || stat.max_tier.is_some() {
                            None
                        } else {
                            stat.min
                        },
                        ..stat.clone()
                    });
                }
                None => {
                    unmatched.push(stat.template.clone());
                    stats.push(stat.clone());
                }
            }
        }
        for group in &target.groups {
            let slots = self.group_slots(
                tags,
                &tiers,
                group,
                item_level,
                tier_tolerance,
                &mut unmatched,
            )?;
            if let Some(slots) = slots {
                requirements.extend(slots);
            }
        }
        if requirements.is_empty() {
            return Err(CraftError::Unsupported(
                if target.stats.is_empty() && target.groups.is_empty() {
                    "pick at least one stat to craft for".into()
                } else {
                    "none of the target's stats is in the crafting data".into()
                },
            ));
        }

        let item_level = match item_level {
            Some(level) => level,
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
                        // An essence-only mod: its own level.
                        .or_else(|| {
                            data.mods
                                .iter()
                                .filter(|d| meets(&tiers, d, r))
                                .map(|d| d.level)
                                .min()
                        })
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
            stats,
            fractured,
            desecrated,
            notes,
        })
    }

    /// The `count` identical slots of a broadened group: each filled by any member that can
    /// roll on the base. `None` when no member is in the data (listed in `unmatched`).
    fn group_slots(
        &self,
        tags: &[String],
        tiers: &Tiers,
        group: &CraftGroup,
        item_level: Option<u32>,
        tolerance: u32,
        unmatched: &mut Vec<String>,
    ) -> Result<Option<Vec<Requirement>>, CraftError> {
        let mut alts: Vec<Alternative> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for member in &group.members {
            match self.requirement(tags, tiers, member, item_level, tolerance) {
                Ok(Some((r, _))) => {
                    names.push(member.template.clone());
                    for a in r.alternatives() {
                        if !alts.iter().any(|x| x.group == a.group) {
                            alts.push(a);
                        }
                    }
                }
                Ok(None) => unmatched.push(member.template.clone()),
                // A member the base can't roll just isn't an option.
                Err(CraftError::Unreachable) => {}
                Err(e) => return Err(e),
            }
        }
        if alts.is_empty() {
            if group.members.is_empty() {
                return Ok(None);
            }
            return Err(CraftError::Unreachable);
        }
        let count = group.count.clamp(1, MAX_GROUP_COUNT) as usize;
        if count > alts.len() {
            return Err(CraftError::Unsupported(format!(
                "a group wants {count} mods but only {} of its members can roll together",
                alts.len()
            )));
        }
        let label = group
            .label
            .clone()
            .unwrap_or_else(|| match names.as_slice() {
                [one] => one.clone(),
                [a, b] => format!("{a} / {b}"),
                [a, b, rest @ ..] => format!("{a} / {b} / +{}", rest.len()),
                [] => String::new(),
            });
        let slot = Requirement::any_of(alts, Some(label)).ok_or(CraftError::Unreachable)?;
        Ok(Some(vec![slot; count]))
    }

    /// The requirement for one stat line and the tier its rolled values were mapped to
    /// (`None` when the stat has its own tier or no value). `Ok(None)` when the data has no
    /// mod with that text, [`CraftError::Unreachable`] when it has one but the base can't
    /// roll it. A desecrated line also matches the desecrated mods (desecration reveals
    /// those as well as regular ones).
    fn requirement(
        &self,
        tags: &[String],
        tiers: &Tiers,
        stat: &StatTarget,
        item_level: Option<u32>,
        tolerance: u32,
    ) -> Result<Option<(Requirement, Option<u32>)>, CraftError> {
        let want = normalize(&stat.template);
        let side = match stat.kind {
            StatKind::Prefix => Some(Affix::Prefix),
            StatKind::Suffix => Some(Affix::Suffix),
            _ => None,
        };
        let kinds: &[ModKind] = if stat.origin == StatOrigin::Desecrated {
            &[ModKind::Regular, ModKind::Desecrated]
        } else {
            &[ModKind::Regular]
        };
        let on_base_kind =
            |d: &ModDef, level: u32| kinds.iter().any(|&k| rollable(d, tags, level, k));
        // (mod, line index of the matching text)
        let matches: Vec<(&ModDef, usize)> = self
            .engine
            .data()
            .mods
            .iter()
            .filter(|d| kinds.contains(&d.kind) && side.is_none_or(|a| d.affix == a))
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
            .filter(|(d, _)| on_base_kind(d, u32::MAX))
            .collect();
        // Prefer plain mods (one line) over hybrids, then regular over desecrated, then the
        // group with most tiers, then by name for a stable choice.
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
                .then(a.0.kind.cmp(&b.0.kind))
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
        let values: Vec<f64> = if stat.values.is_empty() {
            stat.min.into_iter().collect()
        } else {
            stat.values.clone()
        };
        // A tier from the item text wins; else the tier the rolled values fall in. Never an
        // exact value: any roll of the tier serves, and exact rolls look impossible.
        let rolled = match stat.max_tier {
            Some(_) => None,
            None if values.iter().all(|v| v.is_finite()) && !values.is_empty() => {
                let same_line: Vec<&ModDef> = on_base
                    .iter()
                    .filter(|(d, l)| d.groups.first() == Some(group) && l == line)
                    .map(|(d, _)| *d)
                    .collect();
                // The tiers of the target's item level, else every tier of the base (an
                // item level below the roll still maps to a tier, never an exact value).
                let at_level: Vec<&ModDef> = same_line
                    .iter()
                    .copied()
                    .filter(|d| item_level.is_none_or(|lvl| on_base_kind(d, lvl)))
                    .collect();
                let pool = if at_level.is_empty() {
                    &same_line
                } else {
                    &at_level
                };
                tier_of_roll(tiers, pool, *line, &values, tolerance)
            }
            None => None,
        };
        let min_value = match (stat.max_tier, rolled, stat.min) {
            (None, None, Some(v)) if v.is_finite() => Some(v.ceil() as i32),
            _ => None,
        };
        let max_tier = stat.max_tier.or(rolled);
        let requirement = Requirement {
            group: group.clone(),
            max_tier,
            stat: stat_id,
            min_value,
            label: Some(label(stat, max_tier, min_value)),
            or: Vec::new(),
        };
        // A minimum above every roll of the group on this base can't be met.
        let reachable = on_base.iter().any(|(d, _)| meets(tiers, d, &requirement));
        if !reachable {
            return Err(CraftError::Unreachable);
        }
        Ok(Some((requirement, rolled)))
    }

    /// A requirement for a mod only an essence gives (it never rolls): the mod whose text is
    /// `stat`'s among the guaranteed mods of the essences that apply to the base (each
    /// essence gives the first entry the base's tags match). With the essences' names.
    fn essence_requirement(
        &self,
        tags: &[String],
        stat: &StatTarget,
    ) -> Option<(Requirement, String)> {
        let data = self.engine.data();
        let want = normalize(&stat.template);
        let side = match stat.kind {
            StatKind::Prefix => Some(Affix::Prefix),
            StatKind::Suffix => Some(Affix::Suffix),
            _ => None,
        };
        let mut found: Option<(&ModDef, usize)> = None;
        let mut names: Vec<&str> = Vec::new();
        for m in &data.methods {
            for e in &m.effects {
                let Effect::AddGuaranteed { mods } = e else {
                    continue;
                };
                let Some(g) = mods
                    .iter()
                    .find(|g| g.tags.iter().all(|t| tags.contains(t)))
                else {
                    continue;
                };
                let Some((def, line)) = data
                    .mods
                    .iter()
                    .filter(|d| d.id == g.mod_id && side.is_none_or(|a| d.affix == a))
                    .find_map(|d| {
                        d.text
                            .split('\n')
                            .position(|l| normalize(l) == want)
                            .map(|i| (d, i))
                    })
                else {
                    continue;
                };
                if found.is_none_or(|(f, _)| f.groups.first() == def.groups.first()) {
                    found.get_or_insert((def, line));
                    if !names.contains(&m.name.as_str()) {
                        names.push(&m.name);
                    }
                }
            }
        }
        let (def, line) = found?;
        let group = def.groups.first()?;
        let names = names.join(" or ");
        Some((
            Requirement {
                group: group.clone(),
                max_tier: None,
                stat: (line > 0)
                    .then(|| def.stats.get(line).map(|s| s.id.clone()))
                    .flatten(),
                min_value: None,
                label: Some(format!("{} (from {names})", stat.template)),
                or: Vec::new(),
            },
            names,
        ))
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
        opt.fractured = mapped.fractured.clone();
        opt.desecrated = mapped.desecrated.clone();
        opt.fractured_base_price = request
            .fractured_base_price
            .filter(|p| p.is_finite() && *p >= 0.0);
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
        let mapped = self.map_target(target, request.tier_tolerance)?;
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
        let mut notes = target.notes.clone();
        notes.extend(mapped.notes.iter().cloned());
        let planned = CraftTarget {
            min_item_level: Some(mapped.item_level),
            stats: mapped.stats.clone(),
            notes,
            ..target.clone()
        };
        let weights = weights_origin(self.engine.weights_origin());
        let options = optimized
            .ranked
            .iter()
            .map(|r| {
                // A plan that starts from a fractured base the player didn't price counts
                // it as a plain base: say so.
                let mut unpriced = unpriced.clone();
                if r.fractured_base && opt_fractured_unpriced(request) {
                    unpriced.push(FRACTURED_BASE.into());
                }
                CraftPlanOption {
                    note_texts: crate::texts::coded_all("note", &r.notes),
                    id: r.id.clone(),
                    policy: r.policy,
                    chance_within_budget: r.p_within_budget,
                    risk: risk(r.risk),
                    notes: r.notes.clone(),
                    plan: self.summary(&planned, r, rates, &unpriced, weights),
                }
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
                    reason_text: Some(crate::texts::coded("skip", &s.reason)),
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
            method_text: Some(crate::texts::coded("name", &r.name)),
            step_texts: r.guide_texts.clone(),
            target: target.clone(),
            method: r.name.clone(),
            base_unit: rates.base_unit().to_string(),
            expected_cost: finite(r.expected_cost),
            cost_std_dev: finite(r.cost_std_dev),
            p10: finite(r.p10_cost),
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
            flow: r.flow.clone(),
            flow_approximate: r.flow_approximate,
            cost_quantiles: if r.quantiles.iter().all(|q| q.is_finite()) {
                r.quantiles.clone()
            } else {
                Vec::new()
            },
        }
    }
}

/// The agent's `craft_plan` tool (`domain::tools`): the best plan for a build slot, the
/// same planner as the Craft view, with the caller's request (the shell gives the agent a
/// shorter time budget and a cancel flag). Local apart from the poe2scout rates the caller
/// passes; never a trade search.
pub fn craft_plan_tool(
    planner: &dyn CraftPlanner,
    profile: Option<&BuildProfile>,
    slot: &str,
    rates: &dyn Rates,
    request: &CraftRequest,
) -> Result<ToolOutput, ToolError> {
    let profile = profile.ok_or(ToolError::NoBuild)?;
    let target = profile.slot(slot).ok_or_else(|| ToolError::UnknownSlot {
        slot: slot.to_string(),
    })?;
    let craft = CraftTarget::from_slot(target).ok_or_else(|| ToolError::Failed {
        message: format!("{slot} holds a unique: it is bought, never crafted"),
    })?;
    let failed = |e: CraftError| ToolError::Failed {
        message: format!("no craft plan for {slot}: {e}"),
    };
    let plans = planner
        .plans(&craft, rates, None, request)
        .map_err(failed)?;
    let timed_out = plans.timed_out;
    plans
        .options
        .into_iter()
        .next()
        .map(|o| {
            // The model reads the English; the codes are for the overlay only.
            let mut plan = o.plan;
            plan.english_only();
            ToolOutput::CraftPlan {
                plan: Box::new(plan),
                timed_out,
            }
        })
        .ok_or_else(|| failed(CraftError::Unreachable))
}

fn label(stat: &StatTarget, max_tier: Option<u32>, min: Option<i32>) -> String {
    let origin = match stat.origin {
        StatOrigin::Fractured => ", fractured",
        StatOrigin::Desecrated => ", desecrated",
        _ => "",
    };
    match (max_tier, min) {
        (Some(t), _) => format!("{} (tier {t} or better{origin})", stat.template),
        (None, Some(v)) => format!("{} (at least {v}{origin})", stat.template),
        (None, None) if origin.is_empty() => stat.template.clone(),
        (None, None) => format!("{} ({})", stat.template, &origin[2..]),
    }
}

/// The tier (1 = best) a roll of `values` on this line falls in, plus `tolerance` tiers,
/// among `mods` (one group, on the base). Each value gives the tiers it fits: those whose
/// range holds it; between two ranges (changed by something else), the worst tier whose
/// top reaches it; above every range (sanctified, legacy), the best tier. The roll's tier
/// is the worst tier every value fits (overlapping ranges: the conservative one). When the
/// values disagree ("Adds 25 to 250": 25 is above every tier 1 minimum, 250 is a tier 2
/// maximum), the worst of each value's best fit: never more than a value shows. `None`
/// only without mods.
fn tier_of_roll(
    tiers: &Tiers,
    mods: &[&ModDef],
    line: usize,
    values: &[f64],
    tolerance: u32,
) -> Option<u32> {
    let tier = |d: &ModDef| tiers.get(&d.id).copied().unwrap_or(d.tier);
    // The stats of this line: every stat for a one-line mod, else the line's own stat.
    let range = |d: &ModDef, i: usize| -> Option<(f64, f64)> {
        let s = if d.text.split('\n').count() == 1 {
            d.stats.get(i)
        } else {
            (i == 0).then(|| d.stats.get(line)).flatten()
        }?;
        Some((f64::from(s.min.min(s.max)), f64::from(s.min.max(s.max))))
    };
    let worst = mods.iter().map(|d| tier(d)).max()?;
    let best = mods.iter().map(|d| tier(d)).min()?;
    // The tiers each value fits (`None`: the value says nothing, e.g. no such stat).
    let fits: Vec<BTreeSet<u32>> = values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            let v = v.round();
            let ranged: Vec<(u32, f64, f64)> = mods
                .iter()
                .filter_map(|d| range(d, i).map(|(lo, hi)| (tier(d), lo, hi)))
                .collect();
            if ranged.is_empty() {
                return None;
            }
            let held: BTreeSet<u32> = ranged
                .iter()
                .filter(|(_, lo, hi)| v >= *lo && v <= *hi)
                .map(|(t, ..)| *t)
                .collect();
            if !held.is_empty() {
                return Some(held);
            }
            let reached = ranged
                .iter()
                .filter(|(_, _, hi)| *hi >= v)
                .map(|(t, ..)| *t)
                .max();
            Some(BTreeSet::from([reached.unwrap_or(best)]))
        })
        .collect();
    let rolled = match fits.split_first() {
        None => best,
        Some((first, rest)) => {
            let common: BTreeSet<u32> = rest.iter().fold(first.clone(), |acc, f| {
                acc.intersection(f).copied().collect()
            });
            match common.iter().max() {
                Some(t) => *t,
                None => fits
                    .iter()
                    .filter_map(|f| f.iter().min().copied())
                    .max()
                    .unwrap_or(best),
            }
        }
    };
    Some(rolled.saturating_add(tolerance).min(worst))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn adds(id: &str, tier: u32, lo: (i32, i32), hi: (i32, i32)) -> ModDef {
        serde_json::from_value(serde_json::json!({
            "id": id, "text": "Adds # to # Lightning Damage", "affix": "prefix",
            "groups": ["LightningDamage"], "tier": tier, "level": 1,
            "stats": [{"id": "min", "min": lo.0, "max": lo.1}, {"id": "max", "min": hi.0, "max": hi.1}]
        }))
        .unwrap()
    }

    /// "Adds X to Y": the minimums overlap across tiers, so the tier comes from both values.
    #[test]
    fn two_value_lines_use_every_value_and_rolls_above_every_tier_are_tier_1() {
        let mods = [
            adds("t1", 1, (1, 19), (310, 358)),
            adds("t2", 2, (1, 16), (239, 300)),
            adds("t3", 3, (1, 13), (168, 231)),
        ];
        let refs: Vec<&ModDef> = mods.iter().collect();
        let tiers = Tiers::new();
        let tier = |v: &[f64]| tier_of_roll(&tiers, &refs, 0, v, 0);
        assert_eq!(tier(&[9.0, 313.0]), Some(1), "the 313 is tier 1");
        assert_eq!(tier(&[5.0, 250.0]), Some(2));
        // Between two tiers: the worst tier whose top reaches the value.
        assert_eq!(tier(&[1.0, 235.0]), Some(2));
        // The values disagree: 25 is above every minimum (tier 1), 250 is a tier 2 maximum.
        // Conservative: tier 2, never more than a value shows.
        assert_eq!(tier(&[25.0, 250.0]), Some(2));
        // Above every roll (sanctified, legacy): tier 1, never an exact value.
        assert_eq!(tier(&[25.0, 400.0]), Some(1));
        assert_eq!(tier(&[9.0, 400.0]), Some(1));
        // Tolerance accepts lower tiers, up to the worst.
        assert_eq!(tier_of_roll(&tiers, &refs, 0, &[9.0, 313.0], 1), Some(2));
        assert_eq!(tier_of_roll(&tiers, &refs, 0, &[9.0, 313.0], 9), Some(3));
    }
}
