// Realistic fixture data for the design preview (shapes from src/lib/types.ts and domain.ts).
import { DEFAULT_SETTINGS, type BuildCost, type BuildSummary, type PerTier, type PriceDoubt, type CheckEvent, type Item, type Settings, type WealthView } from "../../../src/lib/types";
import { ACTIVE_GUIDE } from "./activeGuide";
import type { BuildVerdict, CraftPlanSummary, FlowStep, GuideStep, UpgradeReport, VendorSearch } from "../../../src/lib/domain";

const LEAGUE = "Standard";

const ring = {
  item_class: "Rings",
  rarity: "rare" as const,
  name: "Storm Loop",
  base_type: "Sapphire Ring",
  item_level: 81,
  corrupted: false,
  unidentified: false,
  stack_size: null,
    language: "en" as const,
  modifiers: [
    { kind: "implicit" as const, name: null, tier: null, fractured: false, desecrated: false, lines: [{ text: "+24% to Cold Resistance", template: "+#% to Cold Resistance" }] },
    { kind: "prefix" as const, name: "Glinting", tier: 2, fractured: false, desecrated: false, lines: [{ text: "Adds 9 to 17 Physical Damage to Attacks", template: "Adds # to # Physical Damage to Attacks" }] },
    { kind: "prefix" as const, name: "Hale", tier: 3, fractured: false, desecrated: false, lines: [{ text: "+87 to maximum Life", template: "+# to maximum Life" }] },
    { kind: "suffix" as const, name: "of the Thunderhead", tier: 1, fractured: false, desecrated: false, lines: [{ text: "+41% to Lightning Resistance", template: "+#% to Lightning Resistance" }] },
    { kind: "suffix" as const, name: "of Skill", tier: 4, fractured: false, desecrated: false, lines: [{ text: "12% increased Attack Speed", template: "#% increased Attack Speed" }] },
    { kind: "suffix" as const, name: "of the Wind", tier: 5, fractured: false, desecrated: false, lines: [{ text: "+18 to Dexterity", template: "+# to Dexterity" }] },
  ],
};

const filters = {
  stats: [
    { id: "explicit.phys", label: "Adds # to # Physical Damage to Attacks", enabled: true, value: 13, min: 11.7, max: null },
    { id: "pseudo.life", label: "+# total maximum Life", enabled: true, value: 87, min: 78, max: null },
    { id: "pseudo.res", label: "+#% total Elemental Resistance", enabled: true, value: 65, min: 58, max: null },
    { id: "explicit.aspd", label: "#% increased Attack Speed", enabled: false, value: 12, min: 10.8, max: null },
  ],
  item_level: { enabled: false, min: 81, max: null },
  quality: { enabled: false, min: null, max: null },
  corrupted: { enabled: false, value: false },
  category: "accessory.ring",
  rarity: "nonunique" as const,
  base_type: "Sapphire Ring",
};

export const CHECK: CheckEvent = {
  status: "priced",
  item: ring,
  quote: {
    source: "trade",
    fetched_at: null,
    ninja_unreachable: false,
    ninja_pair: null,
    source_url: null,
    league: LEAGUE,
    value: 3.5,
    unit: "Divine Orb",
    icon: "https://web.poecdn.com/placeholder/ring.png",
    low: 2.8,
    high: 4.2,
    volume: 10,
    skipped_mods: ["+18 to Dexterity"],
    filters,
  },
};

const eq = (slot: string, id: number, name: string, base: string, rarity: "rare" | "unique" | "magic") => ({
  slots: [slot],
  item_id: id,
  name,
  item: { ...ring, rarity, name: rarity === "magic" ? null : name, base_type: base, item_class: null, modifiers: [] },
});

// ?gear=walk|mismatch|saved|ask (Build view): the guided gear capture in its states.
const GEAR_STATE = new URLSearchParams(location.search).get("gear");
const DAY = 86400;
const STEPS = ["Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Belt", "Amulet", "Ring 1", "Ring 2", "Flask 1", "Flask 2", "Charm 1", "Charm 2", "Charm 3"];
const walkSteps = (captured: Record<string, string>, skipped: string[], current: string) =>
  STEPS.map((slot) => ({
    slot,
    state: slot in captured ? ("captured" as const) : skipped.includes(slot) ? ("skipped" as const) : slot === current ? ("current" as const) : ("pending" as const),
    item: captured[slot] ?? null,
    rarity: slot in captured ? "rare" : null,
  }));
const savedGear = (session: unknown) => ({
  active: "Fenrir",
  league: "Dawn of the Hunt",
  unsure: false,
  unplaced: [{ name: "Old_Mercenary", class: "Witch Hunter", level: 96, league: null, has_build: true, updated_at: NOW_S - 40 * DAY, slots: [], empty: [] }],
  characters: [
    {
      name: "Fenrir",
      class: "Deadeye",
      level: 87,
      league: "Dawn of the Hunt",
      has_build: false,
      updated_at: NOW_S - 3 * DAY,
      slots: [
        { slot: "Weapon 1", captured_at: NOW_S - 3 * DAY },
        { slot: "Helmet", captured_at: NOW_S - 3 * DAY },
        { slot: "Body Armour", captured_at: NOW_S - 3 * DAY },
        { slot: "Gloves", captured_at: NOW_S - 10 * DAY },
        { slot: "Boots", captured_at: NOW_S - 10 * DAY },
        { slot: "Ring 1", captured_at: NOW_S },
        { slot: "Amulet", captured_at: NOW_S - 3 * DAY },
      ],
      empty: [],
    },
  ],
  session,
  log_character: null,
  log_class: "Deadeye",
  has_code: false,
  now: NOW_S,
});
const NOW_S = Math.floor(Date.now() / 1000);

export const BUILD: BuildSummary = {
  owner: "Fenrir",
  class_name: "Ranger",
  ascendancy: "Deadeye",
  level: 87,
  main_skill: "Lightning Arrow",
  skill_groups: [
    { label: null, slot: "Weapon 1", enabled: true, main: true, skills: ["Lightning Arrow"], supports: ["Chain", "Primal Armament", "Lightning Penetration"] },
    { label: null, slot: null, enabled: true, main: false, skills: ["Wind Dancer"], supports: [] },
  ],
  equipment: [
    eq("Weapon 1", 1, "Gale Thirst", "Gemini Bow", "rare"),
    eq("Helmet", 2, "Corpse Visor", "Trapper Hood", "rare"),
    eq("Body Armour", 3, "Dusk Shell", "Hunter Hood Coat", "rare"),
    eq("Gloves", 4, "Grip of Hollow Wind", "Firm Bracers", "rare"),
    eq("Boots", 5, "Wanderlust", "Lattice Sandals", "unique"),
    eq("Ring 1", 6, "Storm Loop", "Sapphire Ring", "rare"),
    eq("Amulet", 7, "Beast Charm", "Jade Amulet", "rare"),
  ],
};

