//! The shared domain layer of exiled: the types every feature speaks, so price check,
//! build guide, build cost, upgrade suggestions, crafting and the agent can hand data to
//! each other without depending on each other. See `docs/architecture.md` and ADR 0009.
//!
//! Rules for this crate:
//!
//! - **Pure.** No I/O, no network, no async runtime, no Tauri. It depends only on
//!   `item_parser` (the item model is the foundation, plan section 5), `serde` and
//!   `thiserror`. Feature crates depend on `domain`; `domain` depends on no feature crate.
//! - **Vocabulary, not behaviour.** Types, small pure helpers and the traits a feature
//!   implements ([`Rates`], [`CraftPlanner`], [`ToolBackend`]). The logic of each feature
//!   stays in its own crate (`pricing`, `build`, `crafting`, `guide`, `upgrades`, `agent`).
//! - **Money in one unit.** Every cost that is compared or summed across features is in the
//!   poe2scout base currency of the league ([`Rates::base_unit`]); display units (divines
//!   above one divine) are for the UI only.
//! - **Policy carried by types.** The agent can only run a trade search with a
//!   [`TradePermit`], and a permit only comes from a [`TurnBudget`] created for one user
//!   message ([`tools`]).
//!
//! Modules:
//!
//! - [`capture`]: guided gear capture (session, slot check, gear per character).
//! - [`lifecycle`]: the overlay follows the game (game watch state machine, background
//!   start, the "start with Windows" entry).
//! - [`slot`]: PoB slot names, canonical order, slot ↔ item class.
//! - [`progress`]: the character's level and zone, from the game log (local unless the
//!   player opts in to share it with the AI provider).
//! - [`build`]: [`BuildProfile`] and the per-slot targets ([`SlotTarget`], [`StatTarget`]).
//! - [`price`]: [`Price`], [`Rates`], [`BuildCostSummary`].
//! - [`craft`]: [`CraftTarget`], [`CraftPlanSummary`], [`CraftPlanner`].
//! - [`upgrade`]: [`SlotComparison`], [`UpgradeSuggestion`], [`UpgradeReport`] (with the
//!   build-wide [`InvestmentPlan`]).
//! - [`guide`]: [`GuideStep`], [`GuidePosition`].
//! - [`tools`]: the agent's typed tools, their network use and the per-message budget.
//! - [`vendor`]: the vendor search string and the "for your build" verdict
//!   ([`VendorSearch`], [`BuildVerdict`]).
//! - [`telemetry`]: opt-in consent (off by default, terms version) and where crafting
//!   weights come from; nothing is sent without a current consent.

pub mod build;
pub mod build_link;
pub mod capture;
#[doc(hidden)]
pub mod catalog;
pub mod craft;
pub mod guide;
pub mod guide_window;
pub mod hud_windows;
pub mod inventory;
pub mod kind;
pub mod lifecycle;
pub mod placement;
pub mod price;
pub mod progress;
pub mod slot;
pub mod telemetry;
pub mod text;
pub mod tools;
pub mod upgrade;
pub mod vendor;

pub use build::{
    AffixSide, BuildProfile, ItemEffect, SlotTarget, StatKind, StatOrigin, StatTarget,
};
pub use craft::{
    CraftError, CraftGroup, CraftIssue, CraftPlanOption, CraftPlanSummary, CraftPlanner,
    CraftPlans, CraftRequest, CraftRisk, CraftSkipped, CraftTarget, Figures, FlowKind,
    FlowMethodKind, FlowMod, FlowOutcome, FlowStep, IssueSide, uncraftable_class,
};
pub use guide::{GearProgression, GearStat, GemAction, GuidePosition, GuideStep, GuideStepKind};
pub use price::{BuildCostSummary, Price, PriceOrigin, Rates, SlotCostSummary};
pub use progress::{CharacterProgress, PassiveChange};
pub use telemetry::events::{EventRecord, TelemetryEvent};
pub use telemetry::{TelemetryConsent, TelemetryDataType, TelemetryState, WeightsOrigin};
pub use text::Text;
pub use tools::{
    Admission, ItemRef, NetworkUse, PricedItem, ToolBackend, ToolCall, ToolError, ToolName,
    ToolOutput, ToolSpec, TradePermit, TurnBudget, TurnLimits,
};
pub use upgrade::{
    GearTrend, GearVerdict, InvestmentPlan, InvestmentStep, RiskView, SlotComparison, Solver,
    StatDelta, UpgradeReport, UpgradeSource, UpgradeSuggestion,
};
pub use vendor::{
    BuildVerdict, CraftBase, TermRole, TermStatus, VendorPreset, VendorSearch, VendorTerm,
    VerdictKind,
};

use std::future::Future;
use std::pin::Pin;

/// Boxed future, so the async traits here stay usable as trait objects without an extra
/// crate (same shape as `pricing::BoxFuture`).
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[cfg(test)]
mod json_shape {
    //! Pins the JSON the UI mirrors in `src/lib/domain.ts`.

