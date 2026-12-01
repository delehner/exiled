/**
 * TypeScript mirror of the shared domain types (`crates/domain`, ADR 0009), as the Rust
 * side serializes them. Keep in sync with `crates/domain/src/*.rs`: a field renamed there
 * is renamed here in the same PR. Feature-specific UI types stay in their own files;
 * only what crosses features lives here.
 */

/** `domain::CharacterProgress`. Local; sent to the AI provider only with the log sharing opt-in. */
export interface CharacterProgress {
  class: string | null;
  level: number | null;
  area: string | null;
  area_level: number | null;
}

/** `domain::StatKind`. */
export type StatKind = "implicit" | "prefix" | "suffix" | "explicit" | "rune" | "enchant" | "unique";

/** `domain::StatTarget`. */
export interface StatTarget {
  /** Mod line with each number as `#`, e.g. "+#% to Fire Resistance". */
  template: string;
  /** The exact PoB roll. */
  min: number | null;
  /** Worst acceptable tier (1 = best), when the item text shows tiers or the planner
   * mapped the rolled values to one. */
  max_tier: number | null;
  kind: StatKind;
  /** Every number on the line (`min` is the first). */
  values: number[];
  /** How the line got on the item. */
  origin: StatOrigin;
  weight: number;
  /** The lines of one modifier share this number (advanced item text): a hybrid is several
   * lines with one number, planned as one mod and shown as one row. */
  hybrid?: number | null;
}

/** `domain::StatOrigin`. */
export type StatOrigin = "rolled" | "fractured" | "desecrated" | "crafted";

/** `domain::SlotTarget`. */
export interface SlotTarget {
  /** PoB slot names, canonical first. */
  slots: string[];
  name: string;
  item_class: string | null;
  base_type: string | null;
  rarity: string | null;
  unique_name: string | null;
  stats: StatTarget[];
  item_level: number | null;
  corrupted: boolean;
}

/** `domain::BuildProfile`. */
export interface BuildProfile {
  class_name: string | null;
  ascendancy: string | null;
  level: number | null;
  main_skill: string | null;
  slots: SlotTarget[];
}

/** `domain::PriceOrigin`. */
export type PriceOrigin = "poe2scout" | "trade" | "craft_estimate";

/** `domain::Price`. */
export interface Price {
  origin: PriceOrigin;
  league: string | null;
  value: number;
  unit: string;
  low: number | null;
  high: number | null;
  /** In the league's base currency: the number features compare and sum. */
  base_value: number | null;
  listings: number | null;
  url: string | null;
}

/** `domain::SlotCostSummary`. */
export interface SlotCostSummary {
  slots: string[];
  name: string;
  origin: PriceOrigin | null;
  budget: number | null;
  recommended: number | null;
  ideal: number | null;
}

/** `domain::BuildCostSummary`. */
export interface BuildCostSummary {
  league: string | null;
  unit: string | null;
  divine_price: number | null;
  slots: SlotCostSummary[];
  /** Totals compared on the same slots (priced in all three tiers): budget ≤ recommended ≤ ideal. */
  budget: number | null;
  recommended: number | null;
  ideal: number | null;
  /** Slots priced in all three tiers (the ones the totals sum). */
  compared_slots: number;
  /** Slots left out of the totals: not priced in every tier. */
  not_compared: number;
  /** Each tier's own sum over every slot it priced; never compared across tiers. */
  budget_own: number | null;
  recommended_own: number | null;
  ideal_own: number | null;
  /** Slots left out of each tier's own sum. */
  budget_missing: number;
  recommended_missing: number;
  ideal_missing: number;
  /** A slot is missing from a total or the run stopped: totals are a lower bound. */
  partial: boolean;
}

/** `domain::CraftTarget`. */
export interface CraftTarget {
  slot: string | null;
  item_class: string | null;
  base_type: string | null;
  min_item_level: number | null;
  stats: StatTarget[];
  /** Broadened targets ("at least N of these mods"); a plain stat is the group of one. Absent in targets saved before this existed. */
  groups?: CraftGroup[];
  /** What the target leaves out and why (runes, corruption) and what the planner did with a line marked crafted. */
  notes: string[];
  /** What the item's runes, enchants and implicits do to what it can hold. */
  effects?: ItemEffect[];
}

/** `domain::ItemEffect`: a rune or implicit changing the affix caps or the mods that roll. */
export type ItemEffect =
  | { kind: "affix_allowed"; side: "prefix" | "suffix"; delta: number }
  | { kind: "can_roll"; family: string };