const NOW = Math.floor(Date.now() / 1000);
const priced = (value: number, unit: string, base: number) => ({ status: "priced" as const, value, unit, base, listings: 10, url: null, at: NOW - 600 });
const slotCost = (slot: string, name: string, rarity: "rare" | "unique", b: number, r: number, i: number) => ({
  slots: [slot],
  name,
  rarity,
  source: rarity === "unique" ? ("poe2scout" as const) : ("trade" as const),
  tiers: {
    budget: priced(b, "Exalted Orb", b),
    recommended: priced(r, "Exalted Orb", r),
    ideal: priced(i, "Exalted Orb", i),
  },
  skipped_mods: [],
  price: { budget: b, recommended: r, ideal: i } as { budget: number; recommended: number; ideal: number | null },
  level: 80,
  doubt: { budget: null, recommended: null, ideal: null } as PerTier<PriceDoubt | null>,
});

export const BUILD_COST: BuildCost = {
  league: LEAGUE,
  unit: "Exalted Orb",
  divine_price: 260,
  slots: [
    slotCost("Weapon 1", "Gale Thirst", "rare", 180, 620, 2400),
    slotCost("Helmet", "Corpse Visor", "rare", 12, 45, 210),
    slotCost("Body Armour", "Dusk Shell", "rare", 25, 90, 480),
    slotCost("Gloves", "Grip of Hollow Wind", "rare", 8, 30, 140),
    slotCost("Boots", "Wanderlust", "unique", 3, 3, 3),
    {
      ...slotCost("Ring 1", "Storm Loop", "rare", 40, 160, 900),
      tiers: { budget: priced(40, "Exalted Orb", 40), recommended: priced(160, "Exalted Orb", 160), ideal: { status: "failed", reason: "no listings" } },
      price: { budget: 40, recommended: 160, ideal: null },
    },
    {
      // test20: one 900 div listing in Ideal: shown with "?", never summed.
      ...slotCost("Amulet", "Beast Charm", "rare", 20, 70, 234000),
      tiers: { budget: priced(20, "Exalted Orb", 20), recommended: priced(70, "Exalted Orb", 70), ideal: { ...priced(900, "Divine Orb", 234000), listings: 1 } },
      price: { budget: 20, recommended: 70, ideal: null },
      doubt: { budget: null, recommended: null, ideal: "few_listings" },
    },
  ],
  totals: {
    budget: { value: 288, missing: 0, doubtful: 0 },
    recommended: { value: 1018, missing: 0, doubtful: 0 },
    ideal: { value: 3233, missing: 2, doubtful: 1 },
  },
  trade_enabled: true,
  searches: 15,
  stopped: null,
  priced_at: NOW - 600,
  reused: 0,
  compared_slots: 5,
  newest_price_at: NOW - 600,
  mixed_runs: false,
};

const craftPlan = (method: string, mean: number, p50: number, p90: number, chance: number, steps: string[]): CraftPlanSummary => ({
  target: { slot: "Body Armour", item_class: "Body Armours", base_type: "Hunter Hood Coat", min_item_level: 80, stats: [], notes: [] },
  method,
  base_unit: "Exalted Orb",
  expected_cost: mean,
  cost_std_dev: mean / 2,
  p10: mean / 4,
  p50,
  p90,
  success_chance: chance,
  expected_attempts: 1 / chance,
  figures: "simulated",
  steps,
  unpriced: [],
  data_version: "0.4.1",
  weights: "data",
});

const CRAFT_TARGET = {
  slot: "Weapon 1",
  item_class: "Crossbows",
  base_type: "Siege Crossbow",
  min_item_level: 80,
  stats: [
    { template: "#% increased Physical Damage", min: null, max_tier: 2, kind: "prefix" as const, values: [], origin: "fractured" as const, weight: 1 },
    { template: "#% increased Attack Speed", min: 14, max_tier: 1, kind: "suffix" as const, values: [14], origin: "crafted" as const, weight: 1 },
    { template: "Adds # to # Physical Damage", min: null, max_tier: 3, kind: "prefix" as const, values: [], origin: "rolled" as const, weight: 0.8 },
    { template: "+#% to Critical Hit Chance", min: null, max_tier: 3, kind: "suffix" as const, values: [], origin: "desecrated" as const, weight: 0.6 },
  ],
  notes: ["Runes, enchants and implicits are not crafted: socket the runes separately."],
};

const plain = (text: string) => ({ code: "plain", params: { text } });
const FLOW_BASE = {
  otherwise: false,
  method: null,
  method_kind: null,
  effects: [],
  condition: null,
  max_uses: null,
  unit_cost: null,
  guaranteed: [],
  pool: [],
};
const crossbowFlow: FlowStep[] = [
  {
    ...FLOW_BASE,
    id: 0,
    depth: 0,
    kind: "use",
    method: "Orb of Alchemy",
    method_kind: "currency",
    effects: ["set_rarity", "add_random"],
    unit_cost: 3,
    pool: [
      { label: "Adds # to # Physical Damage", probability: 0.17, wanted: true },
      { label: "+#% to Critical Hit Chance", probability: 0.09, wanted: true },
      { label: "+# to Level of all Projectile Skills", probability: 0.06, wanted: false },
      { label: "#% increased Accuracy Rating", probability: 0.12, wanted: false },
      { label: "+# to Accuracy Rating", probability: 0.1, wanted: false },
    ],
    reach: 1,
    uses: 1,
    progress: 0.38,
    cost: 3,
    ends_hit: 0,
    ends_miss: 0,
  },
  {
    ...FLOW_BASE,
    id: 1,
    depth: 0,
    kind: "decision",
    condition: plain("the item has Adds Physical Damage, tier 3 or better"),
    reach: 1,
    uses: null,
    progress: null,
    cost: null,
    ends_hit: 0,
    ends_miss: 0,
  },
  {
    ...FLOW_BASE,
    id: 2,
    depth: 1,
    kind: "use",
    method: "Perfect Essence of Haste",
    method_kind: "essence",
    effects: ["remove_random", "add_guaranteed"],
    guaranteed: ["#% increased Attack Speed"],
    unit_cost: 12,
    reach: 0.4,
    uses: 1,
    progress: 0.92,
    cost: 4.8,
    ends_hit: 0,
    ends_miss: 0,
  },
  {
    ...FLOW_BASE,
    id: 3,
    depth: 1,
    kind: "use_until",
    method: "Orb of Annulment + Omen of Sinistral Annulment",
    method_kind: "omen",
    effects: ["remove_random"],
    condition: plain("the item has no unwanted suffix"),
    max_uses: 3,
    unit_cost: 7,
    reach: 0.4,
    uses: 1.6,
    progress: 0.31,
    cost: 4.5,
    ends_hit: 0.03,
    ends_miss: 0,
  },
  {
    ...FLOW_BASE,
    id: 4,
    depth: 1,
    kind: "use",
    method: "Gnawed Jawbone",
    method_kind: "bones",
    effects: ["add_desecrated"],
    unit_cost: 5,
    reach: 0.37,
    uses: 1,
    progress: 0.3,
    cost: 1.9,
    ends_hit: 0.09,
    ends_miss: 0,
  },
  { ...FLOW_BASE, id: 5, depth: 1, otherwise: true, kind: "restart", reach: 0.6, uses: null, progress: null, cost: null, ends_hit: 0, ends_miss: 0.6 },
  { ...FLOW_BASE, id: 6, depth: 0, kind: "stop", reach: 0.28, uses: null, progress: null, cost: null, ends_hit: 0.04, ends_miss: 0.24 },
];

