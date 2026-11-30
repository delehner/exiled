//! Crafting strategies: what to use, in which order, and when to stop or start over.
//!
//! A strategy is a tree of [`Step`]s, serialisable like the data. The engine evaluates it
//! (exactly or by simulation) and [`crate::guide`] turns the same tree into readable steps,
//! so the guide always matches what was priced.
//!
//! One *attempt* runs the steps once on a fresh copy of the starting item. It succeeds when
//! the item meets the target; [`Step::Restart`] or reaching the end without the target is a
//! failed attempt, and the next one starts from a new base.

use serde::{Deserialize, Serialize};

use crate::data::Affix;
use crate::target::Requirement;

/// Method ids the built-in strategies use. Data that wants them must use these ids.
pub mod ids {
    pub const TRANSMUTE: &str = "transmute";
    pub const AUGMENT: &str = "augment";
    pub const REGAL: &str = "regal";
    pub const EXALT: &str = "exalt";
    pub const ALCHEMY: &str = "alchemy";
    pub const CHAOS: &str = "chaos";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strategy {
    pub name: String,
    /// Stop as soon as the item meets the target, wherever the attempt is.
    #[serde(default = "yes")]
    pub stop_on_hit: bool,
    pub steps: Vec<Step>,
}

fn yes() -> bool {
    true
}

/// One instruction. A method that can't be used on the item at that point is skipped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// Use a method once.
    Use { method: String },
    /// Use a method until `until` holds, at most `max_uses` times (or until it can't be used).
    UseUntil {
        method: String,
        until: Condition,
        max_uses: u32,
    },
    /// A decision point.
    If {
        condition: Condition,
        then: Vec<Step>,
        #[serde(default)]
        otherwise: Vec<Step>,
    },
    /// Give up on this item; the next attempt starts from a new base.
    Restart,
    /// End the attempt here (success only if the target is met).
    Stop,
}

/// Something checked on the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "if", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// Every requirement of the target is met.
    TargetHit,
    /// At least this many of the target's requirements are met.
    TargetMods {
        at_least: u32,
    },
    /// The item has a mod meeting this requirement (need not be in the target).
    HasMod {
        requirement: Requirement,
    },
    /// The item has room for one more mod of this affix at its current rarity.
    FreeAffix {
        affix: Affix,
    },
    Not {
        condition: Box<Condition>,
    },
    All {
        of: Vec<Condition>,
    },
    Any {
        of: Vec<Condition>,
    },
}

impl std::ops::Not for Condition {
    type Output = Condition;

    fn not(self) -> Condition {
        Condition::Not {
            condition: Box::new(self),
        }
    }
}