/** `domain::CraftGroup`: at least `count` mods out of `members`, whichever they are. */
export interface CraftGroup {
  count: number;
  members: StatTarget[];
  /** The preset (`craft_presets`) the members came from, when they are all of it. */
  preset?: string | null;
  /** How the plan names the group, in the overlay's language. */
  label?: string | null;
}

/** `crafting::presets::Preset`: a group of pool mods that usually serve one purpose. */
export interface CraftPreset {
  id: string;
  /** The pool lines (`PoolMod.template`) it includes. */
  members: string[];
}

/** `domain::Figures`. */
export type Figures = "exact" | "simulated";

/** `domain::CraftPlanSummary`. Every number is an estimate (plan, section 7). */
export interface CraftPlanSummary {
  target: CraftTarget;
  method: string;
  method_text?: Text | null;
  base_unit: string;
  /** Excludes everything in `unpriced` (counted as free). */
  expected_cost: number | null;
  cost_std_dev: number | null;
  p10: number | null;
  p50: number | null;
  p90: number | null;
  success_chance: number | null;
  expected_attempts: number | null;
  figures: Figures;
  steps: string[];
  /** `steps` as codes, one per step (empty when unknown). */
  step_texts?: Text[];
  unpriced: string[];
  data_version: string;
  /** Where the probabilities came from. */
  weights: WeightsOrigin;
  /** The plan as a flow chart; for the optimal policy, the route that most often reaches the
   * target with the branches at each step. */
  flow?: FlowStep[];
  /** Simulated total cost at the 5th, 10th ... 95th percentile (19 values); may be empty. */
  cost_quantiles?: number[];
  /** The flow shares come from few attempts or a simulation that stopped early. */
  flow_approximate?: boolean;
}

export type FlowKind = "use" | "use_until" | "decision" | "repeat" | "foresee" | "restart" | "stop" | "other";
/** `domain::FlowOutcome`: how the step above turned out, on the branches of a policy's flow. */
export type FlowOutcome = "progress" | "same" | "regress";
export type FlowMethodKind = "currency" | "essence" | "omen" | "bones";

/** `domain::FlowMod`: a mod a random addition can pick, with its chance. */
export interface FlowMod {
  label: string;
  probability: number;
  wanted: boolean;
}

/** `domain::FlowStep`: one node of the flow chart, with the simulation's figures per attempt. */
export interface FlowStep {
  id: number;
  depth: number;
  otherwise: boolean;
  kind: FlowKind;
  method: string | null;
  method_kind: FlowMethodKind | null;
  /** `add_random`, `add_prefix`, `add_suffix`, `add_desecrated`, `add_guaranteed`, `remove_random`, `fracture`, `reroll`, `set_rarity`, `foresee`. */
  effects: string[];
  condition?: Text | null;
  max_uses: number | null;
  unit_cost: number | null;
  guaranteed: string[];
  pool: FlowMod[];
  reach: number | null;
  uses: number | null;
  /** Foresight only: share of previews after which an option was applied. */
  taken?: number | null;
  progress: number | null;
  cost: number | null;
  ends_hit: number | null;
  ends_miss: number | null;
  /** Policy flows: how the step above turned out for this branch to be taken. */
  outcome?: FlowOutcome | null;
  /** Policy flows: chance of this branch once the step above is done. */
  branch_chance?: number | null;
}

/** `domain::CraftRequest`. Money in the base unit; `cancel` stays on the Rust side. */
export interface CraftRequest {
  budget: number | null;
  /** Only these currencies (price names); empty = any with a price. */
  currencies: string[];
  /** Plans to return; 0 = the planner's default. */
  top: number;
  time_budget_ms: number | null;
  /** Tiers below a rolled value's own tier also accepted (0 = that tier or better). */
  tier_tolerance: number;
  /** Price of a base with the fractured target mod, when known (base unit). */
  fractured_base_price: number | null;
}

/** `domain::CraftRisk`. */
export type CraftRisk = "low" | "medium" | "high" | "unknown";

/** `domain::CraftPlanOption`. */
export interface CraftPlanOption {
  id: string;
  /** The optimal policy (decides at every step) rather than a fixed recipe. */
  policy: boolean;
  chance_within_budget: number | null;
  risk: CraftRisk;
  notes: string[];
  note_texts?: Text[];
  plan: CraftPlanSummary;
}

/** `domain::CraftSkipped`. */
export interface CraftSkipped {
  id: string;
  reason: string;
  reason_text?: Text | null;
}

/** `domain::CraftPlans`: cheapest expected cost first; every number is an estimate. */
export interface CraftPlans {
  target: CraftTarget;
  base_unit: string;
  options: CraftPlanOption[];
  skipped: CraftSkipped[];
  /** Target stats the crafting data has no mod for (left out). */
  unmatched: string[];
  timed_out: boolean;
  data_version: string;
  weights: WeightsOrigin;
}