const hop = (id: number, depth: number, outcome: "progress" | "same" | "regress" | null, chance: number | null, rest: Partial<FlowStep>): FlowStep => ({
  ...FLOW_BASE,
  id,
  depth,
  otherwise: depth > 0,
  kind: "use",
  reach: null,
  uses: null,
  progress: null,
  cost: null,
  ends_hit: null,
  ends_miss: null,
  outcome,
  branch_chance: chance,
  ...rest,
});
const policyFlow: FlowStep[] = [
  hop(0, 0, null, 1, {
    otherwise: false,
    method: "Perfect Essence of Haste",
    method_kind: "essence",
    effects: ["remove_random", "add_guaranteed"],
    unit_cost: 12,
    reach: 1,
    uses: 1.45,
    progress: 0.04,
    cost: 17.4,
    ends_miss: 0.9579,
  }),
  hop(1, 1, "same", 0.9579, { kind: "restart", reach: 0.9579, ends_miss: 0.9579 }),
  hop(2, 0, "progress", 0.0421, {
    otherwise: false,
    method: "Exalted Orb",
    method_kind: "currency",
    effects: ["add_random"],
    unit_cost: 1,
    reach: 0.0421,
    uses: 1.29,
    progress: 0.2,
    cost: 0.54,
    ends_miss: 0.012,
  }),
  hop(3, 1, "same", 0.29, { kind: "restart", reach: 0.012, ends_miss: 0.012 }),
  hop(4, 1, null, 0.66, { kind: "other", reach: 0.028 }),
  hop(5, 0, "progress", 0.05, {
    otherwise: false,
    method: "Gnawed Jawbone",
    method_kind: "bones",
    effects: ["add_desecrated"],
    unit_cost: 5,
    reach: 0.0021,
    uses: 1.2,
    progress: 0.31,
    cost: 0.013,
    ends_hit: 0.0004,
    ends_miss: 0.0001,
  }),
  hop(6, 1, "regress", 0.2, { kind: "restart", reach: 0.0001, ends_miss: 0.0001 }),
  hop(7, 1, null, 0.4, { kind: "other", reach: 0.0008 }),
  hop(8, 0, "progress", 0.19, { otherwise: false, kind: "stop", reach: 0.0004, ends_hit: 0.0004 }),
];

const policyPlan = (): CraftPlanSummary => {
  const q = geometricQuantiles(0.0004, 0.2);
  return {
    ...craftPlan("Best policy from the fractured base (decides at every step)", 420, q[9], q[17], 0.0004, [
      "- If the item is a normal Siege Crossbow with Physical Damage fractured: use Perfect Essence of Haste.",
      "- Any other item: start over with a new base.",
    ]),
    target: { slot: "Weapon 1", item_class: "Crossbows", base_type: "Siege Crossbow", min_item_level: 80, stats: CRAFT_TARGET.stats, notes: [] },
    figures: "exact",
    p10: q[1],
    unpriced: ["Siege Crossbow"],
    flow: policyFlow,
    flow_approximate: true,
    cost_quantiles: q,
  };
};

const geometricQuantiles = (p: number, each: number) =>
  Array.from({ length: 19 }, (_, i) => Math.max(1, Math.ceil(Math.log(1 - (i + 1) * 0.05) / Math.log(1 - p))) * each);

const crossbowPlan = (): CraftPlanSummary => {
  const q = geometricQuantiles(0.12, 54);
  return {
    ...craftPlan("Fractured base, Perfect Essence of Haste, desecrate", 452, q[9], q[17], 0.12, [
      "1. Buy a Siege Crossbow, item level 80 or more, with Physical Damage fractured.",
      "2. Orb of Alchemy.",
      "3. If the item has Adds Physical Damage, tier 3 or better:",
      "   Use Perfect Essence of Haste.",
      "   Use Orb of Annulment + Omen of Sinistral Annulment until the item has no unwanted suffix (at most 3 times).",
      "   Use Gnawed Jawbone.",
      "   Otherwise: start over with a new base.",
      "4. Stop here.",
    ]),
    target: { slot: "Weapon 1", item_class: "Crossbows", base_type: "Siege Crossbow", min_item_level: 80, stats: CRAFT_TARGET.stats, notes: [] },
    p10: q[1],
    flow: crossbowFlow,
    flow_approximate: true,
    cost_quantiles: q,
  };
};

const CRAFT_VIEW = {
  id: 1,
  source: { kind: "slot", slot: "Weapon 1" },
  name: "Gale Thrower",
  divine_price: 260,
  league: LEAGUE,
  data_origin: { kind: "stale", reason: "index: HTTP 404", since: NOW - 3 * 86_400 },
  buy: [
    { label: "Recommended tier", base_value: 900, price: null, origin: "trade" },
    { label: "Ideal tier", base_value: 3200, price: null, origin: "trade" },
  ],
  plans: {
    target: CRAFT_TARGET,
    base_unit: "Exalted Orb",
    timed_out: false,
    data_version: "0.4.1",
    weights: "data",
    unmatched: [],
    skipped: [{ id: "essence_spam", reason: "no essence gives Critical Hit Chance at this tier" }],
    options: [
      {
        id: "policy_fractured",
        policy: true,
        chance_within_budget: null,
        risk: "unknown",
        notes: ["Solved over every item state reachable with the available currencies."],
        plan: policyPlan(),
      },
      {
        id: "fractured_haste",
        policy: false,
        chance_within_budget: null,
        risk: "medium",
        notes: ["Buy the fractured base once and craft on it: the fractured mod is never removed."],
        plan: { ...crossbowPlan(), unpriced: ["Siege Crossbow"] },
      },
      {
        id: "chaos_spam",
        policy: false,
        chance_within_budget: null,
        risk: "high",
        notes: [],
        plan: { ...craftPlan("Chaos spam", 9400, 6100, 21000, 0.002, ["1. Orb of Alchemy.", "2. Chaos Orb until the target is on the item."]), unpriced: ["Siege Crossbow"] },
      },
    ],
  },
};

const step = (id: string, level: number, act: number, text: string, kind: GuideStep["kind"]): GuideStep => ({ id, level, act, text, kind });