    use super::*;

    #[test]
    fn guide_step_kind_is_nested_and_tagged() {
        let step = GuideStep {
            id: "p1".into(),
            level: Some(2),
            act: Some(1),
            kind: GuideStepKind::Passives { nodes: vec![1, 2] },
            text: "Allocate".into(),
            message: None,
        };
        let json = serde_json::to_value(&step).unwrap();
        assert_eq!(
            json["kind"],
            serde_json::json!({"kind": "passives", "nodes": [1, 2]})
        );
    }

    #[test]
    fn upgrade_source_is_tagged_by_kind() {
        let source = UpgradeSource::Checked { price: None };
        assert_eq!(
            serde_json::to_value(&source).unwrap(),
            serde_json::json!({"kind": "checked", "price": null})
        );
    }

    #[test]
    fn gear_verdict_is_flat_and_snake_case() {
        let v = GearVerdict {
            slot: "Ring 2".into(),
            trend: GearTrend::Upgrade,
        };
        assert_eq!(
            serde_json::to_value(&v).unwrap(),
            serde_json::json!({"slot": "Ring 2", "trend": "upgrade"})
        );
    }

    #[test]
    fn craft_error_is_tagged_with_detail() {
        assert_eq!(
            serde_json::to_value(CraftError::Unsupported("omens".into())).unwrap(),
            serde_json::json!({"kind": "unsupported", "detail": "omens"})
        );
        assert_eq!(
            serde_json::to_value(CraftError::Unreachable).unwrap(),
            serde_json::json!({"kind": "unreachable"})
        );
    }

    #[test]
    fn price_shape() {
        let price = Price {
            origin: PriceOrigin::Trade,
            league: Some("Standard".into()),
            value: 2.0,
            unit: "Divine Orb".into(),
            low: None,
            high: Some(3.0),
            base_value: Some(400.0),
            listings: Some(10),
            url: None,
        };
        assert_eq!(
            serde_json::to_value(&price).unwrap(),
            serde_json::json!({
                "origin": "trade", "league": "Standard", "value": 2.0, "unit": "Divine Orb",
                "low": null, "high": 3.0, "base_value": 400.0, "listings": 10, "url": null
            })
        );
    }

    #[test]
    fn build_profile_shape() {
        let profile = BuildProfile {
            class_name: Some("Witch".into()),
            ascendancy: None,
            level: Some(90),
            main_skill: None,
            slots: vec![SlotTarget {
                slots: vec!["Ring 1".into()],
                name: "Ring".into(),
                item_class: Some("Rings".into()),
                base_type: Some("Gold Ring".into()),
                rarity: Some("rare".into()),
                unique_name: None,
                stats: vec![StatTarget {
                    template: "+#% to Fire Resistance".into(),
                    min: Some(30.0),
                    values: vec![30.0],
                    max_tier: None,
                    kind: StatKind::Suffix,
                    origin: Default::default(),
                    weight: 1.0,
                    hybrid: None,
                }],
                item_level: None,
                corrupted: false,
                effects: Vec::new(),
            }],
        };
        let json = serde_json::to_value(&profile).unwrap();
        assert_eq!(json["slots"][0]["stats"][0]["kind"], "suffix");
        assert_eq!(
            json["slots"][0]["stats"][0]["max_tier"],
            serde_json::Value::Null
        );
        assert_eq!(json["class_name"], "Witch");
        let back: BuildProfile = serde_json::from_value(json).unwrap();
        assert_eq!(back, profile);
    }

    #[test]
    fn tool_output_build_cost_shape() {
        let output = ToolOutput::BuildCost(None);
        assert_eq!(
            serde_json::to_value(&output).unwrap(),
            serde_json::json!({"tool": "build_cost", "result": null})
        );
    }

    #[test]
    fn weights_and_figures_are_snake_case() {
        assert_eq!(serde_json::to_value(WeightsOrigin::Data).unwrap(), "data");
        assert_eq!(
            serde_json::to_value(Figures::Simulated).unwrap(),
            "simulated"
        );
    }

    #[test]
    fn upgrade_plan_enums_are_snake_case() {
        assert_eq!(
            serde_json::to_value(RiskView::Conservative).unwrap(),
            "conservative"
        );
        assert_eq!(serde_json::to_value(Solver::DpTabu).unwrap(), "dp_tabu");
        let report = UpgradeReport {
            suggestions: Vec::new(),
            expected: None,
            conservative: None,
            notes: vec!["n".into()],
        };
        assert_eq!(
            serde_json::to_value(ToolOutput::SuggestUpgrades(Box::new(report))).unwrap(),
            serde_json::json!({"tool": "suggest_upgrades", "result": {
                "suggestions": [], "expected": null, "conservative": null, "notes": ["n"]
            }})
        );
    }

    #[test]
    fn price_origin_is_snake_case() {
        assert_eq!(
            serde_json::to_value(PriceOrigin::CraftEstimate).unwrap(),
            "craft_estimate"
        );
    }
}
