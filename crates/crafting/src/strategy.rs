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
use crate::engine::Error;
use crate::target::Requirement;

/// Most iterations a [`Step::Repeat`] may ask for (it is unrolled for the evaluators).
pub const MAX_REPEAT: u32 = 64;

/// Most instructions a compiled strategy may have: nested `repeat`s multiply, so the limit
/// is checked while unrolling, before memory grows.
pub const MAX_INSTRUCTIONS: usize = 50_000;

fn too_long() -> Error {
    Error::InvalidStrategy(format!(
        "more than {MAX_INSTRUCTIONS} steps once repeats are unrolled"
    ))
}

/// Method ids the built-in strategies use. Data that wants them must use these ids.
pub mod ids {
    pub const TRANSMUTE: &str = "transmute";
    pub const AUGMENT: &str = "augment";
    pub const REGAL: &str = "regal";
    pub const EXALT: &str = "exalt";
    pub const ALCHEMY: &str = "alchemy";
    pub const CHAOS: &str = "chaos";
    pub const ANNUL: &str = "annul";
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
    /// Run `steps` again and again while `until` does not hold, at most `max_times` times
    /// (at most [`MAX_REPEAT`]).
    Repeat {
        steps: Vec<Step>,
        until: Condition,
        max_times: u32,
    },
    /// Foresight (Hinekora's Lock): use `lock` (a method whose only effect is `foresee`),
    /// preview what each of `options` would do, and apply the first whose outcome meets
    /// `accept` (paying only for that one). Previews of different currencies are taken as
    /// independent. When none is accepted the item is unchanged and `otherwise` runs.
    Foresee {
        lock: String,
        options: Vec<String>,
        accept: Condition,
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
    /// A target requirement on this side (prefix or suffix) is not met yet.
    MissingTarget {
        affix: Affix,
    },
    /// At least this many removable (not fractured) mods meet no target requirement
    /// (of `affix` only, when set).
    UnwantedMods {
        #[serde(default)]
        affix: Option<Affix>,
        at_least: u32,
    },
    /// A fractured mod meets a target requirement.
    TargetModFractured,
    /// The item has a desecrated mod (so it can't be desecrated again).
    HasDesecrated,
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
                    Step::Repeat { steps, .. } => walk(steps, out),
                    Step::Foresee {
                        lock,
                        options,
                        otherwise,
                        ..
                    } => {
                        for m in std::iter::once(lock).chain(options) {
                            if !out.contains(&m.as_str()) {
                                out.push(m);
                            }
                        }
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
    /// Accepted: continue at the next instruction; none accepted: at `otherwise`.
    Foresee {
        lock: usize,
        options: Vec<usize>,
        accept: CondC,
        otherwise: usize,
    },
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
    MissingTarget(Affix),
    UnwantedMods(Option<Affix>, u32),
    TargetModFractured,
    HasDesecrated,
    Not(Box<CondC>),
    All(Vec<CondC>),
    Any(Vec<CondC>),
}

/// Compiles steps; `method` and `requirement` resolve names to indices. Also, for every
/// instruction, the number of the step it came from: steps are
/// numbered in pre-order (a step, then what is under it), the numbering `flow` uses.
pub(crate) fn compile_with_nodes(
    steps: &[Step],
    method: &mut impl FnMut(&str) -> Result<usize, Error>,
    requirement: &mut impl FnMut(&Requirement) -> Result<usize, Error>,
) -> Result<(Vec<Instr>, Vec<u32>), Error> {
    let mut out = Out::default();
    let mut counter = 0;
    emit(steps, &mut out, &mut counter, method, requirement)?;
    Ok((out.instrs, out.nodes))
}

#[derive(Default)]
struct Out {
    instrs: Vec<Instr>,
    nodes: Vec<u32>,
}

impl Out {
    fn len(&self) -> usize {
        self.instrs.len()
    }

    fn push(&mut self, node: u32, instr: Instr) {
        self.instrs.push(instr);
        self.nodes.push(node);
    }
}

/// How many steps `steps` holds, nested ones included.
pub(crate) fn node_count(steps: &[Step]) -> u32 {
    steps
        .iter()
        .map(|s| {
            1 + match s {
                Step::If {
                    then, otherwise, ..
                } => node_count(then) + node_count(otherwise),
                Step::Repeat { steps, .. } => node_count(steps),
                Step::Foresee { otherwise, .. } => node_count(otherwise),
                _ => 0,
            }
        })
        .sum()
}

fn emit(
    steps: &[Step],
    out: &mut Out,
    counter: &mut u32,
    method: &mut impl FnMut(&str) -> Result<usize, Error>,
    requirement: &mut impl FnMut(&Requirement) -> Result<usize, Error>,
) -> Result<(), Error> {
    for step in steps {
        if out.len() > MAX_INSTRUCTIONS {
            return Err(too_long());
        }
        let id = *counter;
        *counter += 1;
        match step {
            Step::Use { method: m } => out.push(id, Instr::Use(method(m)?)),
            Step::UseUntil {
                method: m,
                until,
                max_uses,
            } => out.push(
                id,
                Instr::UseUntil {
                    method: method(m)?,
                    until: cond(until, requirement)?,
                    max_uses: *max_uses,
                },
            ),
            Step::If {
                condition,
                then,
                otherwise,
            } => {
                let c = cond(condition, requirement)?;
                let jump_unless = out.len();
                out.push(
                    id,
                    Instr::JumpUnless {
                        condition: c,
                        to: usize::MAX,
                    },
                );
                emit(then, out, counter, method, requirement)?;
                let jump_end = out.len();
                out.push(id, Instr::Jump(usize::MAX));
                let else_start = out.len();
                emit(otherwise, out, counter, method, requirement)?;
                let end = out.len();
                if let Instr::JumpUnless { to, .. } = &mut out.instrs[jump_unless] {
                    *to = else_start;
                }
                out.instrs[jump_end] = Instr::Jump(end);
            }
            Step::Repeat {
                steps,
                until,
                max_times,
            } => {
                if *max_times > MAX_REPEAT {
                    return Err(Error::InvalidStrategy(format!(
                        "repeat max_times {max_times} (at most {MAX_REPEAT})"
                    )));
                }
                let exit = CondC::Not(Box::new(cond(until, requirement)?));
                let mut exits = Vec::new();
                let inner = *counter;
                for _ in 0..*max_times {
                    if out.len() > MAX_INSTRUCTIONS {
                        return Err(too_long());
                    }
                    exits.push(out.len());
                    out.push(
                        id,
                        Instr::JumpUnless {
                            condition: exit.clone(),
                            to: usize::MAX,
                        },
                    );
                    *counter = inner;
                    emit(steps, out, counter, method, requirement)?;
                }
                *counter = inner + node_count(steps);
                let end = out.len();
                for i in exits {
                    if let Instr::JumpUnless { to, .. } = &mut out.instrs[i] {
                        *to = end;
                    }
                }
            }
            Step::Foresee {
                lock,
                options,
                accept,
                otherwise,
            } => {
                if options.is_empty() {
                    return Err(Error::InvalidStrategy("foresee without options".into()));
                }
                let at = out.len();
                out.push(
                    id,
                    Instr::Foresee {
                        lock: method(lock)?,
                        options: options
                            .iter()
                            .map(|m| method(m))
                            .collect::<Result<_, _>>()?,
                        accept: cond(accept, requirement)?,
                        otherwise: usize::MAX,
                    },
                );
                let jump_end = out.len();
                out.push(id, Instr::Jump(usize::MAX));
                let other = out.len();
                emit(otherwise, out, counter, method, requirement)?;
                let end = out.len();
                if let Instr::Foresee { otherwise, .. } = &mut out.instrs[at] {
                    *otherwise = other;
                }
                out.instrs[jump_end] = Instr::Jump(end);
            }
            Step::Restart => out.push(id, Instr::Restart),
            Step::Stop => out.push(id, Instr::Stop),
        }
    }
    Ok(())
}

fn cond(
    c: &Condition,
    requirement: &mut impl FnMut(&Requirement) -> Result<usize, Error>,
) -> Result<CondC, Error> {
    Ok(match c {
        Condition::TargetHit => CondC::TargetHit,
        Condition::TargetMods { at_least } => CondC::TargetMods(*at_least),
        Condition::HasMod { requirement: r } => CondC::HasMod(requirement(r)?),
        Condition::FreeAffix { affix } => CondC::FreeAffix(*affix),
        Condition::MissingTarget { affix } => CondC::MissingTarget(*affix),
        Condition::UnwantedMods { affix, at_least } => CondC::UnwantedMods(*affix, *at_least),
        Condition::TargetModFractured => CondC::TargetModFractured,
        Condition::HasDesecrated => CondC::HasDesecrated,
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