const GUIDE_STEPS: GuideStep[] = [
  step("s1", 86, 4, "Allocate 2 passives toward Lightning Damage (tree: Thunderstruck cluster).", { kind: "passives", nodes: [1, 2] }),
  step("s2", 87, 4, "Swap Lightning Penetration for Elemental Focus on Lightning Arrow.", { kind: "gem", name: "Elemental Focus", action: "swap" }),
  step("s3", 88, 4, "Body Armour: +80 Life, Evasion, both elemental resistances capped.", {
    kind: "gear",
    target: { slots: ["Body Armour"], name: "Dusk Shell", item_class: "Body Armours", base_type: "Hunter Hood Coat", rarity: "rare", unique_name: null, stats: [], item_level: 82, corrupted: false },
  }),
  step("s4", 89, 4, "Allocate the Deadeye notable Far Shot.", { kind: "ascendancy", nodes: [3] }),
  step("s5", 90, 4, "Note: past level 90 the build caps Lightning resistance with the ring.", { kind: "note" }),
];

const upgrade = (slot: string, kind: "buy" | "craft", score: number, cost: number, gpd: number) => ({
  comparison: {
    slot,
    meets_target: score > 0,
    score,
    deltas: [
      { template: "+# to maximum Life", current: 54, candidate: 92, target: 80 },
      { template: "+#% to Lightning Resistance", current: 12, candidate: 38, target: 30 },
    ],
  },
  source:
    kind === "buy"
      ? { kind: "buy" as const, tier: "recommended", price: { origin: "trade" as const, league: LEAGUE, value: cost, unit: "Exalted Orb", low: null, high: null, base_value: cost, listings: 10, url: null } }
      : { kind: "craft" as const, plan: CRAFT_VIEW.plans.options[0].plan as CraftPlanSummary },
  cost,
  gain_per_divine: gpd,
});

const UPGRADES: UpgradeReport = {
  suggestions: [upgrade("Body Armour", "craft", 1.8, 64, 7.3), upgrade("Gloves", "buy", 0.9, 30, 7.8), upgrade("Helmet", "buy", 0.6, 45, 3.5)],
  notes: [],
  expected: {
    view: "expected",
    budget: 520,
    base_unit: "Exalted Orb",
    divine_price: 260,
    total_cost: 139,
    total_gain: 3.3,
    fit_chance: 0.82,
    solver: "exact_dp",
    unpriced: [],
    steps: [
      { suggestion: upgrade("Body Armour", "craft", 1.8, 64, 7.3), marginal_gain: 1.8, cumulative_cost: 64, guide: ["Craft it (plan in Craft)."] },
      { suggestion: upgrade("Gloves", "buy", 0.9, 30, 7.8), marginal_gain: 0.9, cumulative_cost: 94, guide: ["Buy the recommended tier on trade."] },
    ],
  },
  conservative: null,
};

const VENDOR: VendorSearch = {
  preset: "upgrades",
  text: '"\\+(8|9)\\d to max.*l|ghtn.*res"',
  length: 34,
  limit: 250,
  terms: [
    { id: "life", label: "+80 maximum Life", pattern: "\\+(8|9)\\d to max.*l", priority: 1, role: "any", slots: ["Body Armour"], status: "included" },
    { id: "light", label: "Lightning Resistance", pattern: "ghtn.*res", priority: 2, role: "any", slots: ["Gloves"], status: "included" },
  ],
  notes: [],
  note_texts: [],
};

const VERDICT: BuildVerdict = { kind: "upgrade", slot: "Ring 1", reason: "Upgrade for Ring 1: better than the build's Grim Coil by stats (+0.42).",
  reason_text: { code: "verdict_upgrade", params: { slot: "Ring 1", item: "Grim Coil", score: "0.42" } },
};

const SETTINGS: Settings = { ...DEFAULT_SETTINGS, trade_enabled: true, copy_item_notice_seen: true, log_enabled: true };

const day = 86400;
const snap = (ago: number, currency: number, gear: number, counts: Record<string, number>) => ({
  at: NOW - ago * day,
  league: LEAGUE,
  unit: "Exalted Orb",
  divine_price: 260,
  counts,
  currency,
  unpriced: [],
  gear,
  gear_missing: 0,
  gear_priced_at: NOW - ago * day,
  gear_source: "equipped" as const,
  // Each character's own gear (change character-profiles): the active one and an alt.
  characters: { Fenrir: Math.round(gear * 0.8), Lyra: gear - Math.round(gear * 0.8) },
});
// ?wealth=neutral: no active profile (the "Personagem" view shows its neutral state).
const wealthNeutral = new URLSearchParams(location.search).get("wealth") === "neutral";
const WEALTH: WealthView = {
  league: LEAGUE,
  snapshots: [
    snap(6, 410, 520, { "Divine Orb": 1, "Exalted Orb": 150 }),
    snap(4, 690, 610, { "Divine Orb": 2, "Exalted Orb": 170 }),
    snap(2, 980, 820, { "Divine Orb": 3, "Exalted Orb": 200 }),
    snap(0, 1240, 948, { "Divine Orb": 4, "Exalted Orb": 200 }),
  ],
  currencies: ["Chaos Orb", "Exalted Orb", "Divine Orb", "Mirror of Kalandra", "Orb of Annulment", "Fracturing Orb", "Perfect Exalted Orb", "Perfect Chaos Orb", "Vaal Orb", "Regal Orb", "Orb of Alchemy", "Gemcutter's Prism", "Artificer's Orb", "Orb of Augmentation", "Orb of Transmutation"],
  last_counts: { "Divine Orb": 4, "Exalted Orb": 200 },
  held: { "Divine Orb": { count: 4, at: NOW - 3600 }, "Exalted Orb": { count: 200, at: NOW - 2 * 86400 } },
  gear: { value: 948, unit: "Exalted Orb", priced: 6, missing: 1 },
  active: wealthNeutral ? null : "Fenrir",
  active_gear: wealthNeutral ? null : { value: 758, unit: "Exalted Orb", priced: 5, missing: 1 },
};