impl Strategy {
    /// Every method id the strategy uses, in order of first use.
    pub fn methods(&self) -> Vec<&str> {
        fn walk<'a>(steps: &'a [Step], out: &mut Vec<&'a str>) {
            for step in steps {
                match step {
                    Step::Use { method } | Step::UseUntil { method, .. } => {
                        if !out.contains(&method.as_str()) {
                            out.push(method);
                        }
                    }
                    Step::If {
                        then, otherwise, ..
                    } => {
                        walk(then, out);
                        walk(otherwise, out);
                    }
                    Step::Restart | Step::Stop => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.steps, &mut out);
        out
    }

    /// Transmute and augment; keep the item only if it has at least `keep_at_least` target
    /// mods, then regal and exalt (up to `exalts` times) until the target is met.
    pub fn transmute_regal_exalt(keep_at_least: u32, exalts: u32) -> Self {
        Self {
            name: "Transmute, augment, regal, exalt".into(),
            stop_on_hit: true,
            steps: vec![
                Step::Use {
                    method: ids::TRANSMUTE.into(),
                },
                Step::Use {
                    method: ids::AUGMENT.into(),
                },
                Step::If {
                    condition: !Condition::TargetMods {
                        at_least: keep_at_least,
                    },
                    then: vec![Step::Restart],
                    otherwise: Vec::new(),
                },
                Step::Use {
                    method: ids::REGAL.into(),
                },
                Step::UseUntil {
                    method: ids::EXALT.into(),
                    until: Condition::TargetHit,
                    max_uses: exalts,
                },
            ],
        }
    }

    /// Transmute, then `essence` (magic to rare with its guaranteed mod), then exalt up to
    /// `exalts` times; a new base for every miss.
    pub fn essence_spam(essence: &str, exalts: u32) -> Self {
        Self {
            name: "Essence spam".into(),
            stop_on_hit: true,
            steps: vec![
                Step::Use {
                    method: ids::TRANSMUTE.into(),
                },
                Step::Use {
                    method: essence.into(),
                },
                Step::UseUntil {
                    method: ids::EXALT.into(),
                    until: Condition::TargetHit,
                    max_uses: exalts,
                },
            ],
        }
    }

    /// Alchemy, then chaos until the target is met, at most `chaos` times.
    pub fn chaos_spam(chaos: u32) -> Self {
        Self {
            name: "Chaos spam".into(),
            stop_on_hit: true,
            steps: vec![
                Step::Use {
                    method: ids::ALCHEMY.into(),
                },
                Step::UseUntil {
                    method: ids::CHAOS.into(),
                    until: Condition::TargetHit,
                    max_uses: chaos,
                },
            ],
        }
    }
}

/// Flat form of a strategy that the evaluators walk: forward jumps only, so an attempt is a
/// finite tree (loops are bounded by `max_uses`).
#[derive(Debug, Clone)]
pub(crate) enum Instr {
    Use(usize),
    UseUntil {
        method: usize,
        until: CondC,
        max_uses: u32,
    },
    JumpUnless {
        condition: CondC,
        to: usize,
    },
    Jump(usize),
    Restart,
    Stop,
}

/// [`Condition`] with requirements resolved to indices into the program's requirement list.
#[derive(Debug, Clone)]
pub(crate) enum CondC {
    TargetHit,
    TargetMods(u32),
    HasMod(usize),
    FreeAffix(Affix),
    Not(Box<CondC>),
    All(Vec<CondC>),
    Any(Vec<CondC>),
}

/// Compiles steps; `method` and `requirement` resolve names to indices.
pub(crate) fn compile<E>(
    steps: &[Step],
    method: &mut impl FnMut(&str) -> Result<usize, E>,
    requirement: &mut impl FnMut(&Requirement) -> Result<usize, E>,
) -> Result<Vec<Instr>, E> {
    let mut out = Vec::new();
    emit(steps, &mut out, method, requirement)?;
    Ok(out)
}

fn emit<E>(
    steps: &[Step],
    out: &mut Vec<Instr>,
    method: &mut impl FnMut(&str) -> Result<usize, E>,
    requirement: &mut impl FnMut(&Requirement) -> Result<usize, E>,
) -> Result<(), E> {
    for step in steps {
        match step {
            Step::Use { method: m } => out.push(Instr::Use(method(m)?)),
            Step::UseUntil {
                method: m,
                until,
                max_uses,
            } => out.push(Instr::UseUntil {
                method: method(m)?,
                until: cond(until, requirement)?,
                max_uses: *max_uses,
            }),
            Step::If {
                condition,
                then,
                otherwise,
            } => {
                let c = cond(condition, requirement)?;
                let jump_unless = out.len();
                out.push(Instr::JumpUnless {
                    condition: c,
                    to: usize::MAX,
                });
                emit(then, out, method, requirement)?;
                let jump_end = out.len();
                out.push(Instr::Jump(usize::MAX));
                let else_start = out.len();
                emit(otherwise, out, method, requirement)?;
                let end = out.len();
                if let Instr::JumpUnless { to, .. } = &mut out[jump_unless] {
                    *to = else_start;
                }
                out[jump_end] = Instr::Jump(end);
            }
            Step::Restart => out.push(Instr::Restart),
            Step::Stop => out.push(Instr::Stop),
        }
    }
    Ok(())
}

fn cond<E>(
    c: &Condition,
    requirement: &mut impl FnMut(&Requirement) -> Result<usize, E>,
) -> Result<CondC, E> {
    Ok(match c {
        Condition::TargetHit => CondC::TargetHit,
        Condition::TargetMods { at_least } => CondC::TargetMods(*at_least),
        Condition::HasMod { requirement: r } => CondC::HasMod(requirement(r)?),
        Condition::FreeAffix { affix } => CondC::FreeAffix(*affix),
        Condition::Not { condition } => CondC::Not(Box::new(cond(condition, requirement)?)),
        Condition::All { of } => CondC::All(
            of.iter()
                .map(|c| cond(c, requirement))
                .collect::<Result<_, _>>()?,
        ),
        Condition::Any { of } => CondC::Any(
            of.iter()
                .map(|c| cond(c, requirement))
                .collect::<Result<_, _>>()?,
        ),
    })
}