/** `domain::StatDelta`. */
export interface StatDelta {
  template: string;
  current: number | null;
  candidate: number | null;
  target: number | null;
}

/** `domain::SlotComparison`. */
export interface SlotComparison {
  slot: string;
  deltas: StatDelta[];
  meets_target: boolean;
  score: number;
}

/** `domain::GearTrend`: the mini HUD's arrow. */
export type GearTrend = "upgrade" | "same" | "worse";

/** `domain::GearVerdict`. */
export interface GearVerdict {
  slot: string;
  trend: GearTrend;
}

/** `domain::UpgradeSource`. */
export type UpgradeSource =
  | { kind: "checked"; price: Price | null }
  | { kind: "buy"; tier: string; price: Price }
  | { kind: "craft"; plan: CraftPlanSummary };

/** `domain::UpgradeSuggestion`. */
export interface UpgradeSuggestion {
  comparison: SlotComparison;
  source: UpgradeSource;
  cost: number | null;
  gain_per_divine: number | null;
}

/** `domain::RiskView`: crafts at their mean or at their p90. */
export type RiskView = "expected" | "conservative";

/** `domain::Solver`. */
export type Solver = "unbounded" | "exact_dp" | "dp_tabu";

/** `domain::InvestmentStep`. `suggestion.gain_per_divine` is the marginal one. */
export interface InvestmentStep {
  suggestion: UpgradeSuggestion;
  marginal_gain: number;
  cumulative_cost: number;
  guide: string[];
  guide_texts?: Text[];
}

/** `domain::InvestmentPlan`: one option per slot within the budget, in the order to invest. */
export interface InvestmentPlan {
  view: RiskView;
  /** In the base unit. */
  budget: number | null;
  base_unit: string;
  divine_price: number | null;
  steps: InvestmentStep[];
  total_cost: number;
  total_gain: number;
  /** Chance the whole plan costs at most the budget. */
  fit_chance: number | null;
  solver: Solver;
  unpriced: string[];
}

/** `domain::UpgradeReport`: what the upgrades view and the agent's `suggest_upgrades` show. */
export interface UpgradeReport {
  suggestions: UpgradeSuggestion[];
  expected: InvestmentPlan | null;
  conservative: InvestmentPlan | null;
  notes: string[];
}

/** `domain::GuideStepKind` (nested under `GuideStep.kind`, tagged by its own `kind`). */
export type GuideStepKind =
  | { kind: "passives"; nodes: number[] }
  | { kind: "ascendancy"; nodes: number[] }
  | { kind: "gem"; name: string; action: "add" | "remove" | "swap" }
  | { kind: "gear"; target: SlotTarget }
  | { kind: "note" };

/** `domain::GuideStep`. */
export interface GuideStep {
  id: string;
  level: number | null;
  act: number | null;
  kind: GuideStepKind;
  text: string;
  /** `text` as a code for the overlay's language. */
  message?: Text | null;
}

/** `domain::GuidePosition`. */
export interface GuidePosition {
  level: number | null;
  area: string | null;
  done: number;
  next: GuideStep[];
}

/** `domain::GearStat`: one key stat of a gear progression "now" target. */
export interface GearStat {
  stat: string;
  min: number | null;
  label: string;
}

/** `domain::GearProgression`: what to wear in a slot now, on the way to the build's item. */
export interface GearProgression {
  slots: string[];
  level: number;
  fraction: number;
  now_text: string;
  now_message?: Text | null;
  now_stats: GearStat[];
  goal: SlotTarget;
  goal_level: number | null;
  goal_wearable: boolean;
  goal_budget: number | null;
  goal_unit: string | null;
}

/** `domain::WeightsOrigin`: uniform and local are on this machine; server = opt-in aggregates. */
export type WeightsOrigin = "uniform" | "data" | "local" | "server";

/** `domain::CraftError`. */
export type CraftError =
  | { kind: "unknown_base" }
  | { kind: "no_data" }
  | { kind: "unreachable" }
  | { kind: "infeasible"; detail: CraftIssue[] }
  | { kind: "unsupported"; detail: string }
  | { kind: "not_craftable"; detail: string };

/** `domain::CraftIssue`: one reason a target can't be crafted. `stats` are the rows it is
 * about and `drop` the rows to leave out to fix it (indices into the target's stats). */