const LISTING_PRICES: [number, string, string][] = [
  [2.8, "divine", "Divine Orb"], [2.9, "divine", "Divine Orb"], [3.0, "divine", "Divine Orb"], [3.2, "divine", "Divine Orb"], [3.4, "divine", "Divine Orb"],
  [3.5, "divine", "Divine Orb"], [3.6, "divine", "Divine Orb"], [3.8, "divine", "Divine Orb"], [4.0, "divine", "Divine Orb"], [4.2, "divine", "Divine Orb"],
];
const listing = (i: number) => ({
  id: `l${i}`,
  amount: LISTING_PRICES[i][0],
  currency: LISTING_PRICES[i][1],
  currency_name: LISTING_PRICES[i][2],
  indexed: new Date(Date.now() - (i + 1) * 5 * 3600 * 1000).toISOString(),
  seller_status: i % 3 === 0 ? "online" : i % 3 === 1 ? "afk" : null,
  item_level: 78 + (i % 4),
  mods: [
    { kind: "implicit", text: "+24% to Cold Resistance" },
    { kind: "explicit", text: `Adds ${8 + (i % 3)} to ${15 + (i % 4)} Physical Damage to Attacks` },
    { kind: "explicit", text: `+${80 + i} to maximum Life` },
    { kind: "explicit", text: `+${36 + (i % 5)}% to Lightning Resistance` },
    { kind: "explicit", text: "+14 to Intelligence" },
  ],
  can_whisper: i % 2 === 1 && i !== 5,
  instant_buyout: i % 2 === 0,
});
const listingsPage = (shown: number) => ({
  league: LEAGUE,
  search_id: "preview-search",
  total: 34,
  listings: Array.from({ length: shown }, (_, i) => listing(i)),
  has_more: true,
  url: "https://www.pathofexile.com/trade2/search/poe2/Standard/preview-search",
  filters,
  skipped_mods: ["+18 to Dexterity"],
});

const PREVIEW_BUILD_MARKS: Record<string, string[]> = {};

