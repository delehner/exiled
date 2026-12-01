//! The agent's `guide_next_steps` tool (ADR 0009, `docs/architecture.md` section 4, rule 6).
//!
//! The level comes, in order, from the call (what the player said in the chat), the shared
//! progress (only when the player opted in: the caller got a `ProgressPermit` and turned the
//! log progress into [`SharedProgress`]), the level the player typed in the guide, or the
//! build's level. Without shared progress, nothing computed from the game log is used.

use domain::tools::{SharedProgress, ToolOutput};
use domain::{GuidePosition, GuideStep};

use crate::{MAX_NEXT_STEPS, NEXT_STEPS, position_with};

/// Where the level for the tool comes from (no log level without shared progress).
pub struct AgentLevels {
    /// `level` argument of the call: what the player stated.
    pub stated: Option<u32>,
    /// Typed by the player in the guide view.
    pub typed: Option<u32>,
    /// The build's level (PoB's `<Build level>`).
    pub build: Option<u32>,
}

/// The build's level for the tool. A build made of captured gear alone carries the level the
/// game log gave (`from_log`): level progress, so it counts only with the provider sharing
/// opt-in (`shared`); an imported build's level is the player's own export.
pub fn build_level(level: Option<u32>, from_log: bool, shared: bool) -> Option<u32> {
    if from_log && !shared { None } else { level }
}

/// Answers `guide_next_steps`.
pub fn next_steps(
    steps: &[GuideStep],
    levels: &AgentLevels,
    count: Option<u8>,
    shared: Option<SharedProgress>,
) -> ToolOutput {
    let level = levels
        .stated
        .or_else(|| shared.as_ref().and_then(|p| p.progress().level))
        .or(levels.typed)
        .or(levels.build);
    let count = count
        .map_or(NEXT_STEPS, usize::from)
        .clamp(1, MAX_NEXT_STEPS);
    // The area goes to the model only inside `shared`, never in the position.
    let GuidePosition { mut next, .. } = position_with(steps, level, None, count);
    // The model reads the English; the codes are for the overlay only.
    for step in &mut next {
        step.message = None;
    }
    ToolOutput::GuideNextSteps {
        steps: next,
        progress: shared,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::CharacterProgress;
    use domain::GuideStepKind;
    use domain::tools::{ToolCall, TurnBudget, TurnLimits};

    fn steps() -> Vec<GuideStep> {
        [1, 10, 20, 30]
            .into_iter()
            .map(|l| GuideStep {
                id: format!("s{l}"),
                level: Some(l),
                act: None,
                kind: GuideStepKind::Note,
                text: format!("level {l}"),
                message: None,
            })
            .collect()
    }

    fn ids(output: &ToolOutput) -> Vec<String> {
        match output {
            ToolOutput::GuideNextSteps { steps, .. } => {
                steps.iter().map(|s| s.id.clone()).collect()
            }
            _ => unreachable!(),
        }
    }

    fn shared(share: bool, level: u32) -> Option<SharedProgress> {
        let call = ToolCall::GuideNextSteps {
            level: None,
            count: None,
        };
        let limits = TurnLimits::from_settings(false, false).with_progress_sharing(true, share);
        let permit = TurnBudget::for_user_message(limits)
            .admit(&call)
            .unwrap()
            .progress?;
        Some(permit.share(&CharacterProgress {
            level: Some(level),
            area: Some("Clearfell".into()),
            ..CharacterProgress::default()
        }))
    }

    #[test]
    fn without_permit_uses_stated_typed_or_build_level() {
        let steps = steps();
        let levels = |stated, typed, build| AgentLevels {
            stated,
            typed,
            build,
        };
        assert!(shared(false, 25).is_none(), "no permit without the opt-in");
        let out = next_steps(&steps, &levels(None, None, Some(20)), None, None);
        assert_eq!(ids(&out), ["s20", "s30"]);
        let out = next_steps(&steps, &levels(None, Some(10), Some(20)), None, None);
        assert_eq!(ids(&out), ["s10", "s20", "s30"]);
        let out = next_steps(&steps, &levels(Some(30), Some(10), Some(20)), Some(1), None);
        assert_eq!(ids(&out), ["s30"]);
        let ToolOutput::GuideNextSteps { progress, .. } = out else {
            unreachable!()
        };
        assert!(progress.is_none());
    }

    #[test]
    fn with_shared_progress_uses_the_log_level_and_returns_it() {
        let steps = steps();
        let levels = AgentLevels {
            stated: None,
            typed: Some(1),
            build: Some(90),
        };
        let out = next_steps(&steps, &levels, Some(0), shared(true, 25));
        assert_eq!(ids(&out), ["s30"]);
        let json = serde_json::to_value(&out).unwrap();
        assert_eq!(json["result"]["progress"]["level"], 25);
    }

    #[test]
    fn a_level_from_the_log_reaches_the_tool_only_when_shared() {
        assert_eq!(build_level(Some(90), true, false), None);
        assert_eq!(build_level(Some(90), true, true), Some(90));
        assert_eq!(build_level(Some(90), false, false), Some(90));
    }
}
