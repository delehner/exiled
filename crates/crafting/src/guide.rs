//! Readable crafting steps, generated from the same strategy tree that was priced.

use std::fmt::Write as _;

use domain::Text;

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
                let what = if *at_least == 1 {
                    what.to_string()
                } else {
                    plural_word(what)
                };
                format!("the item has at least {at_least} unwanted {what}")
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
                    let what = plural_word(affix.map_or("mod", affix_word));
                    format!("the item has fewer than {at_least} unwanted {what}")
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
        // A broadened slot carries its own wording; tiers and values belong to each member.
        if r.is_broad() && r.label.is_some() {
            return Ok(text);
        }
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

/// "mod" → "mods", "prefix" → "prefixes".
fn plural_word(word: &str) -> String {
    if word.ends_with('x') {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}

/// The code of an affix word (`rust.affix_prefix`), or of "mod".
fn affix_text(a: Option<Affix>) -> Text {
    Text::new(
        match a {
            Some(Affix::Prefix) => "affix_prefix",
            Some(Affix::Suffix) => "affix_suffix",
            None => "affix_mod",
        },
        &[],
    )
}

impl Engine {
    /// [`Engine::guide`] as codes for the overlay's language: one text per non-empty line,
    /// in the same order. Currency, mod and strategy names stay as the data has them.
    pub fn guide_texts(
        &self,
        strategy: &Strategy,
        name: Text,
        target: &Target,
        start: &Item,
    ) -> Result<Vec<Text>, Error> {
        let base = &self.data().bases[self.base(&target.base)?];
        let mut out = vec![
            Text::new("craft_guide_title", &[]).with("name", name),
            Text::new(
                "craft_guide_target",
                &[
                    ("base", base.name.clone()),
                    ("level", start.item_level.to_string()),
                ],
            ),
        ];
        for r in &target.requirements {
            out.push(Text::new("craft_guide_requirement", &[]).with("mod", self.label_text(r)?));
        }
        if strategy.stop_on_hit {
            out.push(Text::new("craft_guide_stop_on_hit", &[]));
        }
        out.push(Text::new("craft_guide_skip", &[]));
        self.step_texts(&strategy.steps, "", 0, 0, &mut out)?;
        out.push(Text::new("craft_guide_run_out", &[]));
        Ok(out)
    }

    fn step_texts(
        &self,
        steps: &[Step],
        prefix: &str,
        start: usize,
        depth: usize,
        out: &mut Vec<Text>,
    ) -> Result<(), Error> {
        let indent = "   ".repeat(depth);
        for (i, step) in steps.iter().enumerate() {
            let num = format!("{prefix}{}.", start + i + 1);
            let at = |code: &str, params: &[(&str, String)]| {
                let mut all = vec![("indent", indent.clone()), ("num", num.clone())];
                all.extend(params.iter().cloned());
                Text::new(code, &all)
            };
            match step {
                Step::Use { method } => out.push(at(
                    "craft_step_use",
                    &[("method", self.method_name(method)?.to_string())],
                )),
                Step::UseUntil {
                    method,
                    until,
                    max_uses,
                } => out.push(
                    at(
                        "craft_step_use_until",
                        &[
                            ("method", self.method_name(method)?.to_string()),
                            ("count", max_uses.to_string()),
                        ],
                    )
                    .with("until", self.condition_text(until)?),
                ),
                Step::If {
                    condition,
                    then,
                    otherwise,
                } => {
                    out.push(
                        at("craft_step_if", &[]).with("condition", self.condition_text(condition)?),
                    );
                    self.step_texts(then, &num, 0, depth + 1, out)?;
                    if !otherwise.is_empty() {
                        out.push(Text::new(
                            "craft_step_otherwise",
                            &[("indent", indent.clone())],
                        ));
                        self.step_texts(otherwise, &num, then.len(), depth + 1, out)?;
                    }
                }
                Step::Repeat {
                    steps,
                    until,
                    max_times,
                } => {
                    out.push(
                        at("craft_step_repeat", &[("count", max_times.to_string())])
                            .with("until", self.condition_text(until)?),
                    );
                    self.step_texts(steps, &num, 0, depth + 1, out)?;
                }
                Step::Foresee {
                    lock,
                    options,
                    accept,
                    otherwise,
                } => {
                    let names = options
                        .iter()
                        .map(|m| {
                            self.method_name(m)
                                .map(|n| Text::new("game_name", &[("name", n.to_string())]))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    out.push(
                        at(
                            "craft_step_foresee",
                            &[("lock", self.method_name(lock)?.to_string())],
                        )
                        .with("options", Text::list("join_then", names))
                        .with("accept", self.condition_text(accept)?),
                    );
                    if !otherwise.is_empty() {
                        out.push(Text::new(
                            "craft_step_no_preview",
                            &[("indent", indent.clone())],
                        ));
                        self.step_texts(otherwise, &num, 0, depth + 1, out)?;
                    }
                }
                Step::Restart => out.push(at("craft_step_restart", &[])),
                Step::Stop => out.push(at("craft_step_stop", &[])),
            }
        }
        Ok(())
    }

    pub(crate) fn condition_text(&self, c: &Condition) -> Result<Text, Error> {
        let count = |n: &dyn ToString| n.to_string();
        Ok(match c {
            Condition::TargetHit => Text::new("cond_target_hit", &[]),
            Condition::TargetMods { at_least } => {
                Text::new("cond_target_mods", &[("at_least", count(at_least))])
            }
            Condition::HasMod { requirement } => {
                Text::new("cond_has_mod", &[]).with("mod", self.label_text(requirement)?)
            }
            Condition::FreeAffix { affix } => {
                Text::new("cond_free_affix", &[]).with("affix", affix_text(Some(*affix)))
            }
            Condition::MissingTarget { affix } => {
                Text::new("cond_missing_target", &[]).with("affix", affix_text(Some(*affix)))
            }
            Condition::UnwantedMods { affix, at_least } => Text::new(
                match affix {
                    Some(Affix::Prefix) => "cond_unwanted_prefixes",
                    Some(Affix::Suffix) => "cond_unwanted_suffixes",
                    None => "cond_unwanted_mods",
                },
                &[("count", count(at_least))],
            ),
            Condition::TargetModFractured => Text::new("cond_target_fractured", &[]),
            Condition::HasDesecrated => Text::new("cond_has_desecrated", &[]),
            Condition::Not { condition } => match condition.as_ref() {
                Condition::TargetHit => Text::new("cond_not_target_hit", &[]),
                Condition::TargetMods { at_least } => {
                    Text::new("cond_not_target_mods", &[("at_least", count(at_least))])
                }
                Condition::HasMod { requirement } => {
                    Text::new("cond_not_has_mod", &[]).with("mod", self.label_text(requirement)?)
                }
                Condition::FreeAffix { affix } => {
                    Text::new("cond_not_free_affix", &[]).with("affix", affix_text(Some(*affix)))
                }
                Condition::MissingTarget { affix } => Text::new("cond_not_missing_target", &[])
                    .with("affix", affix_text(Some(*affix))),
                Condition::UnwantedMods { affix, at_least } => Text::new(
                    match affix {
                        Some(Affix::Prefix) => "cond_not_unwanted_prefixes",
                        Some(Affix::Suffix) => "cond_not_unwanted_suffixes",
                        None => "cond_not_unwanted_mods",
                    },
                    &[("at_least", count(at_least))],
                ),
                Condition::TargetModFractured => Text::new("cond_not_target_fractured", &[]),
                Condition::HasDesecrated => Text::new("cond_not_has_desecrated", &[]),
                other => Text::new("cond_not", &[]).with("condition", self.condition_text(other)?),
            },
            Condition::All { of } => self.join_text(of, "join_and")?,
            Condition::Any { of } => self.join_text(of, "join_or")?,
        })
    }

    fn join_text(&self, of: &[Condition], code: &str) -> Result<Text, Error> {
        let parts = of
            .iter()
            .map(|c| self.condition_text(c))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Text::new("craft_group", &[]).with("list", Text::list(code, parts)))
    }

    /// [`Engine::label`] as a code: the mod text stays as the data has it.
    pub fn label_text(&self, r: &Requirement) -> Result<Text, Error> {
        let label = self.label(r)?;
        if r.is_broad() && r.label.is_some() {
            return Ok(Text::plain(label));
        }
        let mut notes = Vec::new();
        match r.max_tier {
            Some(1) => notes.push(Text::new("craft_tier_1", &[])),
            Some(t) => notes.push(Text::new("craft_tier_range", &[("max", t.to_string())])),
            None => {}
        }
        if let Some(v) = r.min_value {
            match &r.stat {
                Some(stat) => notes.push(Text::new(
                    "craft_stat_at_least",
                    &[("stat", stat.clone()), ("value", v.to_string())],
                )),
                None => notes.push(Text::new("craft_at_least", &[("value", v.to_string())])),
            }
        }
        if notes.is_empty() {
            return Ok(Text::plain(label));
        }
        // The mod text without the notes `label` added.
        let text = label
            .rsplit_once(" (")
            .map_or(label.as_str(), |(t, _)| t)
            .to_string();
        Ok(Text::new("craft_mod_with_notes", &[("mod", text)])
            .with("notes", Text::list("join_comma", notes)))
    }
}