export const COMMANDS: Record<string, unknown> = {
  get_wealth_target: new URLSearchParams(location.search).get("item") === "omen"
    ? { currency: "Omen of Amelioration", stack: 10, held: { count: 10, at: 1_790_000_000 }, check_id: 1 }
    : null,
  check_price: null,
  get_item_search: { filters, skipped_mods: ["+18 to Dexterity"] },
  get_listings: listingsPage(10),
  craft_listings: listingsPage(10),
  more_listings: listingsPage(10),
  copy_whisper: null,
  open_trade_page: null,
  get_settings: SETTINGS,
  set_settings: (a: unknown) => (a as { settings: Settings }).settings,
  get_hotkey_issues: [],
  get_log_status: {
    kind: "watching",
    path: "C:\\Games\\Path of Exile 2\\logs\\Client.txt",
    status: { state: "reading" },
    progress: { character: null, class: null, level: null, area: "Kingsmarch", area_level: 79, switches: 1, manual: false, source: null, confirm: null, unsure: false, suggestion: null, hint: null },
  },
  get_build: BUILD,
  // The picker's saves (change character-profiles): accepted, nothing else changes here.
  pick_log_character: null,
  answer_log_character: null,
  set_active_character: null,
  // Builds per profile (change character-profiles): "copy a build from another character", on click only.
  list_builds: [
    { id: "p::Old_Mercenary", owner: "Old_Mercenary", league: null, label: "Witch Hunter · 96 · Explosive Grenade", saved_at: 1_789_000_000, archived: false },
    { id: "a:0", owner: null, league: null, label: "Deadeye · 92 · Lightning Arrow", saved_at: 1_780_000_000, archived: true },
  ],
  choose_build: BUILD,
  // The Build view's export actions (change build-export).
  copy_build_code: null,
  export_build_file: {
    file_name: "Witchhunter Explosive Grenade.build",
    folder: "C:\\Users\\Exile\\Documents\\My Games\\Path of Exile 2\\BuildPlanner",
    in_planner: true,
    report: { passives: 118, passives_skipped: 0, gems: 41, gems_skipped: 2, granted: 1, slots: 14, slots_skipped: 0, ascendancy_skipped: false, no_game_data: false },
    data_version: "1.0.0.2.3",
  },
  open_build_export_folder: null,
  classify_item: (args: unknown) => {
    const cls = (args as { item: { item_class: string | null } }).item.item_class ?? "";
    const [kind, actions] = KIND_OF[cls] ?? ["gear", ["filters", "price", "listings", "craft", "buy", "use_as_current", "set_build_target"]];
    const gear = kind === "gear";
    return { kind, actions, uncut: false, slots: gear ? ["Ring 1", "Ring 2"] : [], effect: kind === "omen" ? ["While this item is active in your inventory will prevent 75% of Experience loss when you die"] : [] };
  },
  get_build_edits: { targets: [{ slot: "Helmet", name: "Doom Crown" }], gems: [{ name: "Chain", support: true, level: 20, quality: 0 }] },
  gem_in_build: { name: "Lightning Arrow", uses: [{ label: null, skills: ["Lightning Arrow"], main: true, support: false }], local: false },
  // ?tree=none|diverged|dropped: the live passive tree states of the Build view.
  get_live_tree: () => {
    const state = new URLSearchParams(location.search).get("tree");
    const recent = [
      { allocate: true, name: "Careful Aim" },
      { allocate: true, name: "Heavy Ammunition" },
      { allocate: false, name: "Movement Speed" },
      { allocate: true, name: "Adrenaline Rush" },
      { allocate: true, name: "Stun Buildup" },
    ];
    return {
      has_tree: true,
      changes: state === "none" ? 0 : 12,
      recent: state === "none" ? [] : recent,
      diverged: state === "diverged",
      pending: 0,
      dropped: state === "dropped" ? 3 : 0,
    };
  },
  get_gear: () => {
    const done = { "Weapon 1": "Gale Thirst", Helmet: "Corpse Visor" };
    const session = (mismatch: boolean) => ({
      character: { name: "Fenrir", class: "Deadeye" },
      steps: walkSteps(done, ["Weapon 2"], "Body Armour"),
      current: "Body Armour",
      mismatch: mismatch ? { slot: "Body Armour", item: "Wanderlust", item_class: "Boots" } : null,
      done: false,
      single: false,
    });
    if (GEAR_STATE === "walk") return savedGear(session(false));
    if (GEAR_STATE === "mismatch") return savedGear(session(true));
    if (GEAR_STATE === "ask") return { ...savedGear(null), active: null, characters: [], log_class: "Deadeye", unsure: true };
    // ?gear=neutral: a login the log could not tie to anyone; the league has two profiles.
    if (GEAR_STATE === "neutral") {
      const base = savedGear(null);
      const lyra = { name: "Lyra", class: "Invoker", level: 64, league: "Dawn of the Hunt", has_build: true, updated_at: NOW_S - 9 * DAY, slots: [], empty: [] };
      return { ...base, active: null, unsure: true, characters: [...base.characters, lyra] };
    }
    if (GEAR_STATE === "saved") return savedGear(null);
    if (GEAR_STATE === "both") return { ...savedGear(null), has_code: true };
    // Default: the active profile with its imported build and no captured gear.
    const base = savedGear(null);
    return { ...base, characters: base.characters.map((c) => ({ ...c, slots: [], has_build: true })), has_code: true };
  },
  capture_start: () => {
    if (GEAR_STATE === "ask") throw "unknown_character";
    return null;
  },
  item_slots: ["Ring 1", "Ring 2"],
  get_build_verdict: VERDICT,
  get_build_cost: (args: unknown) => {
    if ((args as { set?: string } | undefined)?.set !== "gear") return BUILD_COST;
    const cheap = { ...BUILD_COST, slots: BUILD_COST.slots.slice(1, 4).map((sc) => ({ ...sc, name: "Worn " + sc.name })) };
    return { ...cheap, totals: { budget: { value: 60, missing: 0 }, recommended: { value: 165, missing: 0 }, ideal: { value: 830, missing: 0 } } };
  },
  get_current_equipment: [
    eq("Helmet", 101, "Worn Visor", "Trapper Hood", "rare"),
    eq("Body Armour", 102, "Old Shell", "Hunter Hood Coat", "rare"),
    eq("Gloves", 103, "Plain Bracers", "Firm Bracers", "magic"),
    eq("Boots", 104, "Wanderlust", "Lattice Sandals", "unique"),
  ],
  compare_gear: [
    { slot: "Weapon 1", current: null, current_rarity: null, build: "Gale Thirst", build_rarity: "rare", comparison: null },
    {
      slot: "Helmet",
      current: "Worn Visor",
      current_rarity: "rare",
      build: "Corpse Visor",
      build_rarity: "rare",
      comparison: {
        slot: "Helmet",
        deltas: [
          { template: "+# to maximum Life", current: 90, candidate: 62, target: 90 },
          { template: "+#% to Lightning Resistance", current: 35, candidate: 12, target: 35 },
        ],
        meets_target: false,
        score: -8,
      },
    },
    { slot: "Boots", current: "Wanderlust", current_rarity: "unique", build: "Wanderlust", build_rarity: "unique", comparison: { slot: "Boots", deltas: [], meets_target: true, score: 0 } },
  ],
  get_build_price_state: { running: false, cancelling: false, progress: null },
  get_game_names: { "Orb of Alchemy": "Orbe de Alquimia" },
  craft_start: { source: { kind: "slot", slot: "Weapon 1" }, name: "Gale Thrower", target: CRAFT_TARGET, reason: null },
  craft_currencies: [
    { name: "Orb of Transmutation", base_value: 0.1 },
    { name: "Regal Orb", base_value: 0.6 },
    { name: "Exalted Orb", base_value: 1 },
  ],
  craft_catalog: {
    classes: ["Body Armours", "Crossbows", "Rings", "Staves"],
    bases: [
      { name: "Siege Crossbow", class: "Crossbows" },
      { name: "Gale Thrower", class: "Crossbows" },
      { name: "Onslaught Core", class: "Crossbows" },
      { name: "Hunter Hood Coat", class: "Body Armours" },
      { name: "Dusk Shell", class: "Body Armours" },
      { name: "Sapphire Ring", class: "Rings" },
      { name: "Iron Ring", class: "Rings" },
      { name: "Ashen Staff", class: "Staves" },
    ],
    families: ["Marksman", "Decay"],
  },
  craft_mod_pool: (args: unknown) => {
    const level = (args as { itemLevel?: number } | undefined)?.itemLevel ?? 82;
    const mod = (template: string, affix: "prefix" | "suffix", tiers: number, best: number, desecrated = false) => ({
      template,
      group: template,
      affix,
      tiers,
      best_tier: best,
      desecrated,
    });
    return [
      mod("#% increased Physical Damage", "prefix", 9, level >= 82 ? 1 : 3),
      mod("Adds # to # Physical Damage", "prefix", 9, level >= 82 ? 1 : 3),
      mod("+# to Level of all Projectile Skills", "prefix", 3, level >= 80 ? 1 : 2),
      mod("Adds # to # Fire Damage", "prefix", 8, 1),
      mod("Adds # to # Cold Damage", "prefix", 8, 1),
      mod("Adds # to # Lightning Damage", "prefix", 8, 1),
      mod("#% increased Attack Speed", "suffix", 8, level >= 77 ? 1 : 2),
      mod("+#% to Critical Hit Chance", "suffix", 8, level >= 79 ? 1 : 3),
      mod("+# to Accuracy Rating", "suffix", 8, 1),
      mod("#% of Damage is taken from Mana before Life", "suffix", 3, 1, true),
    ];
  },
  craft_presets: () => [
    { id: "flat_elemental_damage", members: ["Adds # to # Fire Damage", "Adds # to # Cold Damage", "Adds # to # Lightning Damage"] },
    { id: "flat_damage", members: ["Adds # to # Physical Damage", "Adds # to # Fire Damage", "Adds # to # Cold Damage", "Adds # to # Lightning Damage"] },
    { id: "critical", members: ["+#% to Critical Hit Chance", "+#% to Critical Damage Bonus"] },
  ],
  craft_validate_custom: (args: unknown) => {
    const t = (args as { target?: { stats: { kind: string }[] } } | undefined)?.target;
    const suffixes = t?.stats.filter((s) => s.kind === "suffix").length ?? 0;
    return suffixes > 3 ? [{ code: "too_many", affix: "suffix", max: 3, have: suffixes }] : [];
  },
  // A broadened target is cheaper (preview numbers, not the planner's).
  craft_plan: (args: unknown) => {
    const t = (args as { target?: { groups?: unknown[]; stats: unknown[] } } | undefined)?.target;
    if (!t?.groups?.length) return CRAFT_VIEW;
    const k = 0.37;
    const v = JSON.parse(JSON.stringify(CRAFT_VIEW));
    const scale = (o: Record<string, unknown>) => {
      for (const f of ["expected_cost", "cost_std_dev", "p10", "p50", "p90"]) if (typeof o[f] === "number") o[f] = (o[f] as number) * k;
      if (Array.isArray(o.cost_quantiles)) o.cost_quantiles = (o.cost_quantiles as number[]).map((x) => x * k);
      if (typeof o.success_chance === "number") o.success_chance = Math.min(0.95, (o.success_chance as number) / k);
    };
    for (const o of v.plans.options) scale(o.plan);
    v.plans.target = { ...v.plans.target, groups: t.groups, stats: t.stats };
    return v;
  },
  get_active_guide: ACTIVE_GUIDE,
  hud_guide_expand: true,
  hud_guide_unlock: true,
  hud_guide_drag: true,
  hud_guide_layout: true,
  guide_window_reset: true,
  active_guide_show: null,
  active_guide_tick: null,
  active_guide_mark_zone: null,
  // The Guide tab's marks, per character (R-GUI-003): kept in memory in the preview.
  get_build_guide_marks: (a: { build: string; character?: string | null }) => ({
    character: a.character ?? "Rise of the Abyssal\u0000Fenrir",
    marks: PREVIEW_BUILD_MARKS[a.build] ?? [],
  }),
  set_build_guide_marks: (a: { build: string; marks: string[]; adopt?: boolean }) => {
    const now = a.adopt ? [...new Set([...(PREVIEW_BUILD_MARKS[a.build] ?? []), ...a.marks])] : a.marks;
    PREVIEW_BUILD_MARKS[a.build] = now;
    return now;
  },
  get_guide: {
    steps: GUIDE_STEPS,
    position: { level: 87, area: "Kingsmarch", done: 0, next: GUIDE_STEPS },
    level_source: "log",
    typed_level: null,
    tree: { loaded: true, game_version: "0.4", note: null },
    gear: [
      {
        slots: ["Body Armour"],
        level: 87,
        fraction: 0.8,
        now_text: "+70 Life, Evasion, Lightning and Cold Resistance",
        now_stats: [{ stat: "life", min: 70, label: "+70 to maximum Life" }],
        goal: GUIDE_STEPS[2].kind.kind === "gear" ? GUIDE_STEPS[2].kind.target : (null as never),
        goal_level: 80,
        goal_wearable: true,
        goal_budget: 90,
        goal_unit: "Exalted Orb",
      },
    ],
  },
  filter_folder_status: {
    confirmed: "C:\\Users\\you\\Documents\\My Games\\Path of Exile 2",
    proposed: "C:\\Users\\you\\Documents\\My Games\\Path of Exile 2",
    proposed_exists: true,
    confirmed_exists: true,
    can_save: true,
  },
  filter_list: [
    { name: "NeverSink's filter 2 - 2-SEMI-STRICT.filter", size: 252688, modified: 1796083200, too_large: false },
    { name: "my-leveling.filter", size: 18200, modified: 1795000000, too_large: false },
  ],
  filter_neversink_status: {
    version: "0.10.4a",
    license: "MIT",
    repository: "https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2",
    files: [0, 1, 2, 3, 4, 5, 6].map((i) => ({ strictness: i, label: `${i}`, size: 252000, cached: i === 2 })),
  },
  filter_preview: {
    base: {
      name: "NeverSink's filter 2 - 2-SEMI-STRICT.filter",
      size: 252688,
      info: { version: "0.10.4", kind: "2-SEMI-STRICT", style: "DEFAULT", author: "NeverSink", shows: 428, hides: 19, continues: 39, imports: 0 },
    },
    needs_download: false,
    generated: {
      blocks: [
        { reason: "unique_mid", text: '# exiled: your build\'s unique bases worth a mid-tier price\nShow\n  Rarity Unique\n  BaseType == "Hunter Hood"\n  SetFontSize 40\n', entries: 1 },
        { reason: "price_top", text: '# exiled: top-tier currency (from 1 Divine Orb)\nShow\n  BaseType == "Mirror of Kalandra" "Divine Orb"\n  SetFontSize 45\n', entries: 2 },
        { reason: "price_mid", text: '# exiled: mid-tier currency (from 10 Exalted Orbs)\nShow\n  BaseType == "Chaos Orb" "Orb of Annulment"\n  SetFontSize 40\n', entries: 2 },
        { reason: "build_bases", text: '# exiled: bases your build wears\nShow\n  BaseType == "Dualstring Bow" "Hunter Hood"\n  SetFontSize 40\n', entries: 2 },
        { reason: "build_classes", text: '# exiled: rare items of the classes your build wears\nShow\n  Class == "Bows" "Helmets"\n  Rarity Rare\n', entries: 2 },
      ],
      warnings: [],
      build_classes: ["Bows", "Helmets", "Quivers"],
      build_bases: ["Dualstring Bow", "Hunter Hood"],
      thresholds: { top: 260, mid: 10 },
    },
    output_name: "exiled - NeverSink's filter 2 - 2-SEMI-STRICT.filter",
    has_build: true,
    price_league: LEAGUE,
  },
  filter_save: "exiled - NeverSink's filter 2 - 2-SEMI-STRICT.filter",
  get_upgrade_context: { has_build: true, has_cost: true, slots: ["Weapon 1", "Helmet", "Body Armour", "Gloves", "Boots", "Ring 1", "Amulet"], checked: null },
  suggest_upgrades: UPGRADES,
  get_upgrade_needs: [
    { slot: "Body Armour", score: 1.8 },
    { slot: "Gloves", score: 0.9 },
    { slot: "Helmet", score: 0.6 },
  ],
  vendor_search: VENDOR,
  get_leagues: {
    leagues: [
      { name: LEAGUE, current: true },
      { name: "Hardcore", current: false },
    ],
    ended: null,
  },
  has_api_key: false,
  get_agent_history: [],
  // ?telemetry=on shows the state after accepting the terms with Craft and App usage on;
  // ?telemetry=changed an older consent the new terms ask again for (the consent screen).
  get_telemetry: () => {
    const mode = new URLSearchParams(location.search).get("telemetry");
    const on = mode === "on";
    return {
      state: on ? "on" : mode === "changed" ? "needs_consent" : "off",
      terms_version: 2,
      offered_data_types: ["crafting_outcomes", "app_usage", "gameplay"],
      data_types: on ? ["crafting_outcomes", "app_usage"] : [],
      accepted_at: on ? "2026-12-11T18:00:00Z" : null,
      has_install_id: on,
      install_id: "3f9a1c5e7b2d4086a1f3c9e5d7b20486",
      queued: on ? 2 : 0,
      queued_events: on ? 4 : 0,
      last_sent_at: null,
      last_error: null,
      weights_origin: "data",
    };
  },
  get_telemetry_events: { envelope: '{"install_id":"3f9a1c5e7b2d4086a1f3c9e5d7b20486","app_version":"1.0.0","terms_version":2,"data_types":["crafting_outcomes","app_usage"]}', total: 7, lines: [
    { kind: "usage", at: 1796000300, json: '{"at":1796000300,"weight":1,"character":null,"event":{"type":"hub_action","action":"check_price"}}' },
    { kind: "usage", at: 1796000290, json: '{"at":1796000290,"weight":1,"character":null,"event":{"type":"view_time","view":"craft","secs":42}}' },
    { kind: "usage", at: 1796000248, json: '{"at":1796000248,"weight":1,"character":null,"event":{"type":"view_opened","view":"craft"}}' },
    { kind: "craft", at: null, json: '{"type":"check","item_class":"Rings","base":"Ruby Ring","item_level":75,"rarity":"rare","mods":[{"key":"+# to maximum Life","affix":"prefix","tier":2,"fractured":false}]}' },
  ] },
  copy_telemetry_id: null,
  // The consent screen's answers: every kind on, or everything off; the links open nothing here.
  accept_telemetry_terms: (args: unknown) => {
    const dataTypes = (args as { dataTypes?: string[] })?.dataTypes ?? [];
    return {
      state: "on",
      terms_version: 2,
      offered_data_types: ["crafting_outcomes", "app_usage", "gameplay"],
      data_types: dataTypes,
      accepted_at: "2026-12-13T18:00:00Z",
      has_install_id: true,
      install_id: "3f9a1c5e7b2d4086a1f3c9e5d7b20486",
      queued: 0,
      queued_events: 0,
      last_sent_at: null,
      last_error: null,
      weights_origin: "data",
    };
  },
  turn_off_telemetry: {
    state: "off",
    terms_version: 2,
    offered_data_types: ["crafting_outcomes", "app_usage", "gameplay"],
    data_types: [],
    accepted_at: null,
    has_install_id: true,
    install_id: "3f9a1c5e7b2d4086a1f3c9e5d7b20486",
    queued: 0,
    queued_events: 0,
    last_sent_at: null,
    last_error: null,
    weights_origin: "data",
  },
  open_legal_page: null,
  pending_update: null,
  get_wealth: WEALTH,
  get_currency_rates: {
    league: LEAGUE,
    unit: "Exalted Orb",
    divine_price: 260,
    units: [
      { name: "Exalted Orb", value: 1 },
      { name: "Chaos Orb", value: 0.08 },
      { name: "Divine Orb", value: 260 },
    ],
    icons: {
      "Exalted Orb": "https://web.poecdn.com/gen/image/WzI1LDE0LHsiZiI6IjJESXRlbXMvQ3VycmVuY3kvQ3VycmVuY3lBZGRNb2RUb1JhcmUiLCJzY2FsZSI6MSwicmVhbG0iOiJwb2UyIn1d/ad7c366789/CurrencyAddModToRare.png",
      "Chaos Orb": "https://web.poecdn.com/gen/image/WzI1LDE0LHsiZiI6IjJESXRlbXMvQ3VycmVuY3kvQ3VycmVuY3lSZXJvbGxSYXJlIiwic2NhbGUiOjEsInJlYWxtIjoicG9lMiJ9XQ/c0ca392a78/CurrencyRerollRare.png",
      "Divine Orb": "https://web.poecdn.com/gen/image/WzI1LDE0LHsiZiI6IjJESXRlbXMvQ3VycmVuY3kvQ3VycmVuY3lNb2RWYWx1ZXMiLCJzY2FsZSI6MSwicmVhbG0iOiJwb2UyIn1d/2986e220b3/CurrencyModValues.png",
      "Orb of Alchemy": "https://web.poecdn.com/gen/image/WzI1LDE0LHsiZiI6IjJESXRlbXMvQ3VycmVuY3kvQ3VycmVuY3lVcGdyYWRlVG9SYXJlIiwic2NhbGUiOjEsInJlYWxtIjoicG9lMiJ9XQ/9b80b44821/CurrencyUpgradeToRare.png",
      "Perfect Essence of Haste": "https://web.poecdn.com/placeholder/essence.png",
    },
  },
  // Real icons, as the app shows them: the preview server fetches the image from GGG's CDN once,
  // keeps it only in ~/.cache/exiled-preview-icons (outside the repo) and serves it back; offline
  // or unknown URLs fail like an uncached icon, so the abbreviation shows.
  get_icon: async (a: unknown) => {
    const url = String((a as { url?: unknown }).url ?? "");
    const res = await fetch(`/__icon?url=${encodeURIComponent(url)}`);
    if (!res.ok) throw new Error("icon not cached");
    const blob = await res.blob();
    return await new Promise<string>((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result));
      r.onerror = () => reject(new Error("icon not cached"));
      r.readAsDataURL(blob);
    });
  },
  get_unit_prefs: { default_unit: "Divine Orb", views: { craft: "Exalted Orb" } },
  // A unit picked in the preview sticks for the session, as `set_view_unit` saves it in the app.
  set_view_unit: (a: unknown) => {
    const { view, unit } = a as { view: string; unit: string };
    const prefs = COMMANDS.get_unit_prefs as { default_unit: string; views: Record<string, string> };
    prefs.views[view] = unit;
    return structuredClone(prefs);
  },
  check_hotkeys: (a: unknown) => ({ hotkeys: (a as { hotkeys: unknown }).hotkeys, problems: [] }),
};

