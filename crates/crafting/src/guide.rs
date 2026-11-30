//! Readable crafting steps, generated from the same strategy tree that was priced.

use std::fmt::Write as _;

use crate::data::Affix;
use crate::engine::{Engine, Error};
use crate::strategy::{Condition, Step, Strategy};
use crate::target::{Item, Requirement, Target};

impl Engine {
    /// The strategy as numbered steps with its decision points, for the player.
    pub fn guide(
        &self,
        strategy: &Strategy,
        target: &Target,
        start: &Item,
    ) -> Result<String, Error> {
        if target.base != start.base {
            return Err(Error::InvalidItem(format!(
                "the target is a `{}`, the item a `{}`",
                target.base, start.base
            )));
        }
        let base = &self.data().bases[self.base(&target.base)?];
        let mut out = String::new();
        let _ = writeln!(out, "Guide: {}", strategy.name);
        let _ = writeln!(
            out,
            "Target: {}, item level {}",
            base.name, start.item_level
        );
        for r in &target.requirements {
            let _ = writeln!(out, "  - {}", self.label(r)?);
        }
        if strategy.stop_on_hit {
            out.push_str("Stop as soon as the item has every target mod.\n");
        }
        out.push_str("Skip a step when its currency can't be used on the item.\n\n");
        self.steps(&strategy.steps, "", 0, 0, &mut out)?;
        out.push_str("If the steps run out before the item has every target mod, start over with a new base.\n");
        Ok(out)
    }

    /// Writes `steps` numbered `{prefix}{start + 1}.` onwards.
    fn steps(
        &self,
        steps: &[Step],
        prefix: &str,
        start: usize,
        depth: usize,
        out: &mut String,
    ) -> Result<(), Error> {
        let indent = "   ".repeat(depth);
        for (i, step) in steps.iter().enumerate() {
            let num = format!("{prefix}{}.", start + i + 1);
            match step {
                Step::Use { method } => {
                    let _ = writeln!(out, "{indent}{num} Use {}.", self.method_name(method)?);
                }
                Step::UseUntil {
                    method,
                    until,
                    max_uses,
                } => {
                    let times = if *max_uses == 1 { "time" } else { "times" };
                    let _ = writeln!(
                        out,
                        "{indent}{num} Use {} until {} (at most {max_uses} {times}).",
                        self.method_name(method)?,
                        self.condition(until)?
                    );
                }
                Step::If {
                    condition,
                    then,
                    otherwise,
                } => {
                    let _ = writeln!(out, "{indent}{num} If {}:", self.condition(condition)?);
                    self.steps(then, &num, 0, depth + 1, out)?;
                    if !otherwise.is_empty() {
                        let _ = writeln!(out, "{indent}   Otherwise:");
                        // Numbering continues after the `then` branch.
                        self.steps(otherwise, &num, then.len(), depth + 1, out)?;
                    }
                }
                Step::Repeat {
                    steps,
                    until,
                    max_times,
                } => {
                    let times = if *max_times == 1 { "time" } else { "times" };
                    let _ = writeln!(
                        out,
                        "{indent}{num} Repeat until {} (at most {max_times} {times}):",
                        self.condition(until)?
                    );
                    self.steps(steps, &num, 0, depth + 1, out)?;
                }
                Step::Foresee {
                    lock,
                    options,
                    accept,
                    otherwise,
                } => {
                    let names = options
                        .iter()
                        .map(|m| self.method_name(m))
                        .collect::<Result<Vec<_>, _>>()?;
                    let _ = writeln!(
                        out,
                        "{indent}{num} Use {}, then preview {}: apply the first whose result leaves {}.",
                        self.method_name(lock)?,
                        names.join(", then "),
                        self.condition(accept)?
                    );
                    if !otherwise.is_empty() {
                        let _ = writeln!(out, "{indent}   If no preview is good enough:");
                        self.steps(otherwise, &num, 0, depth + 1, out)?;
                    }
                }
                Step::Restart => {
                    let _ = writeln!(out, "{indent}{num} Start over with a new base.");
                }
                Step::Stop => {
                    let _ = writeln!(out, "{indent}{num} Stop here.");
                }
            }
        }
        Ok(())
    }