export type CraftIssue = { stats: number[]; drop: number[]; groups?: number[]; drop_groups?: number[] } & (
  | { code: "too_many_affixes"; side: "prefix" | "suffix" | "total"; have: number; max: number }
  | { code: "same_group"; a: string; b: string }
  | { code: "not_in_pool"; template: string; base: string }
  | { code: "level_too_low"; template: string; level: number; needs: number }
  | { code: "tier_unreachable"; template: string; best: number }
  | { code: "no_desecration"; template: string }
  | { code: "group_too_few"; count: number; available: number }
  | { code: "group_count"; count: number; max: number }
  | { code: "too_many_groups"; have: number; max: number }
  | { code: "groups_shortage"; slots: number; mods: number }
);

/** `domain::ToolError`, as the agent view shows a failed tool call. */
export type ToolError =
  | { error: "too_many_calls" }
  | { error: "trade_not_allowed" }
  | { error: "rate_limited"; wait_secs: number }
  | { error: "no_build" }
  | { error: "no_item" }
  | { error: "unknown_slot"; slot: string }
  | { error: "failed"; message: string };

/** `domain::TelemetryDataType`: one toggle each in the terms (terms version 2). */
export type TelemetryDataType = "crafting_outcomes" | "app_usage" | "gameplay";

/** The toggles of the terms screen, in order (`domain::telemetry::OFFERED_DATA_TYPES`). */
export const TELEMETRY_DATA_TYPES: TelemetryDataType[] = ["crafting_outcomes", "app_usage", "gameplay"];

/** `domain::TelemetryState`. */
export type TelemetryState = "off" | "needs_consent" | "on";

/** `domain::TelemetryConsent`, as saved in the settings. Off by default. */
export interface TelemetryConsent {
  enabled: boolean;
  accepted_version: number | null;
  data_types: TelemetryDataType[];
  accepted_at: string | null;
  install_id: string | null;
}

/** `domain::VendorPreset`. */
export type VendorPreset = "upgrades" | "crafting_bases";

/** `domain::VendorTerm`: one toggleable term of the vendor search. */
export interface VendorTerm {
  id: string;
  label: string;
  /** The fragment as the game reads it (case-insensitive regex, no quotes). */
  pattern: string;
  /** `any`: one of the alternatives; `all`: a filter every item must match. */
  role: "any" | "all";
  priority: number;
  slots: string[];
  status: "included" | "off" | "over_limit";
}

/** `domain::VendorSearch`: what the player pastes in the vendor's search box. */
export interface VendorSearch {
  preset: VendorPreset;
  text: string;
  length: number;
  limit: number;
  terms: VendorTerm[];
  notes: string[];
  /** `notes` as codes for the overlay's language, same order. */
  note_texts: Text[];
}

/** `domain::VerdictKind`. */
export type VerdictKind = "upgrade" | "useful" | "crafting_base" | "not_useful";

/** `domain::BuildVerdict`: the price view's "For your build" line. */
export interface BuildVerdict {
  kind: VerdictKind;
  slot: string | null;
  reason: string;
  /** `reason` as a code for the overlay's language. */
  reason_text: Text | null;
}

/** `domain::Text`: a message as a code and its values (shown with `textOf`, src/lib/i18n/text.ts). */
export interface Text {
  code: string;
  params: Record<string, string>;
  nested?: Record<string, Text>;
  items?: Text[];
}

/** `crafting::custom::Catalog`: the classes and base types of the crafting data. */
export interface CraftCatalog {
  classes: string[];
  bases: { name: string; class: string }[];
  /** The mod families a rune can let roll ("Can roll <family> modifiers"), from the data. */
  families: string[];
}

/** `crafting::custom::PoolMod`: a mod group a base can roll at an item level. */
export interface PoolMod {
  template: string;
  group: string;
  affix: "prefix" | "suffix";
  /** Tiers of the group on this base (T1 is the best). */
  tiers: number;
  /** The best tier the item level allows. */
  best_tier: number;
  /** Only desecration gives it. */
  desecrated: boolean;
}

/** `crafting::custom::CustomIssue`: why a custom target can't be crafted. */
export type CustomIssue =
  | { code: "unknown_base" }
  | { code: "item_level"; min: number; max: number }
  | { code: "no_stats" }
  | { code: "too_many"; affix: "prefix" | "suffix"; max: number; have: number }
  | { code: "same_group"; a: string; b: string }
  | { code: "not_in_pool"; template: string }
  | { code: "tier_unreachable"; template: string; best: number }
  | { code: "too_many_origin"; origin: "fractured" | "desecrated"; max: number }
  | { code: "too_many_stats"; max: number }
  | { code: "too_long"; max: number }
  | { code: "group_too_few"; count: number; available: number }
  | { code: "group_count"; count: number; max: number }
  | { code: "groups_shortage"; slots: number; mods: number };