const SELECTED_ONLY = new URLSearchParams(location.search).get("state") === "selected";

// ?item=gem|rune|waystone|unknown|currency|omen (omen: priced, with its Wealth target) (with &state=selected): the hub for each kind of item.
const ITEM_KIND = new URLSearchParams(location.search).get("item");
const base = { ...ring, modifiers: [], item_level: null, stack_size: null, corrupted: false, unidentified: false };
const OTHER_ITEMS: Record<string, Item> = {
  gem: { ...base, item_class: "Skill Gems", rarity: "gem", name: null, base_type: "Lightning Arrow", gem_level: 18, quality: 12 } as Item,
  rune: {
    ...base,
    item_class: "Augment",
    rarity: "currency",
    name: null,
    base_type: "Farrul's Rune of the Hunt",
    stack_size: { current: 2, max: 10 },
    properties: [{ name: "Martial Weapon", value: "50% increased Attack Damage against Rare or Unique Enemies", augmented: false }],
  } as Item,
  waystone: { ...base, item_class: "Waystones", rarity: "rare", name: "Gloom Pit", base_type: "Waystone (Tier 6)", item_level: 76 } as Item,
  currency: { ...base, item_class: "Stackable Currency", rarity: "currency", name: null, base_type: "Divine Orb", stack_size: { current: 3, max: 20 } } as Item,
  omen: {
    ...base,
    item_class: "Omen",
    rarity: "currency",
    name: null,
    base_type: "Omen of Amelioration",
    stack_size: { current: 10, max: 10 },
    properties: [],
  } as Item,
  unknown: { ...base, item_class: "Pieces of Cheese", rarity: "normal", name: null, base_type: "Old Cheese" } as Item,
};
const KIND_OF: Record<string, [string, string[]]> = {
  "Skill Gems": ["skill_gem", ["price", "gem_info", "gem_in_build", "add_gem_to_build"]],
  Augment: ["rune", ["price", "update_wealth", "what_it_does"]],
  Waystones: ["waystone", ["filters", "price", "listings", "craft", "buy"]],
  "Stackable Currency": ["currency", ["price", "update_wealth"]],
  Omen: ["omen", ["price", "update_wealth", "what_it_does"]],
  "Pieces of Cheese": ["unknown", ["not_copyable"]],
};

export const EVENTS: Record<string, unknown> = {
  check: ITEM_KIND === "omen"
    ? {
        status: "priced",
        item: OTHER_ITEMS.omen,
        quote: { source: "poe2scout", fetched_at: null, ninja_unreachable: false, source_url: null, league: "Runes of Aldur", value: 126, unit: "Exalted Orb", icon: null, low: 96.16, high: 232.84, volume: 54, skipped_mods: [], filters: null },
      }
    : ITEM_KIND && OTHER_ITEMS[ITEM_KIND] ? { status: "parsed", item: OTHER_ITEMS[ITEM_KIND], pricing: false } : SELECTED_ONLY ? { status: "parsed", item: ring, pricing: false } : CHECK,
};
