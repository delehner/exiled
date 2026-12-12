//! The strategy library: crafting plans built for a target from whatever the data offers
//! (currencies, omen pairs, essences, alloys, bones, Fracturing Orb, Hinekora's Lock), and
//! the optimizer that prices them all and ranks them ([`Engine::optimize`]).
//!
//! Templates find their methods by what they do, not by name: an "exalt toward prefixes" is
//! the Exalted Orb's pair with an omen whose only change is `only_affix` on additions, an
//! essence is a method that adds a guaranteed mod meeting a target requirement, a bone is a
//! method adding from the desecrated pool. So a new omen or essence in `data/` shows up here
//! without code. Every template has its stop rules in the tree and a guide from
//! [`Engine::guide`] plus its modelling notes.

mod optimize;
mod policy;

use serde::{Deserialize, Serialize};

use crate::data::{
    Affix, AffixLimit, Effect, MethodDef, ModDef, ModKind, OmenModifier, OmenOn, Rarity,
};
use crate::engine::{Engine, Error};
use crate::strategy::{Condition, Step, Strategy, ids};
use crate::target::{Item, Requirement, Target};

pub use optimize::{OptimizeRequest, Optimized, Ranked, Risk};

/// A partly crafted item for sale (e.g. from trade): finishing it is one more strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartialBase {
    pub item: Item,
    /// What one costs, in the prices' unit.
    pub price: f64,
    /// How the guide names it (`"listing #3"`).
    #[serde(default)]
    pub label: Option<String>,
}

/// One priced plan: a strategy, the item it starts from and what that item costs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate {
    /// Template id plus the methods it was built with (`"essence_exalt:essence_fire"`).
    pub id: String,
    pub name: String,
    pub strategy: Strategy,
    pub start: Item,
    pub base_price: f64,
    /// Modelling assumptions the guide shows.
    pub notes: Vec<String>,
}

/// A template or candidate that was not priced, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub id: String,
    pub reason: String,
}

const NOTE_OMEN: &str = "One omen per currency use (whether omens stack is unconfirmed).";
const NOTE_REVEAL: &str = "Desecration: the revealed options are modelled as independent draws and the best one for the target is kept; the reveal shows 3 options (Omen of Abyssal Echoes: 3 more, once); that they include regular mods is seen on real items, not in the official notes.";
const NOTE_FORESEE: &str = "Hinekora's Lock: previews of different currencies are taken as independent; if no preview is good enough, start over.";
const NOTE_WEIGHTS: &str = "Chances use the data's weights (uniform within the eligible pool unless observed weights are loaded): estimates.";

const NOTE_FRACTURED_BASE: &str = "Starts from a bought base that already has the fractured target mod (and nothing else worth keeping); starting over means buying another.";
const NOTE_ESSENCE_ONLY: &str = "A target mod only an essence gives: its Perfect Essence replaces a mod as soon as the item has one not in the target (with the side's crystallisation omen when the side is full), and again whenever the mod is lost.";
const NOTE_DESECRATE: &str = "Desecration: the revealed options come from the item's regular pool and the Abyssal mods; an unwanted desecrated mod is removed with an Omen of Light before trying again.";

/// What the library builds plans for.
pub(crate) struct Context<'c> {
    pub(crate) target: &'c Target,
    pub(crate) item_level: u32,
    /// What a normal base costs.
    pub(crate) base_price: f64,
    pub(crate) partial: &'c [PartialBase],
    /// Methods (omen pairs included) the player can use: a template falls back to the plain
    /// currency when an omen isn't available.
    pub(crate) allowed: &'c dyn Fn(&str) -> bool,
    /// Requirement the player's item has fractured: also plan from a base with it fractured.
    pub(crate) fractured: Option<usize>,
    /// What that fractured base costs (`None` = `base_price`).
    pub(crate) fractured_base_price: Option<f64>,
    /// Requirement the player's item got from desecration: also plan desecrating for it.
    pub(crate) desecrated: Option<usize>,
}

/// Every template that fits `target` with this data, built for `item_level` and `base_price`
/// (a normal base), plus one "finish it" plan per partial base.
pub fn candidates(
    engine: &Engine,
    target: &Target,
    item_level: u32,
    base_price: f64,
    partial: &[PartialBase],
) -> Result<(Vec<Candidate>, Vec<Skipped>), Error> {
    candidates_in(
        engine,
        &Context {
            target,
            item_level,
            base_price,
            partial,
            allowed: &|_| true,
            fractured: None,
            fractured_base_price: None,
            desecrated: None,
        },
    )
}

/// [`candidates`] with the player's item origins and available methods.
pub(crate) fn candidates_in(
    engine: &Engine,
    cx: &Context<'_>,
) -> Result<(Vec<Candidate>, Vec<Skipped>), Error> {
    let (target, partial) = (cx.target, cx.partial);
    let mut lib = Lib::new(engine, target, cx.item_level, cx.base_price, cx.allowed)?;
    lib.transmute_regal_exalt();
    lib.transmute_regal_exalt_omens();
    lib.essences();
    lib.alchemy_annul_exalt();
    lib.chaos();
    lib.perfect_essences();
    lib.omen_annul_reexalt();
    lib.high_tier_exalts();
    lib.desecration_finish();
    lib.fracture_then_build();
    lib.hinekora_slams();
    if let Some(d) = cx.desecrated {
        lib.desecrate_for(d, None);
    }
    if let Some(f) = cx.fractured {
        let price = cx.fractured_base_price.unwrap_or(cx.base_price);
        if let Some(start) = lib.fractured_base(f) {
            lib.finish_fractured(&start, price, cx.desecrated);
        }
    }
    for (i, offer) in partial.iter().enumerate() {
        lib.buy_partial(i, offer);
    }
    Ok((lib.out, lib.skipped))
}

