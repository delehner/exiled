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
    AffixSide, BuildProfile, CraftError, CraftGroup, CraftIssue, CraftPlanOption, CraftPlanSummary,
    CraftPlanner, CraftPlans, CraftRequest, CraftRisk, CraftSkipped, CraftTarget, Figures,
    IssueSide, ItemEffect, Rates, StatKind, StatOrigin, StatTarget, ToolError, ToolOutput,
    WeightsOrigin as DomainWeights,
};

use crate::data::{Affix, Effect, ModDef, ModKind, Rarity};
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
pub(crate) const MAX_GROUP_COUNT: u32 = 6;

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
    /// Rows the base rolls only from a higher item level than the target's. The mapping keeps
    /// them (their tier is still mapped); planning refuses them.
    pub too_low: Vec<CraftIssue>,
}

/// What one broadened group made.
enum GroupSlots {
    Empty,
    Slots(Vec<Requirement>),
    Issue(CraftIssue),
}

/// Whether the slots of the target (plain mods and groups) can all be filled by different
/// mods (Hall's condition, by a bipartite matching of slots to mod groups). `None` when they
/// can; else the issue, naming the groups whose slots stay empty.
pub(crate) fn shortage(
    requirements: &[Requirement],
    group_reqs: &[(usize, usize)],
    req_of_row: &[Option<usize>],
) -> Option<CraftIssue> {
    let options: Vec<Vec<String>> = requirements
        .iter()
        .map(|r| r.alternatives().map(|a| a.group).collect())
        .collect();
    let mut owner: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    fn fill<'a>(
        slot: usize,
        options: &'a [Vec<String>],
        owner: &mut std::collections::HashMap<&'a str, usize>,
        seen: &mut BTreeSet<&'a str>,
    ) -> bool {
        for g in &options[slot] {
            if !seen.insert(g.as_str()) {
                continue;
            }
            let free = match owner.get(g.as_str()).copied() {
                None => true,
                Some(other) => fill(other, options, owner, seen),
            };
            if free {
                owner.insert(g.as_str(), slot);
                return true;
            }
        }
        false
    }
    let mut empty: Vec<usize> = Vec::new();
    for slot in 0..options.len() {
        if !fill(slot, &options, &mut owner, &mut BTreeSet::new()) {
            empty.push(slot);
        }
    }
    if empty.is_empty() {
        return None;
    }
    let mut groups: Vec<usize> = group_reqs
        .iter()
        .filter(|(r, _)| empty.contains(r))
        .map(|(_, g)| *g)
        .collect();
    groups.sort_unstable();
    groups.dedup();
    let stats: Vec<usize> = (0..req_of_row.len())
        .filter(|&i| req_of_row[i].is_some_and(|r| empty.contains(&r)))
        .collect();
    Some(CraftIssue::GroupsShortage {
        slots: options.len() as u32,
        mods: (options.len() - empty.len()) as u32,
        stats,
        drop: Vec::new(),
        drop_groups: groups.clone(),
        groups,
    })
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
        let (effective, notes) = self.with_effects(target)?;
        let planner = effective.as_ref().unwrap_or(self);
        let mut mapped = planner.map_target_plain(target, tier_tolerance)?;
        mapped.notes.extend(notes);
        Ok(mapped)
    }

    /// The planner for an item whose runes and implicits change what it can hold
    /// (`CraftTarget::effects`): the affix caps and the mod pool of its base are the data's
    /// plus the effects', read from the data (`Engine::influence_tag`). `None` when there is
    /// nothing to change. The notes say the effects the data has no family for (planned as if
    /// the rune were not there).
    pub fn with_effects(
        &self,
        target: &CraftTarget,
    ) -> Result<(Option<EnginePlanner>, Vec<String>), CraftError> {
        let Some(base) = target
            .base_type
            .as_deref()
            .and_then(|n| crate::from_parsed::base_named(&self.engine.data().bases, n))
            .map(|i| &self.engine.data().bases[i])
        else {
            return Ok((None, Vec::new()));
        };
        let (mut prefixes, mut suffixes) = (0, 0);
        let mut tags: Vec<String> = Vec::new();
        let mut notes = Vec::new();
        for effect in &target.effects {
            match effect {
                ItemEffect::AffixAllowed { side, delta } => match side {
                    AffixSide::Prefix => prefixes += delta,
                    AffixSide::Suffix => suffixes += delta,
                },
                ItemEffect::CanRoll { family } => match self.engine.influence_tag(family) {
                    Some(tag) => tags.push(tag.to_string()),
                    None => notes.push(format!(
                        "The rune effect \"Can roll {family} modifiers\" is not in the crafting data: the planner leaves it out."
                    )),
                },
            }
        }
        if tags.is_empty() && prefixes == 0 && suffixes == 0 {
            return Ok((None, notes));
        }
        let engine = self
            .engine
            .with_base_effects(&base.id, &tags, prefixes, suffixes)
            .map_err(to_craft_error)?;
        Ok((
            Some(EnginePlanner {
                engine,
                data_version: self.data_version.clone(),
            }),
            notes,
        ))
    }

    fn map_target_plain(
        &self,
        target: &CraftTarget,
        tier_tolerance: u32,
    ) -> Result<MappedTarget, CraftError> {
        let data = self.engine.data();
        // Classes no currency crafts (relics) get their own message, not "no crafting data".
        if let Some(label) = target
            .item_class
            .as_deref()
            .and_then(::domain::uncraftable_class)
        {
            return Err(CraftError::NotCraftable(label.to_string()));
        }
        if target.groups.len() > crate::custom::MAX_STATS
            || target
                .groups
                .iter()
                .any(|g| g.members.len() > crate::custom::MAX_MEMBERS)
        {
            let over: Vec<usize> = (0..target.groups.len())
                .filter(|&i| {
                    i >= crate::custom::MAX_STATS
                        || target.groups[i].members.len() > crate::custom::MAX_MEMBERS
                })
                .collect();
            return Err(CraftError::Infeasible(vec![CraftIssue::TooManyGroups {
                have: target.groups.len() as u32,
                max: crate::custom::MAX_STATS as u32,
                stats: Vec::new(),
                drop: Vec::new(),
                groups: over.clone(),
                drop_groups: over,
            }]));
        }
        let base_name = target.base_type.as_deref().ok_or(CraftError::UnknownBase)?;
        // A magic item's name line has its affixes around the base (`Bubbling Ultimate Life
        // Flask of the Bottomless`).
        let base = crate::from_parsed::base_named(&data.bases, base_name)
            .map(|i| &data.bases[i])
            .ok_or(CraftError::UnknownBase)?;
        let tags = self.engine.base_tags(&base.id).map_err(to_craft_error)?;
        // Tiers are re-ranked per base, as the optimizer compares them.
        let tiers = self.engine.base_tiers(&base.id).map_err(to_craft_error)?;
        let item_level = target.min_item_level.map(|l| l.clamp(1, 100));

        let mut stat_rows = target.stats.clone();
        self.group_hybrids(&mut stat_rows, tags);
        let mut requirements: Vec<Requirement> = Vec::new();
        // The requirement each row (stat line) was mapped to, for the checks below.
        let mut req_of_row: Vec<Option<usize>> = vec![None; stat_rows.len()];
        let mut unmatched = Vec::new();
        let mut planned: Vec<Option<StatTarget>> = vec![None; stat_rows.len()];
        let mut fractured = Vec::new();
        let mut desecrated = Vec::new();
        let mut notes = Vec::new();
        let mut issues: Vec<CraftIssue> = Vec::new();
        // Mods the base rolls only from a higher item level than the target's: said by `plans`.
        let mut too_low: Vec<CraftIssue> = Vec::new();
        for unit in units(&stat_rows) {
            // The lines of one hybrid mod are one requirement: one affix, one tier.
            if unit.len() > 1 {
                let rows: Vec<&StatTarget> = unit.iter().map(|&i| &stat_rows[i]).collect();
                if rows.iter().all(|s| s.origin != StatOrigin::Crafted) {
                    match self.hybrid_requirement(tags, &tiers, &rows, item_level, tier_tolerance) {
                        Ok(Some((r, tier))) => {
                            if let Some(issue) =
                                self.too_low(tags, &tiers, rows[0], &r, item_level, &unit)
                            {
                                too_low.push(issue);
                            }
                            let index = add_requirement(
                                &mut requirements,
                                r,
                                &req_of_row,
                                &mut issues,
                                &unit,
                                &stat_rows,
                            );
                            for &i in &unit {
                                let stat = &stat_rows[i];
                                req_of_row[i] = Some(index);
                                planned[i] = Some(StatTarget {
                                    max_tier: tier.or(stat.max_tier),
                                    min: if tier.is_some() || stat.max_tier.is_some() {
                                        None
                                    } else {
                                        stat.min
                                    },
                                    ..stat.clone()
                                });
                            }
                            match rows[0].origin {
                                StatOrigin::Fractured if !fractured.contains(&index) => {
                                    fractured.push(index)
                                }
                                StatOrigin::Desecrated if !desecrated.contains(&index) => {
                                    desecrated.push(index)
                                }
                                _ => {}
                            }
                            continue;
                        }
                        Ok(None) => {} // not a hybrid of the data: line by line
                        Err(CraftError::Unreachable) => {
                            issues.push(
                                self.explain(&base.name, tags, &tiers, &rows, item_level, &unit),
                            );
                            continue;
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
            for &i in &unit {
                let stat = &stat_rows[i];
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
                    match self.requirement(tags, &tiers, stat, item_level, tier_tolerance) {
                        Ok(found) => found,
                        Err(CraftError::Unreachable) => {
                            issues.push(self.explain(
                                &base.name,
                                tags,
                                &tiers,
                                &[stat],
                                item_level,
                                &[i],
                            ));
                            continue;
                        }
                        Err(e) => return Err(e),
                    }
                };
                match found {
                    Some((r, tier)) => {
                        if let Some(issue) = self.too_low(tags, &tiers, stat, &r, item_level, &[i])
                        {
                            too_low.push(issue);
                        }
                        // Two lines of one hybrid mod are one requirement.
                        let index = add_requirement(
                            &mut requirements,
                            r,
                            &req_of_row,
                            &mut issues,
                            &[i],
                            &stat_rows,
                        );
                        req_of_row[i] = Some(index);
                        match stat.origin {
                            StatOrigin::Fractured if !fractured.contains(&index) => {
                                fractured.push(index)
                            }
                            StatOrigin::Desecrated if !desecrated.contains(&index) => {
                                desecrated.push(index)
                            }
                            _ => {}
                        }
                        planned[i] = Some(StatTarget {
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
                        planned[i] = Some(stat.clone());
                    }
                }
            }
        }
        // (requirement index, group index) of every slot a broadened group made.
        let mut group_reqs: Vec<(usize, usize)> = Vec::new();
        for (gi, group) in target.groups.iter().enumerate() {
            match self.group_slots(
                tags,
                &tiers,
                group,
                gi,
                item_level,
                tier_tolerance,
                &mut unmatched,
            )? {
                GroupSlots::Empty => {}
                GroupSlots::Issue(issue) => issues.push(issue),
                GroupSlots::Slots(slots) => {
                    for r in slots {
                        group_reqs.push((requirements.len(), gi));
                        requirements.push(r);
                    }
                }
            }
        }
        if issues.is_empty() && !group_reqs.is_empty() {
            issues.extend(shortage(&requirements, &group_reqs, &req_of_row));
        }
        // Desecrated rows need a desecration method that applies to the base.
        let level = item_level.unwrap_or(MAX_ITEM_LEVEL);
        if !self.can_desecrate(&base.id, tags, level) {
            for (i, stat) in stat_rows.iter().enumerate() {
                if stat.origin == StatOrigin::Desecrated && req_of_row[i].is_some() {
                    issues.push(CraftIssue::NoDesecration {
                        template: stat.template.clone(),
                        stats: vec![i],
                        drop: vec![i],
                    });
                }
            }
        }
        issues.extend(self.too_many(
            &base.id,
            &requirements,
            &req_of_row,
            &stat_rows,
            &group_reqs,
        )?);
        if !issues.is_empty() {
            issues.append(&mut too_low);
            return Err(CraftError::Infeasible(issues));
        }
        let stats: Vec<StatTarget> = planned.into_iter().flatten().collect();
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
            too_low,
        })
    }

    /// The `count` identical slots of a broadened group: each filled by any member that can
    /// roll on the base. `None` when no member is in the data (listed in `unmatched`).
    #[allow(clippy::too_many_arguments)]
    fn group_slots(
        &self,
        tags: &[String],
        tiers: &Tiers,
        group: &CraftGroup,
        gi: usize,
        item_level: Option<u32>,
        tolerance: u32,
        unmatched: &mut Vec<String>,
    ) -> Result<GroupSlots, CraftError> {
        let issue = |f: &dyn Fn(Vec<usize>, Vec<usize>) -> CraftIssue| {
            GroupSlots::Issue(f(vec![gi], vec![gi]))
        };
        if group.count == 0 || group.count > MAX_GROUP_COUNT {
            return Ok(issue(&|groups, drop_groups| CraftIssue::GroupCount {
                count: group.count,
                max: MAX_GROUP_COUNT,
                stats: Vec::new(),
                drop: Vec::new(),
                groups,
                drop_groups,
            }));
        }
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
        if group.members.is_empty() {
            return Ok(GroupSlots::Empty);
        }
        let count = group.count as usize;
        if count > alts.len() {
            return Ok(issue(&|groups, drop_groups| CraftIssue::GroupTooFew {
                count: group.count,
                available: alts.len() as u32,
                stats: Vec::new(),
                drop: Vec::new(),
                groups,
                drop_groups,
            }));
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
        let mut slot = Requirement::any_of(alts, Some(label)).ok_or(CraftError::Unreachable)?;
        slot.grouped = true;
        Ok(GroupSlots::Slots(vec![slot; count]))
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
            grouped: false,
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
                grouped: false,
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

/// The rows of the target as the mods they are: the rows with one `hybrid` number are the
/// lines of one modifier, every other row is a mod of its own.
fn units(rows: &[StatTarget]) -> Vec<Vec<usize>> {
    let mut units: Vec<Vec<usize>> = Vec::new();
    for (i, s) in rows.iter().enumerate() {
        match s.hybrid {
            Some(h) => match units.iter_mut().find(|u| rows[u[0]].hybrid == Some(h)) {
                Some(u) => u.push(i),
                None => units.push(vec![i]),
            },
            None => units.push(vec![i]),
        }
    }
    units
}

/// Adds `r` unless a requirement of its group is there already (lines of one hybrid mod that
/// the data maps to one group), and returns its index. The same line asked for twice in one
/// group is an item that can't exist: an issue.
fn add_requirement(
    requirements: &mut Vec<Requirement>,
    r: Requirement,
    req_of_row: &[Option<usize>],
    issues: &mut Vec<CraftIssue>,
    unit: &[usize],
    rows: &[StatTarget],
) -> usize {
    let Some(index) = requirements.iter().position(|x| x.group == r.group) else {
        requirements.push(r);
        return requirements.len() - 1;
    };
    let mine = normalize(&rows[unit[0]].template);
    if let Some(other) = req_of_row
        .iter()
        .position(|x| *x == Some(index))
        .filter(|&j| normalize(&rows[j].template) == mine && !unit.contains(&j))
    {
        issues.push(CraftIssue::SameGroup {
            a: rows[other].template.clone(),
            b: rows[unit[0]].template.clone(),
            stats: vec![other, unit[0]],
            drop: unit.to_vec(),
        });
    }
    index
}

/// What the rows of one mod are called in an issue: the lines of a hybrid joined.
fn name_of(rows: &[&StatTarget]) -> String {
    rows.iter()
        .map(|s| s.template.as_str())
        .collect::<Vec<_>>()
        .join(" + ")
}

impl EnginePlanner {
    /// The kinds of mod a row can be (desecration reveals regular mods as well).
    fn kinds_of(origin: StatOrigin) -> &'static [ModKind] {
        if origin == StatOrigin::Desecrated {
            &[ModKind::Regular, ModKind::Desecrated]
        } else {
            &[ModKind::Regular]
        }
    }

    /// Rows marked as the lines of one hybrid mod, for text that doesn't say where a mod ends
    /// (simple Ctrl+C text, PoB): two adjacent lines are one hybrid when a hybrid mod of
    /// the data on this base has exactly those two lines and their values fit one tier of it.
    /// Rows that already say (`hybrid` set) are left alone.
    pub fn group_hybrids(&self, rows: &mut [StatTarget], tags: &[String]) {
        let mut next = u32::MAX;
        let mut i = 0;
        while i + 1 < rows.len() {
            if self.is_hybrid_pair(tags, &rows[i], &rows[i + 1]) {
                rows[i].hybrid = Some(next);
                rows[i + 1].hybrid = Some(next);
                next -= 1;
                i += 2;
            } else {
                i += 1;
            }
        }
    }

    fn is_hybrid_pair(&self, tags: &[String], a: &StatTarget, b: &StatTarget) -> bool {
        if a.hybrid.is_some()
            || b.hybrid.is_some()
            || a.kind != b.kind
            || a.origin != b.origin
            || a.origin == StatOrigin::Crafted
            || a.values.len() != 1
            || b.values.len() != 1
        {
            return false;
        }
        let side = match a.kind {
            StatKind::Prefix => Some(Affix::Prefix),
            StatKind::Suffix => Some(Affix::Suffix),
            StatKind::Explicit => None,
            _ => return false,
        };
        let (ta, tb) = (normalize(&a.template), normalize(&b.template));
        let kinds = Self::kinds_of(a.origin);
        self.engine.data().mods.iter().any(|d| {
            let lines: Vec<String> = d.text.split('\n').map(normalize).collect();
            let fits = |line: usize, v: f64| {
                d.stats.get(line).is_some_and(|s| {
                    let v = v.round();
                    v >= f64::from(s.min.min(s.max)) && v <= f64::from(s.min.max(s.max))
                })
            };
            let order = if lines == [ta.clone(), tb.clone()] {
                Some((0, 1))
            } else if lines == [tb.clone(), ta.clone()] {
                Some((1, 0))
            } else {
                None
            };
            kinds.iter().any(|&k| rollable(d, tags, u32::MAX, k))
                && side.is_none_or(|s| d.affix == s)
                && d.stats.len() == 2
                && order.is_some_and(|(la, lb)| fits(la, a.values[0]) && fits(lb, b.values[0]))
        })
    }

    /// The mods of the data whose lines are exactly the rows' templates (a hybrid), any order.
    fn hybrid_mods(&self, rows: &[&StatTarget]) -> Vec<(&ModDef, Vec<usize>)> {
        let mut want: Vec<String> = rows.iter().map(|s| normalize(&s.template)).collect();
        want.sort();
        let kinds = Self::kinds_of(rows[0].origin);
        let side = match rows[0].kind {
            StatKind::Prefix => Some(Affix::Prefix),
            StatKind::Suffix => Some(Affix::Suffix),
            _ => None,
        };
        self.engine
            .data()
            .mods
            .iter()
            .filter(|d| kinds.contains(&d.kind) && side.is_none_or(|a| d.affix == a))
            .filter_map(|d| {
                let lines: Vec<String> = d.text.split('\n').map(normalize).collect();
                let mut sorted = lines.clone();
                sorted.sort();
                if sorted != want {
                    return None;
                }
                // The line of the mod each row is.
                let at: Option<Vec<usize>> = rows
                    .iter()
                    .map(|s| lines.iter().position(|l| *l == normalize(&s.template)))
                    .collect();
                at.map(|at| (d, at))
            })
            .collect()
    }

    /// The requirement for the lines of one hybrid mod and the tier their rolled values map
    /// to (`None` when the lines have a tier of their own). `Ok(None)` when the data has no
    /// such hybrid, [`CraftError::Unreachable`] when it has one the base can't roll.
    fn hybrid_requirement(
        &self,
        tags: &[String],
        tiers: &Tiers,
        rows: &[&StatTarget],
        item_level: Option<u32>,
        tolerance: u32,
    ) -> Result<Option<(Requirement, Option<u32>)>, CraftError> {
        let found = self.hybrid_mods(rows);
        if found.is_empty() {
            return Ok(None);
        }
        let kinds = Self::kinds_of(rows[0].origin);
        let on_base_kind =
            |d: &ModDef, level: u32| kinds.iter().any(|&k| rollable(d, tags, level, k));
        let on_base: Vec<&(&ModDef, Vec<usize>)> = found
            .iter()
            .filter(|(d, _)| on_base_kind(d, u32::MAX))
            .collect();
        let Some((def, lines)) = on_base.iter().copied().min_by(|a, b| {
            let tiers = |d: &ModDef| {
                on_base
                    .iter()
                    .filter(|(x, _)| x.groups.first() == d.groups.first())
                    .count()
            };
            a.0.kind
                .cmp(&b.0.kind)
                .then(tiers(b.0).cmp(&tiers(a.0)))
                .then(a.0.groups.first().cmp(&b.0.groups.first()))
        }) else {
            return Err(CraftError::Unreachable);
        };
        let Some(group) = def.groups.first() else {
            return Ok(None);
        };
        // The tier the item text shows, else the worst tier any line's roll falls in.
        let max_tier = rows.iter().find_map(|s| s.max_tier);
        let rolled = if max_tier.is_some() || rows.iter().any(|s| s.values.is_empty()) {
            None
        } else {
            let same: Vec<&ModDef> = on_base
                .iter()
                .filter(|(d, _)| d.groups.first() == Some(group))
                .map(|(d, _)| *d)
                .collect();
            let at_level: Vec<&ModDef> = same
                .iter()
                .copied()
                .filter(|d| item_level.is_none_or(|lvl| on_base_kind(d, lvl)))
                .collect();
            let pool = if at_level.is_empty() {
                &same
            } else {
                &at_level
            };
            rows.iter()
                .zip(lines)
                .filter_map(|(s, &line)| tier_of_roll(tiers, pool, line, &s.values, tolerance))
                .max()
        };
        let max_tier = max_tier.or(rolled);
        let name = name_of(rows);
        let origin = match rows[0].origin {
            StatOrigin::Fractured => ", fractured",
            StatOrigin::Desecrated => ", desecrated",
            _ => "",
        };
        let requirement = Requirement {
            group: group.clone(),
            max_tier,
            stat: None,
            min_value: None,
            label: Some(match max_tier {
                Some(t) => format!("{name} (tier {t} or better{origin})"),
                None if origin.is_empty() => name,
                None => format!("{name} ({})", &origin[2..]),
            }),
            or: Vec::new(),
            grouped: false,
        };
        if !on_base.iter().any(|(d, _)| meets(tiers, d, &requirement)) {
            return Err(CraftError::Unreachable);
        }
        Ok(Some((requirement, rolled)))
    }

    /// Why `rows` (the lines of one mod) can't be rolled on the base: no mod of the data
    /// for it, a level the item hasn't, or a tier the base never has.
    fn explain(
        &self,
        base: &str,
        tags: &[String],
        tiers: &Tiers,
        rows: &[&StatTarget],
        item_level: Option<u32>,
        unit: &[usize],
    ) -> CraftIssue {
        let template = name_of(rows);
        let kinds = Self::kinds_of(rows[0].origin);
        let want = normalize(&rows[0].template);
        let mods: Vec<&ModDef> = if rows.len() > 1 {
            self.hybrid_mods(rows).into_iter().map(|(d, _)| d).collect()
        } else {
            self.engine
                .data()
                .mods
                .iter()
                .filter(|d| kinds.contains(&d.kind))
                .filter(|d| d.text.split('\n').any(|l| normalize(l) == want))
                .collect()
        };
        let on_base: Vec<&ModDef> = mods
            .iter()
            .copied()
            .filter(|d| kinds.iter().any(|&k| rollable(d, tags, u32::MAX, k)))
            .collect();
        let (stats, drop) = (unit.to_vec(), unit.to_vec());
        if on_base.is_empty() {
            return CraftIssue::NotInPool {
                template,
                base: base.to_string(),
                stats,
                drop,
            };
        }
        if let Some(level) = item_level {
            let reachable = on_base
                .iter()
                .any(|d| kinds.iter().any(|&k| rollable(d, tags, level, k)));
            if !reachable {
                let needs = on_base.iter().map(|d| d.level).min().unwrap_or(level);
                return CraftIssue::LevelTooLow {
                    template,
                    level,
                    needs,
                    stats,
                    drop,
                };
            }
        }
        let best = on_base
            .iter()
            .map(|d| tiers.get(&d.id).copied().unwrap_or(d.tier))
            .min()
            .unwrap_or(1);
        CraftIssue::TierUnreachable {
            template,
            best,
            stats,
            drop,
        }
    }

    /// An issue when no mod that meets `r` rolls at the item level (the base rolls the mod, only
    /// from a higher level). A fractured row is exempt: the source item has it already.
    fn too_low(
        &self,
        tags: &[String],
        tiers: &Tiers,
        stat: &StatTarget,
        r: &Requirement,
        item_level: Option<u32>,
        unit: &[usize],
    ) -> Option<CraftIssue> {
        let level = item_level?;
        if stat.origin == StatOrigin::Fractured {
            return None;
        }
        let kinds = Self::kinds_of(stat.origin);
        let meeting: Vec<&ModDef> = self
            .engine
            .data()
            .mods
            .iter()
            .filter(|d| kinds.contains(&d.kind) && meets(tiers, d, r))
            .filter(|d| kinds.iter().any(|&k| rollable(d, tags, u32::MAX, k)))
            .collect();
        if meeting.is_empty()
            || meeting
                .iter()
                .any(|d| kinds.iter().any(|&k| rollable(d, tags, level, k)))
        {
            return None;
        }
        let needs = meeting.iter().map(|d| d.level).min()?;
        Some(CraftIssue::LevelTooLow {
            template: stat.template.clone(),
            level,
            needs,
            stats: unit.to_vec(),
            drop: unit.to_vec(),
        })
    }

    /// Whether a desecration method of the data (bones) applies to a rare of the base.
    fn can_desecrate(&self, base: &str, tags: &[String], level: u32) -> bool {
        self.engine.data().methods.iter().any(|m| {
            self.engine.usable_on(base, &m.id)
                && m.requires.rarity.contains(&Rarity::Rare)
                && (m.requires.any_tag.is_empty()
                    || m.requires.any_tag.iter().any(|t| tags.contains(t)))
                && m.requires.max_item_level.is_none_or(|l| level <= l)
                && m.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::AddRandom {
                            pool: ModKind::Desecrated,
                            ..
                        }
                    )
                })
        })
    }

    /// More mods than a rare of the base holds, per side and in all (a hybrid counts once).
    /// The rows to leave out are those of the last mods over the cap.
    fn too_many(
        &self,
        base: &str,
        requirements: &[Requirement],
        req_of_row: &[Option<usize>],
        rows: &[StatTarget],
        group_reqs: &[(usize, usize)],
    ) -> Result<Vec<CraftIssue>, CraftError> {
        let groups_of = |reqs: &[usize]| -> Vec<usize> {
            let mut g: Vec<usize> = group_reqs
                .iter()
                .filter(|(r, _)| reqs.contains(r))
                .map(|(_, g)| *g)
                .collect();
            g.sort_unstable();
            g.dedup();
            g
        };
        let caps = self.engine.caps(base).map_err(to_craft_error)?.top();
        let rows_of = |reqs: &[usize]| -> Vec<usize> {
            (0..rows.len())
                .filter(|&i| req_of_row[i].is_some_and(|r| reqs.contains(&r)))
                .collect()
        };
        let mut issues = Vec::new();
        for (side, affix, max) in [
            (IssueSide::Prefix, Affix::Prefix, caps.prefixes),
            (IssueSide::Suffix, Affix::Suffix, caps.suffixes),
        ] {
            let mine: Vec<usize> = (0..requirements.len())
                .filter(|&i| {
                    // A broadened slot sits on a side only when all its mods do.
                    requirements[i]
                        .alternatives()
                        .all(|a| self.engine.group_affix(&a.group) == Some(affix))
                })
                .collect();
            if mine.len() as u32 > max {
                issues.push(CraftIssue::TooManyAffixes {
                    side,
                    have: mine.len() as u32,
                    max,
                    stats: rows_of(&mine),
                    drop: rows_of(&mine[max as usize..]),
                    groups: groups_of(&mine),
                    drop_groups: groups_of(&mine[max as usize..]),
                });
            }
        }
        let all: Vec<usize> = (0..requirements.len()).collect();
        let total = caps.prefixes + caps.suffixes;
        if issues.is_empty() && all.len() as u32 > total {
            issues.push(CraftIssue::TooManyAffixes {
                side: IssueSide::Total,
                have: all.len() as u32,
                max: total,
                stats: rows_of(&all),
                drop: rows_of(&all[total as usize..]),
                groups: groups_of(&all),
                drop_groups: groups_of(&all[total as usize..]),
            });
        }
        Ok(issues)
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
        let (effective, effect_notes) = self.with_effects(target)?;
        let planner = effective.as_ref().unwrap_or(self);
        let mut mapped = planner.map_target_plain(target, request.tier_tolerance)?;
        mapped.notes.extend(effect_notes);
        if !mapped.too_low.is_empty() {
            return Err(CraftError::Infeasible(mapped.too_low));
        }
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
        let optimized = planner.optimize(&mapped, rates, base_price, request)?;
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