    fn method_name(&self, id: &str) -> Result<&str, Error> {
        Ok(&self.methods()[self.method(id)?].name)
    }

    fn condition(&self, c: &Condition) -> Result<String, Error> {
        Ok(match c {
            Condition::TargetHit => "the item has every target mod".into(),
            Condition::TargetMods { at_least } => {
                format!("the item has at least {at_least} of the target mods")
            }
            Condition::HasMod { requirement } => {
                format!("the item has {}", self.label(requirement)?)
            }
            Condition::FreeAffix { affix } => format!("the item has a free {}", affix_word(*affix)),
            Condition::MissingTarget { affix } => {
                format!("a target {} is still missing", affix_word(*affix))
            }
            Condition::UnwantedMods { affix, at_least } => {
                let what = affix.map_or("mod", affix_word);
                let s = if *at_least == 1 { "" } else { "s" };
                format!("the item has at least {at_least} unwanted {what}{s}")
            }
            Condition::TargetModFractured => "a target mod is fractured".into(),
            Condition::HasDesecrated => "the item has a desecrated mod".into(),
            Condition::Not { condition } => match condition.as_ref() {
                Condition::TargetHit => "the item is missing a target mod".into(),
                Condition::TargetMods { at_least } => {
                    format!("the item has fewer than {at_least} of the target mods")
                }
                Condition::HasMod { requirement } => {
                    format!("the item doesn't have {}", self.label(requirement)?)
                }
                Condition::FreeAffix { affix } => {
                    format!("the item has no free {}", affix_word(*affix))
                }
                Condition::MissingTarget { affix } => {
                    format!("every target {} is on the item", affix_word(*affix))
                }
                Condition::UnwantedMods { affix, at_least } => {
                    let what = affix.map_or("mod", affix_word);
                    format!("the item has fewer than {at_least} unwanted {what}s")
                }
                Condition::TargetModFractured => "no target mod is fractured".into(),
                Condition::HasDesecrated => "the item has no desecrated mod".into(),
                other => format!("not ({})", self.condition(other)?),
            },
            Condition::All { of } => self.join(of, " and ")?,
            Condition::Any { of } => self.join(of, " or ")?,
        })
    }

    fn join(&self, of: &[Condition], sep: &str) -> Result<String, Error> {
        let parts = of
            .iter()
            .map(|c| self.condition(c))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(format!("({})", parts.join(sep)))
    }

    /// `+# to maximum Life (tier 1-2, at least 80)`.
    pub fn label(&self, r: &Requirement) -> Result<String, Error> {
        let mut text = match &r.label {
            Some(l) => l.clone(),
            None => {
                // Text of the best single-group mod of the group, else any mod of it.
                let mods = &self.data().mods;
                let best = mods
                    .iter()
                    .filter(|m| m.groups.contains(&r.group))
                    .min_by_key(|m| (m.groups.len() > 1, m.tier))
                    .ok_or_else(|| Error::Unknown {
                        kind: "mod group",
                        id: r.group.clone(),
                    })?;
                best.text.clone()
            }
        };
        let mut notes = Vec::new();
        match r.max_tier {
            Some(1) => notes.push("tier 1".to_string()),
            Some(t) => notes.push(format!("tier 1-{t}")),
            None => {}
        }
        if let Some(v) = r.min_value {
            match &r.stat {
                Some(stat) => notes.push(format!("{stat} at least {v}")),
                None => notes.push(format!("at least {v}")),
            }
        }
        if !notes.is_empty() {
            let _ = write!(text, " ({})", notes.join(", "));
        }
        Ok(text)
    }
}

fn affix_word(a: Affix) -> &'static str {
    a.label()
}