/// A rare base of `target` with only requirement `f`'s mod, fractured: the cheapest tier
/// that meets it at `item_level` (what a player buys as a fractured base).
pub(crate) fn fractured_start(
    engine: &Engine,
    target: &Target,
    item_level: u32,
    f: usize,
) -> Option<Item> {
    let tags = engine.base_tags(&target.base).ok()?;
    let tiers = engine.base_tiers(&target.base).ok()?;
    let r = target.requirements.get(f)?;
    let def = engine
        .data()
        .mods
        .iter()
        .filter(|d| meets(&tiers, d, r) && rollable(d, tags, item_level, ModKind::Regular))
        .max_by_key(|d| (tiers.get(&d.id).copied().unwrap_or(d.tier), &d.id))?;
    Some(Item {
        base: target.base.clone(),
        item_level,
        rarity: Rarity::Rare,
        mods: vec![crate::target::ItemMod {
            id: def.id.clone(),
            values: Vec::new(),
            fractured: true,
            desecrated: false,
        }],
    })
}

/// Tier of each mod on the target's base (the engine re-ranks data tiers per base).
pub(crate) type Tiers = std::collections::HashMap<String, u32>;

/// Whether a mod meets a requirement (group, tier on the base, and a value range reaching
/// the minimum).
pub(crate) fn meets(tiers: &Tiers, def: &ModDef, r: &Requirement) -> bool {
    let tier = tiers.get(&def.id).copied().unwrap_or(def.tier);
    r.alternatives().any(|a| {
        if !def.groups.contains(&a.group) || a.max_tier.is_some_and(|t| tier > t) {
            return false;
        }
        match a.min_value {
            None => true,
            Some(min) => {
                let stat = match &a.stat {
                    None => def.stats.first(),
                    Some(id) => def.stats.iter().find(|s| &s.id == id),
                };
                stat.is_some_and(|s| s.max >= min)
            }
        }
    })
}

/// Whether a mod can roll at random on an item with `tags` at `item_level`.
pub(crate) fn rollable(def: &ModDef, tags: &[String], item_level: u32, kind: ModKind) -> bool {
    def.kind == kind
        && def.level <= item_level
        && def
            .weights
            .iter()
            .find(|w| w.tag == "default" || tags.contains(&w.tag))
            .is_some_and(|w| w.weight > 0)
}

/// The mod an `add_guaranteed` effect adds on an item with `tags`.
pub(crate) fn guaranteed<'d>(
    engine: &'d Engine,
    method: &MethodDef,
    tags: &[String],
) -> Option<&'d ModDef> {
    method.effects.iter().find_map(|e| match e {
        Effect::AddGuaranteed { mods } => mods
            .iter()
            .find(|g| g.tags.iter().all(|t| tags.contains(t)))
            .and_then(|g| engine.data().mods.iter().find(|m| m.id == g.mod_id)),
        _ => None,
    })
}

fn use_(m: &str) -> Step {
    Step::Use { method: m.into() }
}

fn missing_free(a: Affix) -> Condition {
    Condition::All {
        of: vec![
            Condition::MissingTarget { affix: a },
            Condition::FreeAffix { affix: a },
        ],
    }
}

fn missing_unwanted(a: Affix) -> Condition {
    Condition::All {
        of: vec![
            Condition::MissingTarget { affix: a },
            Condition::UnwantedMods {
                affix: Some(a),
                at_least: 1,
            },
        ],
    }
}

fn if_else(condition: Condition, then: Vec<Step>, otherwise: Vec<Step>) -> Step {
    Step::If {
        condition,
        then,
        otherwise,
    }
}

fn restart_unless_target_mods(at_least: u32) -> Step {
    if_else(
        !Condition::TargetMods { at_least },
        vec![Step::Restart],
        Vec::new(),
    )
}

struct Lib<'a> {
    e: &'a Engine,
    t: &'a Target,
    ilvl: u32,
    base_price: f64,
    tags: Vec<String>,
    tiers: Tiers,
    rare: AffixLimit,
    /// Target requirements per side (requirements whose group is on both sides count on
    /// neither).
    per_side: [u32; 2],
    out: Vec<Candidate>,
    skipped: Vec<Skipped>,
    allowed: &'a dyn Fn(&str) -> bool,
}

impl<'a> Lib<'a> {
    fn new(
        e: &'a Engine,
        t: &'a Target,
        ilvl: u32,
        base_price: f64,
        allowed: &'a dyn Fn(&str) -> bool,
    ) -> Result<Self, Error> {
        let tags = e.base_tags(&t.base)?.to_vec();
        let rare = e.caps(&t.base)?.get(Rarity::Rare);
        let mut per_side = [0, 0];
        for r in &t.requirements {
            match e.group_affix(&r.group) {
                Some(Affix::Prefix) => per_side[0] += 1,
                Some(Affix::Suffix) => per_side[1] += 1,
                None => {}
            }
        }
        Ok(Self {
            e,
            t,
            ilvl,
            base_price,
            tiers: e.base_tiers(&t.base)?,
            tags,
            rare,
            per_side,
            out: Vec::new(),
            skipped: Vec::new(),
            allowed,
        })
    }

    fn n(&self) -> u32 {
        self.t.requirements.len() as u32
    }

    fn slots(&self) -> u32 {
        self.rare.prefixes + self.rare.suffixes
    }

    fn has(&self, id: &str) -> bool {
        self.e.methods().iter().any(|m| m.id == id)
    }

    fn data_methods(&self) -> &'a [MethodDef] {
        &self.e.data().methods
    }

    /// The pair of `method` with an omen whose modifiers are exactly `want`, when the
    /// player can use it.
    fn variant(&self, method: &str, want: &[OmenModifier]) -> Option<String> {
        self.e
            .omen_variants(method)
            .into_iter()
            .find(|(o, id)| o.modifiers == want && (self.allowed)(id))
            .map(|(_, id)| id.to_string())
    }

    fn side(&self, method: &str, on: OmenOn, affix: Affix) -> Option<String> {
        self.variant(method, &[OmenModifier::OnlyAffix { on, affix }])
    }

    /// `method` toward prefixes and toward suffixes (the method itself when no omen fits).
    fn toward(&self, method: &str, on: OmenOn) -> (String, String) {
        (
            self.side(method, on, Affix::Prefix)
                .unwrap_or_else(|| method.to_string()),
            self.side(method, on, Affix::Suffix)
                .unwrap_or_else(|| method.to_string()),
        )
    }

    /// Exalt the side that still misses a target mod; start over when neither side can.
    fn fill_directed(&self, exalt: &str) -> Step {
        let (p, s) = self.toward(exalt, OmenOn::Add);
        if_else(
            missing_free(Affix::Prefix),
            vec![use_(&p)],
            vec![if_else(
                missing_free(Affix::Suffix),
                vec![use_(&s)],
                vec![Step::Restart],
            )],
        )
    }

    /// Exalt toward a missing side with room, else annul an unwanted mod on a missing side
    /// that is full (with the side's annulment omen), else start over.
    fn clean_or_fill(&self, exalt: &str) -> Step {
        let (ep, es) = self.toward(exalt, OmenOn::Add);
        let (ap, as_) = self.toward(ids::ANNUL, OmenOn::Remove);
        if_else(
            missing_free(Affix::Prefix),
            vec![use_(&ep)],
            vec![if_else(
                missing_free(Affix::Suffix),
                vec![use_(&es)],
                vec![if_else(
                    missing_unwanted(Affix::Prefix),
                    vec![use_(&ap)],
                    vec![if_else(
                        missing_unwanted(Affix::Suffix),
                        vec![use_(&as_)],
                        vec![Step::Restart],
                    )],
                )],
            )],
        )
    }

    /// The item can still take every missing target mod: no side has more unwanted mods
    /// than its spare room.
    fn on_track(&self) -> Condition {
        let spare_p = self.rare.prefixes.saturating_sub(self.per_side[0]);
        let spare_s = self.rare.suffixes.saturating_sub(self.per_side[1]);
        Condition::All {
            of: vec![
                !Condition::UnwantedMods {
                    affix: Some(Affix::Prefix),
                    at_least: spare_p + 1,
                },
                !Condition::UnwantedMods {
                    affix: Some(Affix::Suffix),
                    at_least: spare_s + 1,
                },
            ],
        }
    }

    /// Transmute, augment, keep only with a target mod, regal (toward a missing side).
    fn magic_to_rare(&self) -> Vec<Step> {
        let mut steps = vec![use_(ids::TRANSMUTE), use_(ids::AUGMENT)];
        if self.n() > 1 {
            steps.push(restart_unless_target_mods(1));
        }
        let (rp, rs) = self.toward(ids::REGAL, OmenOn::Add);
        if rp != ids::REGAL || rs != ids::REGAL {
            steps.push(if_else(
                Condition::MissingTarget {
                    affix: Affix::Prefix,
                },
                vec![use_(&rp)],
                vec![use_(&rs)],
            ));
        } else {
            steps.push(use_(ids::REGAL));
        }
        steps
    }

    fn push(
        &mut self,
        id: String,
        name: String,
        needs: &[&str],
        steps: Vec<Step>,
        notes: Vec<&str>,
    ) {
        if let Some(missing) = needs.iter().find(|m| !self.has(m)) {
            self.skipped.push(Skipped {
                id,
                reason: format!("the data has no `{missing}`"),
            });
            return;
        }
        let mut notes: Vec<String> = notes.into_iter().map(String::from).collect();
        notes.push(NOTE_WEIGHTS.into());
        self.out.push(Candidate {
            id,
            strategy: Strategy {
                name: name.clone(),
                stop_on_hit: true,
                steps,
            },
            name,
            start: Item::normal(self.t.base.clone(), self.ilvl),
            base_price: self.base_price,
            notes,
        });
    }

    fn uses_omens(&self, steps: &[Step]) -> bool {
        Strategy {
            name: String::new(),
            stop_on_hit: true,
            steps: steps.to_vec(),
        }
        .methods()
        .iter()
        .any(|m| m.contains('+'))
    }

    // ----- templates -----

    fn transmute_regal_exalt(&mut self) {
        let s = Strategy::transmute_regal_exalt(1.min(self.n()), self.slots().saturating_sub(3));
        self.push(
            "transmute_regal_exalt".into(),
            s.name,
            &[ids::TRANSMUTE, ids::AUGMENT, ids::REGAL, ids::EXALT],
            s.steps,
            vec![],
        );
    }

    fn transmute_regal_exalt_omens(&mut self) {
        let mut steps = self.magic_to_rare();
        steps.push(Step::Repeat {
            steps: vec![self.fill_directed(ids::EXALT)],
            until: Condition::TargetHit,
            max_times: self.slots(),
        });
        if !self.uses_omens(&steps) {
            return;
        }
        self.push(
            "transmute_regal_exalt_omens".into(),
            "Transmute, augment, regal, exalts with side omens".into(),
            &[ids::TRANSMUTE, ids::AUGMENT, ids::REGAL, ids::EXALT],
            steps,
            vec![NOTE_OMEN],
        );
    }

    /// Essences (magic → rare with a guaranteed mod) that give a target mod on this base.
    fn magic_essences(&self) -> Vec<(&'a MethodDef, usize)> {
        let mut out = Vec::new();
        for m in self.data_methods() {
            let magic = m.requires.rarity.contains(&Rarity::Magic);
            let to_rare = m.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::SetRarity {
                        rarity: Rarity::Rare
                    }
                )
            });
            if !(magic && to_rare) {
                continue;
            }
            if let Some(def) = guaranteed(self.e, m, &self.tags)
                && let Some(r) = self
                    .t
                    .requirements
                    .iter()
                    .position(|r| meets(&self.tiers, def, r))
            {
                out.push((m, r));
            }
        }
        out
    }

    /// Share of the regular pool that meets requirement `r` (how hard it is to roll).
    fn pool_share(&self, r: &Requirement) -> f64 {
        let (mut hit, mut total) = (0.0, 0.0);
        for def in &self.e.data().mods {
            if rollable(def, &self.tags, self.ilvl, ModKind::Regular) {
                let w = def
                    .weights
                    .iter()
                    .find(|w| w.tag == "default" || self.tags.contains(&w.tag))
                    .map_or(0.0, |w| f64::from(w.weight));
                total += w;
                if meets(&self.tiers, def, r) {
                    hit += w;
                }
            }
        }
        if total > 0.0 { hit / total } else { 0.0 }
    }

    fn essences(&mut self) {
        let essences = self.magic_essences();
        for (m, _) in &essences {
            let s = Strategy::essence_spam(&m.id, self.slots().saturating_sub(2));
            self.push(
                format!("essence_spam:{}", m.id),
                format!("{} spam, then exalts", m.name),
                &[ids::TRANSMUTE, ids::EXALT],
                s.steps,
                vec![],
            );
            let steps = vec![
                use_(ids::TRANSMUTE),
                use_(&m.id),
                Step::Repeat {
                    steps: vec![self.fill_directed(ids::EXALT)],
                    until: Condition::TargetHit,
                    max_times: self.slots(),
                },
            ];
            if self.uses_omens(&steps) {
                self.push(
                    format!("essence_exalt_omens:{}", m.id),
                    format!("{}, then exalts with side omens", m.name),
                    &[ids::TRANSMUTE, ids::EXALT],
                    steps,
                    vec![NOTE_OMEN],
                );
            }
        }
        // Two stages: the essence for the hardest target mod it can give, then fill and
        // clean with annulments.
        let hardest = essences.iter().min_by(|a, b| {
            self.pool_share(&self.t.requirements[a.1])
                .total_cmp(&self.pool_share(&self.t.requirements[b.1]))
                .then_with(|| a.0.id.cmp(&b.0.id))
        });
        if let Some((m, _)) = hardest {
            let steps = vec![
                use_(ids::TRANSMUTE),
                use_(&m.id),
                Step::Repeat {
                    steps: vec![self.clean_or_fill(ids::EXALT)],
                    until: Condition::TargetHit,
                    max_times: 2 * self.slots(),
                },
            ];
            self.push(
                format!("two_stage_essence:{}", m.id),
                format!("{} for the hardest mod, then fill and clean", m.name),
                &[ids::TRANSMUTE, ids::EXALT, ids::ANNUL],
                steps,
                vec![NOTE_OMEN],
            );
        }
    }

    fn alchemy_annul_exalt(&mut self) {
        let steps = vec![
            use_(ids::ALCHEMY),
            Step::Repeat {
                steps: vec![
                    if_else(
                        Condition::UnwantedMods {
                            affix: None,
                            at_least: 1,
                        },
                        vec![use_(ids::ANNUL)],
                        Vec::new(),
                    ),
                    if_else(
                        Condition::Any {
                            of: vec![missing_free(Affix::Prefix), missing_free(Affix::Suffix)],
                        },
                        vec![use_(ids::EXALT)],
                        Vec::new(),
                    ),
                ],
                until: Condition::TargetHit,
                max_times: 2 * self.slots(),
            },
        ];
        self.push(
            "alchemy_annul_exalt".into(),
            "Alchemy, then annul unwanted mods and exalt".into(),
            &[ids::ALCHEMY, ids::ANNUL, ids::EXALT],
            steps,
            vec![],
        );
    }

    fn chaos(&mut self) {
        let max = 10 * self.slots();
        let s = Strategy::chaos_spam(max);
        self.push(
            "chaos_spam".into(),
            s.name,
            &[ids::ALCHEMY, ids::CHAOS],
            s.steps,
            vec![],
        );
        let whittling = [OmenModifier::RemoveLowestLevel];
        let in_data = self
            .e
            .omen_variants(ids::CHAOS)
            .into_iter()
            .find(|(o, _)| o.modifiers == whittling);
        if let Some((_, id)) = in_data
            && self.variant(ids::CHAOS, &whittling).is_none()
        {
            self.skipped.push(Skipped {
                id: "chaos_whittling".into(),
                reason: format!("`{id}` is not available or has no price"),
            });
        }
        if let Some(w) = self.variant(ids::CHAOS, &whittling) {
            self.push(
                "chaos_whittling".into(),
                "Alchemy, then chaos with Whittling".into(),
                &[ids::ALCHEMY],
                vec![
                    use_(ids::ALCHEMY),
                    Step::UseUntil {
                        method: w,
                        until: Condition::TargetHit,
                        max_uses: max,
                    },
                ],
                vec![NOTE_OMEN],
            );
        }
        let (cp, cs) = self.toward(ids::CHAOS, OmenOn::Remove);
        if cp != ids::CHAOS || cs != ids::CHAOS {
            let only = |a: Affix, other: Affix| Condition::All {
                of: vec![
                    Condition::UnwantedMods {
                        affix: Some(a),
                        at_least: 1,
                    },
                    !Condition::UnwantedMods {
                        affix: Some(other),
                        at_least: 1,
                    },
                ],
            };
            let body = if_else(
                only(Affix::Prefix, Affix::Suffix),
                vec![use_(&cp)],
                vec![if_else(
                    only(Affix::Suffix, Affix::Prefix),
                    vec![use_(&cs)],
                    vec![use_(ids::CHAOS)],
                )],
            );
            self.push(
                "chaos_erasure".into(),
                "Alchemy, then chaos with Erasure omens on the unwanted side".into(),
                &[ids::ALCHEMY, ids::CHAOS],
                vec![
                    use_(ids::ALCHEMY),
                    Step::Repeat {
                        steps: vec![body],
                        until: Condition::TargetHit,
                        max_times: max.min(crate::strategy::MAX_REPEAT),
                    },
                ],
                vec![NOTE_OMEN],
            );
        }
    }

    /// Perfect essences and alloys (rare: remove a random mod, add a guaranteed one) that give
    /// a target mod on this base.
    fn replacing(&self) -> Vec<(&'a MethodDef, usize, Affix, ModKind)> {
        let mut out = Vec::new();
        for m in self.data_methods() {
            let rare_only = m.requires.rarity == [Rarity::Rare];
            let removes = m
                .effects
                .iter()
                .any(|e| matches!(e, Effect::RemoveRandom { .. }));
            if !(rare_only && removes) {
                continue;
            }
            if let Some(def) = guaranteed(self.e, m, &self.tags)
                && let Some(r) = self
                    .t
                    .requirements
                    .iter()
                    .position(|r| meets(&self.tiers, def, r))
            {
                out.push((m, r, def.affix, def.kind));
            }
        }
        out
    }

    /// Target mods only an essence gives (no regular mod that rolls on the base meets the
    /// requirement), each with the first Perfect Essence (or alloy) that adds it.
    fn essence_only(&self) -> Vec<(usize, &'a MethodDef, Affix)> {
        let mut out: Vec<(usize, &'a MethodDef, Affix)> = Vec::new();
        for (m, r, affix, _) in self.replacing() {
            let rolls = self.e.data().mods.iter().any(|d| {
                rollable(d, &self.tags, self.ilvl, ModKind::Regular)
                    && meets(&self.tiers, d, &self.t.requirements[r])
            });
            if !rolls && !out.iter().any(|(x, ..)| *x == r) {
                out.push((r, m, affix));
            }
        }
        out
    }

    /// `body` guarded by the essence-only target mods: while one is missing and the item has
    /// an unwanted mod, its Perfect Essence (with the side's crystallisation omen when the
    /// side is full) instead.
    fn essence_guard(&self, body: Step) -> (Step, bool) {
        let only = self.essence_only();
        let guarded = !only.is_empty();
        let step = only.into_iter().fold(body, |body, (r, m, affix)| {
            let replace = match self.side(&m.id, OmenOn::Remove, affix) {
                Some(c) => if_else(
                    Condition::FreeAffix { affix },
                    vec![use_(&m.id)],
                    vec![use_(&c)],
                ),
                None => use_(&m.id),
            };
            // Only with an unwanted mod on the item: the essence removes a random removable
            // mod first (none on a base with only its fractured mod), likeliest the junk.
            if_else(
                Condition::All {
                    of: vec![
                        !Condition::HasMod {
                            requirement: self.t.requirements[r].clone(),
                        },
                        Condition::UnwantedMods {
                            affix: None,
                            at_least: 1,
                        },
                    ],
                },
                vec![replace],
                vec![body],
            )
        });
        (step, guarded)
    }

    fn perfect_essences(&mut self) {
        for (m, r, affix, kind) in self.replacing() {
            // With the side's crystallisation omen when the side is full, so the removal
            // makes room for the guaranteed mod.
            let crystal = self.side(&m.id, OmenOn::Remove, affix);
            let replace = match &crystal {
                Some(c) => if_else(
                    Condition::FreeAffix { affix },
                    vec![use_(&m.id)],
                    vec![use_(c)],
                ),
                None => use_(&m.id),
            };
            let req = self.t.requirements[r].clone();
            let steps = vec![
                use_(ids::ALCHEMY),
                Step::Repeat {
                    steps: vec![if_else(
                        !Condition::HasMod { requirement: req },
                        vec![replace],
                        vec![self.clean_or_fill(ids::EXALT)],
                    )],
                    until: Condition::TargetHit,
                    max_times: 2 * self.slots(),
                },
            ];
            let what = if kind == ModKind::Crafted {
                "alloy"
            } else {
                "perfect_essence"
            };
            self.push(
                format!("{what}_into_rare:{}", m.id),
                format!("Alchemy, {} for its mod, then fill and clean", m.name),
                &[ids::ALCHEMY, ids::EXALT, ids::ANNUL],
                steps,
                vec![NOTE_OMEN],
            );
        }
    }

    fn omen_annul_reexalt(&mut self) {
        let mut steps = self.magic_to_rare();
        steps.push(Step::Repeat {
            steps: vec![self.clean_or_fill(ids::EXALT)],
            until: Condition::TargetHit,
            max_times: 2 * self.slots(),
        });
        if !self.uses_omens(&steps) {
            return;
        }
        self.push(
            "omen_annul_reexalt".into(),
            "Regal, then annul unwanted mods and re-exalt with side omens".into(),
            &[
                ids::TRANSMUTE,
                ids::AUGMENT,
                ids::REGAL,
                ids::EXALT,
                ids::ANNUL,
            ],
            steps,
            vec![NOTE_OMEN],
        );
    }

    /// Exalted Orb variants with a minimum modifier level (Greater, Perfect).
    fn high_tier_exalts(&mut self) {
        let exalts: Vec<&MethodDef> = self
            .data_methods()
            .iter()
            .filter(|m| {
                m.id != ids::EXALT
                    && m.requires.rarity == [Rarity::Rare]
                    && matches!(
                        m.effects.as_slice(),
                        [Effect::AddRandom {
                            count: 1,
                            min_mod_level: 1..,
                            affix: None,
                            pool: ModKind::Regular,
                            ..
                        }]
                    )
            })
            .collect();
        for m in exalts {
            let mut steps = self.magic_to_rare();
            steps.push(Step::Repeat {
                steps: vec![self.fill_directed(&m.id)],
                until: Condition::TargetHit,
                max_times: self.slots(),
            });
            self.push(
                format!("high_tier_exalt:{}", m.id),
                format!("Regal, then {} slams toward missing sides", m.name),
                &[ids::TRANSMUTE, ids::AUGMENT, ids::REGAL],
                steps,
                vec![NOTE_OMEN],
            );
        }
    }

    /// Bones whose desecrated pool has a target mod: build the rest, then desecrate.
    fn desecration_finish(&mut self) {
        let wanted: Vec<usize> = (0..self.t.requirements.len())
            .filter(|&i| {
                self.e.data().mods.iter().any(|d| {
                    rollable(d, &self.tags, self.ilvl, ModKind::Desecrated)
                        && meets(&self.tiers, d, &self.t.requirements[i])
                })
            })
            .collect();
        // Bones revealing regular mods too reach every target mod: `desecrate_for` plans
        // those around the mod the player's item got from desecration.
        if wanted.is_empty() {
            return;
        }
        let bones: Vec<&MethodDef> = self
            .data_methods()
            .iter()
            .filter(|m| {
                m.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::AddRandom {
                            pool: ModKind::Desecrated,
                            ..
                        }
                    )
                })
            })
            .collect();
        let rest = self.n().saturating_sub(1);
        for bone in bones {
            let mut variants = vec![(bone.id.clone(), bone.name.clone())];
            for (o, id) in self.e.omen_variants(&bone.id) {
                variants.push((id.to_string(), format!("{} + {}", bone.name, o.name)));
            }
            for (id, name) in variants {
                let mut steps = self.magic_to_rare();
                if rest > 0 {
                    steps.push(Step::UseUntil {
                        method: ids::EXALT.into(),
                        until: Condition::TargetMods { at_least: rest },
                        max_uses: self.slots().saturating_sub(3),
                    });
                    steps.push(restart_unless_target_mods(rest));
                }
                steps.push(use_(&id));
                self.push(
                    format!("desecration_finish:{id}"),
                    format!("Regal and exalt, then {name}"),
                    &[ids::TRANSMUTE, ids::AUGMENT, ids::REGAL, ids::EXALT],
                    steps,
                    vec![NOTE_REVEAL, NOTE_OMEN],
                );
            }
        }
    }

    fn fracture_then_build(&mut self) {
        let Some(fracture) = self
            .data_methods()
            .iter()
            .find(|m| m.effects == [Effect::Fracture])
        else {
            return;
        };
        let steps = vec![
            use_(ids::ALCHEMY),
            restart_unless_target_mods(1),
            use_(&fracture.id),
            if_else(
                !Condition::TargetModFractured,
                vec![Step::Restart],
                Vec::new(),
            ),
            Step::Repeat {
                steps: vec![self.clean_or_fill(ids::EXALT)],
                until: Condition::TargetHit,
                max_times: 2 * self.slots(),
            },
        ];
        self.push(
            format!("fracture_then_build:{}", fracture.id),
            format!(
                "Alchemy, {} on a target mod, then fill and clean",
                fracture.name
            ),
            &[ids::ALCHEMY, ids::EXALT, ids::ANNUL],
            steps,
            vec![NOTE_OMEN],
        );
    }

    fn hinekora_slams(&mut self) {
        let Some(lock) = self
            .data_methods()
            .iter()
            .find(|m| m.effects == [Effect::Foresee])
        else {
            return;
        };
        let (ep, es) = self.toward(ids::EXALT, OmenOn::Add);
        let foresee = |first: &str| {
            let mut options = vec![first.to_string()];
            if first != ids::EXALT {
                options.push(ids::EXALT.to_string());
            }
            Step::Foresee {
                lock: lock.id.clone(),
                options,
                accept: self.on_track(),
                otherwise: vec![Step::Restart],
            }
        };
        let body = if_else(
            missing_free(Affix::Prefix),
            vec![foresee(&ep)],
            vec![if_else(
                missing_free(Affix::Suffix),
                vec![foresee(&es)],
                vec![Step::Restart],
            )],
        );
        let mut steps = self.magic_to_rare();
        steps.push(Step::Repeat {
            steps: vec![body],
            until: Condition::TargetHit,
            max_times: self.slots(),
        });
        self.push(
            format!("hinekora_slams:{}", lock.id),
            format!("Regal, then exalts previewed with {}", lock.name),
            &[ids::TRANSMUTE, ids::AUGMENT, ids::REGAL, ids::EXALT],
            steps,
            vec![NOTE_FORESEE, NOTE_OMEN],
        );
    }

    /// Bones that can desecrate this base at this item level, regular mods included.
    fn bones(&self) -> Vec<&'a MethodDef> {
        self.data_methods()
            .iter()
            .filter(|m| {
                m.requires.rarity.contains(&Rarity::Rare)
                    && (m.requires.any_tag.is_empty()
                        || m.requires.any_tag.iter().any(|t| self.tags.contains(t)))
                    && m.requires.max_item_level.is_none_or(|l| self.ilvl <= l)
                    && m.effects.iter().any(|e| {
                        matches!(
                            e,
                            Effect::AddRandom {
                                pool: ModKind::Desecrated,
                                with_regular: true,
                                ..
                            }
                        )
                    })
            })
            .collect()
    }

    /// One loop step that builds every other target mod with `exalt` (side omens, clean with
    /// annulments) and, once only requirement `d` is missing, desecrates for it on its side
    /// (necromancy omen), clearing a failed desecration with an Omen of Light first.
    fn build_then_desecrate(&self, exalt: &str, bone: &str, d: usize) -> Option<Step> {
        let req = self.t.requirements[d].clone();
        let side = self.e.group_affix(&req.group)?;
        let toward = self
            .side(bone, OmenOn::Add, side)
            .unwrap_or(bone.to_string());
        let (ap, as_) = self.toward(ids::ANNUL, OmenOn::Remove);
        let annul_side = if side == Affix::Prefix { ap } else { as_ };
        let light = self.variant(
            ids::ANNUL,
            &[OmenModifier::RemoveOnlyKind {
                kind: ModKind::Desecrated,
            }],
        )?;
        let desecrate = if_else(
            Condition::HasDesecrated,
            vec![use_(&light)],
            vec![if_else(
                Condition::FreeAffix { affix: side },
                vec![use_(&toward)],
                vec![if_else(
                    Condition::UnwantedMods {
                        affix: Some(side),
                        at_least: 1,
                    },
                    vec![use_(&annul_side)],
                    vec![Step::Restart],
                )],
            )],
        );
        Some(if_else(
            Condition::All {
                of: vec![
                    Condition::TargetMods {
                        at_least: self.n().saturating_sub(1),
                    },
                    !Condition::HasMod { requirement: req },
                ],
            },
            vec![desecrate],
            vec![self.clean_or_fill(exalt)],
        ))
    }

    /// Exalt-like methods worth building with: the Exalted Orb and its Greater/Perfect
    /// versions.
    fn exalts(&self) -> Vec<&'a MethodDef> {
        self.data_methods()
            .iter()
            .filter(|m| {
                m.id == ids::EXALT
                    || (m.requires.rarity == [Rarity::Rare]
                        && matches!(
                            m.effects.as_slice(),
                            [Effect::AddRandom {
                                count: 1,
                                affix: None,
                                pool: ModKind::Regular,
                                ..
                            }]
                        ))
            })
            .collect()
    }

    /// From a normal base: regal, then build the other target mods and desecrate for
    /// requirement `d` (the player's item got it from desecration).
    fn desecrate_for(&mut self, d: usize, start: Option<(&Item, f64)>) {
        let bones = self.bones();
        let exalts = self.exalts();
        for bone in &bones {
            for exalt in &exalts {
                let Some(body) = self.build_then_desecrate(&exalt.id, &bone.id, d) else {
                    continue;
                };
                let (body, guarded) = self.essence_guard(body);
                let mut steps = match start {
                    Some(_) => Vec::new(),
                    None => self.magic_to_rare(),
                };
                steps.push(Step::Repeat {
                    steps: vec![body],
                    until: Condition::TargetHit,
                    max_times: crate::strategy::MAX_REPEAT,
                });
                let (prefix, from) = match start {
                    Some(_) => ("fractured_desecrate", "Fractured base"),
                    None => ("desecrate_for", "Regal"),
                };
                let id = format!("{prefix}:{}:{}", exalt.id, bone.id);
                let name = format!(
                    "{from}, build with {} (side omens), then {} for the desecrated mod",
                    exalt.name, bone.name
                );
                let mut notes = vec![NOTE_DESECRATE, NOTE_REVEAL, NOTE_OMEN];
                if start.is_some() {
                    notes.insert(0, NOTE_FRACTURED_BASE);
                }
                if guarded {
                    notes.push(NOTE_ESSENCE_ONLY);
                }
                let needs: &[&str] = match start {
                    Some(_) => &[ids::ANNUL],
                    None => &[ids::TRANSMUTE, ids::AUGMENT, ids::REGAL, ids::ANNUL],
                };
                self.push(id.clone(), name, needs, steps, notes);
                if let (Some((item, price)), Some(c)) = (start, self.out.last_mut())
                    && c.id == id
                {
                    c.start = item.clone();
                    c.base_price = price;
                }
            }
        }
    }

    /// A rare base with only requirement `f`'s mod, fractured (the cheapest tier that meets
    /// it at this item level).
    fn fractured_base(&self, f: usize) -> Option<Item> {
        fractured_start(self.e, self.t, self.ilvl, f)
    }

    /// Plans from a bought base with the fractured target mod: fill and clean with each
    /// exalt, and desecrate for requirement `d` when there is one.
    fn finish_fractured(&mut self, start: &Item, price: f64, d: Option<usize>) {
        for exalt in self.exalts() {
            let id = format!("fractured_finish:{}", exalt.id);
            let (body, guarded) = self.essence_guard(self.clean_or_fill(&exalt.id));
            let mut notes = vec![NOTE_FRACTURED_BASE, NOTE_OMEN];
            if guarded {
                notes.push(NOTE_ESSENCE_ONLY);
            }
            self.push(
                id.clone(),
                format!(
                    "Fractured base, then {} (side omens) and annulments",
                    exalt.name
                ),
                &[ids::ANNUL],
                vec![Step::Repeat {
                    steps: vec![body],
                    until: Condition::TargetHit,
                    max_times: crate::strategy::MAX_REPEAT,
                }],
                notes,
            );
            if let Some(c) = self.out.last_mut()
                && c.id == id
            {
                c.start = start.clone();
                c.base_price = price;
            }
        }
        if let Some(d) = d {
            self.desecrate_for(d, Some((start, price)));
        }
    }

    fn buy_partial(&mut self, i: usize, offer: &PartialBase) {
        let label = offer
            .label
            .clone()
            .unwrap_or_else(|| format!("partial base #{}", i + 1));
        let id = format!("buy_partial:{i}");
        if offer.item.base != self.t.base {
            self.skipped.push(Skipped {
                id,
                reason: format!("{label} is a `{}`", offer.item.base),
            });
            return;
        }
        let steps = vec![
            use_(ids::REGAL),
            Step::Repeat {
                steps: vec![self.clean_or_fill(ids::EXALT)],
                until: Condition::TargetHit,
                max_times: 2 * self.slots(),
            },
        ];
        if let Some(missing) = [ids::EXALT, ids::ANNUL].iter().find(|m| !self.has(m)) {
            self.skipped.push(Skipped {
                id,
                reason: format!("the data has no `{missing}`"),
            });
            return;
        }
        self.out.push(Candidate {
            id,
            name: format!("Buy {label}, then fill and clean"),
            strategy: Strategy {
                name: format!("Buy {label}, then fill and clean"),
                stop_on_hit: true,
                steps,
            },
            start: offer.item.clone(),
            base_price: offer.price,
            notes: vec![
                format!(
                    "Starting over means buying another {label} at {:.2}.",
                    offer.price
                ),
                NOTE_OMEN.into(),
                NOTE_WEIGHTS.into(),
            ],
        });
    }
}
