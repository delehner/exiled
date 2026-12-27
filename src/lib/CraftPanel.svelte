<script lang="ts">
  import NumberField from "./ui/NumberField.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Hint from "./Hint.svelte";
  import { formatDate, formatNumber, t, type MessageKey } from "./i18n/index.svelte";
  import { reasonText, type ErrorCode } from "./i18n/errors";
  import { textOf, textsOf, type RustText } from "./i18n/text";
  import { slotName as slotLabel } from "./i18n/names";

  // Craft view (issue #67): the best ways to craft a build slot or the last checked item,
  // and "buy vs craft".
  //
  // Policy: opening the view or planning reads only the poe2scout currency prices (no
  // trade request); plans run in the backend off the UI thread, with a time budget and
  // Cancel. A trade search happens only on a click on "Search buy price" (one search + one
  // fetch, ADR 0005). The target is edited here only as a local filter. Every number is an
  // estimate from the crafting data, labelled with where its weights come from.
  import { invoke } from "@tauri-apps/api/core";
  import { trackCraft } from "./telemetry";
  import { untrack } from "svelte";
  import type { ItemSource } from "./nav.svelte";
  import { navigate } from "./nav.svelte";
  import { customTarget } from "./craftCustomStore.svelte";
  import CraftGroupEditor from "./CraftGroupEditor.svelte";
  import { PRESET_NAME, broaden, maxCount, presetOf, toOne } from "./craftGroups";
  import { fmtIn, loadMoney, money as units, moneyIn, unitOf } from "./moneyStore.svelte";
  import Money from "./Money.svelte";
  import ListingsList from "./ListingsList.svelte";
  import { describeSearchError } from "./searchError";
  import UnitSelect from "./UnitSelect.svelte";
  import CraftPlanView from "./CraftPlanView.svelte";
  import Chip from "./ui/Chip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Toggle from "./settings/Toggle.svelte";
  import GameIcon from "./GameIcon.svelte";
  import InfoTip from "./InfoTip.svelte";
  import RangeBar from "./RangeBar.svelte";
  import CraftIcon from "./CraftIcon.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { iconOf } from "./moneyStore.svelte";
  import CraftEffects from "./CraftEffects.svelte";
  import { dropGroups, dropStats, issueGroups, issueMessage, issueStats, reduceTo, rowsOf } from "./craftIssues";
  import type {
    CraftError,
    CraftGroup,
    CraftIssue,
    CraftPlanOption,
    CraftPlans,
    CraftRequest,
    CraftPreset,
    CraftTarget,
    PoolMod,
    Price,
    PriceOrigin,
    StatTarget,
    WeightsOrigin,
  } from "./domain";
  import type { ListingsPage } from "./types";

  /** The largest budget or price typed here (crafting.rs refuses more). */
  const BUDGET_MAX = 10_000_000;

  let {
    source,
    clickThrough,
    tradeEnabled,
    onopensettings,
  }: {
    source: ItemSource;
    clickThrough: boolean;
    tradeEnabled: boolean;
    onopensettings: () => void;
  } = $props();

  interface CraftStart {
    source: ItemSource;
    name: string;
    target: CraftTarget | null;
    reason: string | null;
    reason_text?: RustText | null;
    note_texts?: RustText[];
  }
  interface BuyOption {
    label: string;
    base_value: number | null;
    price: Price | null;
    origin: PriceOrigin | null;
  }
  interface CraftView {
    id: number;
    source: ItemSource;
    name: string;
    plans: CraftPlans;
    buy: BuyOption[];
    divine_price: number | null;
    league: string;
    /** `crafting::remote::DataOrigin`. */
    data_origin:
      | { kind: "downloaded" }
      | { kind: "current" }
      | { kind: "stale"; reason: string; since?: number | null }
      | { kind: "bundled"; reason: string };
  }
  interface CraftFailure {
    id: number;
    message_text?: RustText | null;
    error: CraftError | null;
    message: string;
  }
  interface CurrencyOption {
    name: string;
    base_value: number | null;
  }
  interface SearchError {
    message: string;
    /** `message` as a code for the overlay's language (pricing::ErrorCode). */
    code?: ErrorCode | null;
    wait_secs: number | null;
    no_listings: boolean;
  }
  /** A target mod as the view edits it: one stat line, or the lines of a hybrid mod (`stat` is
   * the first, `extra` the others; one tier and one checkbox for all). */
  interface EditStat {
    stat: StatTarget;
    extra: StatTarget[];
    on: boolean;
  }

  /** A broadened target as the view edits it. */
  interface EditGroup {
    id: number;
    group: CraftGroup;
    on: boolean;
  }

  let start = $state<CraftStart | null>(null);
  let startError = $state<string | null>(null);
  let stats = $state<EditStat[]>([]);
  let groups = $state<EditGroup[]>([]);
  /** The group whose editor is open. */
  let editing = $state<number | null>(null);
  let nextGroupId = 1;
  /** What the base can roll and the presets over it, for the group editor (nothing is searched online). */
  let pool = $state<PoolMod[]>([]);
  let presets = $state<CraftPreset[]>([]);
  /** Why the last plan was refused, and which row of `stats` each stat the plan was sent
   * with came from (the issues point at the sent stats). */
  let issues = $state<CraftIssue[]>([]);
  let sentRows = $state<number[]>([]);
  /** Which chip of `groups` each group sent with the plan came from (issues point at the sent groups). */
  let sentGroups = $state<EditGroup[]>([]);
  let itemLevel = $state<number | null>(null);
  let budget = $state<number | null>(null);
  /** Price of a base with the fractured target mod (base unit), when the player knows it. */
  let fracturedPrice = $state<number | null>(null);
  let currencies = $state<CurrencyOption[]>([]);
  let owned = $state<string[]>([]);
  let ownedOpen = $state(false);
  /** The "Ajustes do plano" panel (tier, fractured base, budget, currencies): folded by default. */
  let settingsOpen = $state(false);
  /** Every buy price found, under the two tiles. */
  let pricesOpen = $state(false);

  let view = $state<CraftView | null>(null);
  let failure = $state<string | null>(null);
  let running = $state(false);
  let open = $state<string | null>(null);
  let skippedOpen = $state(false);
  let costlyOpen = $state(false);
  /** The written steps instead of the diagram. */
  let writtenSteps = $state(false);

  let searching = $state(false);
  let searchError = $state<string | null>(null);

  /** Latest request; older answers are ignored. */
  let requestSeq = 0;
  /** The backend answers every plan within its own hard limit (at most ~2 min with a 60 s
   * budget); past this the view stops waiting anyway, so the spinner never stays. */
  const PLAN_WATCHDOG_MS = 150_000;
  /** After Cancel the backend answers within ~2 s (with what it priced so far). */
  const CANCEL_WATCHDOG_MS = 5_000;
  let watchdog: ReturnType<typeof setTimeout> | null = null;

  function clearWatchdog() {
    if (watchdog !== null) clearTimeout(watchdog);
    watchdog = null;
  }

  /** Stops waiting for request `seq` and shows `message`. */
  function giveUp(seq: number, message: string) {
    if (seq !== requestSeq || !running) return;
    requestSeq++;
    running = false;
    failure = message;
    clearWatchdog();
  }

  $effect(() => {
    // Re-run when the source changes (another slot, a new check).
    // Only `source` is a dependency: what `load` reads must not re-run it.
    const src = source;
    untrack(() => load(src));
  });

  async function load(src: ItemSource) {
    start = null;
    startError = null;
    view = null;
    failure = null;
    try {
      const s: CraftStart =
        src.kind === "custom"
          ? { source: src, name: customTarget().base_type ?? "", target: customTarget(), reason: null }
          : await invoke<CraftStart>("craft_start", { source: src });
      start = s;
      const lines = s.target?.stats ?? [];
      stats = rowsOf(lines).map((row) => ({
        stat: { ...lines[row[0]] },
        extra: row.slice(1).map((i) => ({ ...lines[i] })),
        on: true,
      }));
      issues = [];
      groups = (s.target?.groups ?? []).map((group) => ({ id: nextGroupId++, group: structuredClone($state.snapshot(group)), on: true }));
      editing = null;
      itemLevel = s.target?.min_item_level ?? null;
      fracturedPrice = null;
      fracturedError = null;
      if (s.target) plan();
    } catch (e) {
      startError = String(e);
    }
    if (!currencies.length) {
      invoke<CurrencyOption[]>("craft_currencies")
        .then((c) => (currencies = c))
        .catch((e) => console.warn("could not read the crafting currencies", e));
    }
  }

  /** The stats the plan is sent with: every line of the checked rows, a hybrid's lines
   * with the tier of its row; `rows[k]` is the row the k-th stat comes from. */
  function sentStats(): { stats: StatTarget[]; rows: number[] } {
    const out: StatTarget[] = [];
    const rows: number[] = [];
    stats.forEach((s, row) => {
      if (!s.on) return;
      out.push({ ...s.stat });
      rows.push(row);
      for (const e of s.extra) {
        out.push({ ...e, max_tier: s.stat.max_tier, min: s.stat.min });
        rows.push(row);
      }
    });
    return { stats: out, rows };
  }

  function editedTarget(): CraftTarget | null {
    if (!start?.target) return null;
    const sent = sentStats();
    sentRows = sent.rows;
    sentGroups = groups.filter((g) => g.on && g.group.members.length);
    return {
      ...start.target,
      min_item_level: itemLevel && itemLevel > 0 ? Math.round(itemLevel) : null,
      stats: sent.stats,
      // The plan names a group in the overlay's language.
      groups: sentGroups.map((g) => ({ ...$state.snapshot(g.group), label: groupName(g.group) })),
    };
  }

  /** "Elemental resistance (any)" for a preset's own mods, else "any of N mods". */
  function groupName(g: CraftGroup): string {
    const p = presetOf(g, presets) ?? (g.preset ? { id: g.preset } : null);
    if (p && PRESET_NAME[p.id]) return t(PRESET_NAME[p.id]);
    if (g.members.length === 1) return g.members[0].template;
    return t("craft.group.custom", { n: g.members.length });
  }

  // The base's pool and presets, for the group editor and the "Broaden" button.
  $effect(() => {
    const base = start?.target?.base_type ?? null;
    const level = itemLevel && itemLevel > 0 ? Math.min(100, Math.round(itemLevel)) : 82;
    if (!base) {
      pool = [];
      presets = [];
      return;
    }
    let stale = false;
    const effects = $state.snapshot(start?.target?.effects ?? []);
    invoke<PoolMod[]>("craft_mod_pool", { base, itemLevel: level, effects })
      .then((p) => !stale && (pool = p))
      .catch((e) => !stale && ((pool = []), console.warn("could not read the mod pool", e)));
    invoke<CraftPreset[]>("craft_presets", { base, itemLevel: level, effects })
      .then((p) => !stale && (presets = p))
      .catch((e) => !stale && ((presets = []), console.warn("could not read the presets", e)));
    return () => (stale = true);
  });

  /** One chip becomes a group: the first preset that lists it, its mods ticked, N = 1. */
  function broadenStat(s: EditStat) {
    const group = broaden(s.stat, pool, presets);
    stats = stats.filter((x) => x !== s);
    const id = nextGroupId++;
    groups = [...groups, { id, group, on: s.on }];
    editing = id;
  }

  /** A group from nothing: any elemental resistance when the base has it, else the first preset. */
  function addGroup() {
    const preset = presets.find((p) => p.id === "elemental_resistance") ?? presets[0];
    const members = preset ? preset.members : [];
    const group: CraftGroup = {
      count: 1,
      members: members.map((tpl) => {
        const m = pool.find((x) => x.template === tpl && !x.desecrated);
        return { template: tpl, min: null, max_tier: null, kind: m?.affix ?? "explicit", values: [], origin: "rolled", weight: 1 };
      }),
      preset: preset?.id ?? null,
      label: null,
    };
    const id = nextGroupId++;
    groups = [...groups, { id, group, on: true }];
    editing = id;
  }

  function groupToOne(g: EditGroup) {
    const one = toOne(g.group);
    groups = groups.filter((x) => x !== g);
    if (one) stats = [...stats, { stat: one, extra: [], on: g.on }];
    editing = null;
  }

  function removeGroup(g: EditGroup) {
    groups = groups.filter((x) => x !== g);
    editing = null;
  }

  async function plan() {
    if (tooFewNow) return;
    const target = editedTarget();
    if (!target) return;
    const seq = ++requestSeq;
    running = true;
    failure = null;
    issues = [];
    clearWatchdog();
    watchdog = setTimeout(() => {
      cancel();
      giveUp(seq, t("craft.timeout"));
    }, PLAN_WATCHDOG_MS);
    const request: CraftRequest = {
      budget: budget && budget > 0 ? budget : null,
      currencies: owned,
      top: 5,
      time_budget_ms: null,
      tier_tolerance: 0,
      fractured_base_price: fracturedPrice !== null && fracturedPrice >= 0 ? fracturedPrice : null,
    };
    try {
      // The budget is typed in the view's unit; the backend converts it once to the
      // planner's base currency at the current rates (refused when it has no price).
      const v = await invoke<CraftView>("craft_plan", { source, target, request, budgetUnit: unitOf("craft") });
      if (seq !== requestSeq) return;
      view = v;
      adoptTiers(v.plans.target.stats);
      // v2 (G.1): the plan cards open folded; the best one is still what telemetry reports.
      const best = v.plans.options[0]?.id ?? null;
      open = null;
      // Usage telemetry: the class is mapped to a category in Rust; no stat, base or name goes.
      trackCraft({
        itemClass: target.item_class,
        targetSize: target.stats.length,
        groups: target.groups?.length ?? 0,
        methodId: best,
        result: v.plans.timed_out ? "timed_out" : best ? "planned" : "infeasible",
      });
    } catch (e) {
      if (seq !== requestSeq) return;
      const f = e as CraftFailure;
      trackCraft({
        itemClass: target.item_class,
        targetSize: target.stats.length,
        groups: target.groups?.length ?? 0,
        methodId: null,
        result: f?.error?.kind === "infeasible" ? "infeasible" : "failed",
      });
      issues = f?.error?.kind === "infeasible" ? f.error.detail : [];
      failure = f?.message_text ? textOf(f.message_text, f.message) : (f?.message ?? String(e));
      view = null;
    } finally {
      if (seq === requestSeq) {
        running = false;
        clearWatchdog();
      }
    }
  }

  /** The planner maps a rolled value to its tier: show that tier so the player can loosen it. */
  function adoptTiers(planned: StatTarget[]) {
    for (const s of stats) {
      if (s.stat.max_tier !== null) continue;
      const p = planned.find((x) => x.template === s.stat.template && x.origin === s.stat.origin && x.max_tier !== null);
      if (p) {
        s.stat.max_tier = p.max_tier;
        s.stat.min = null;
      }
    }
  }

  /** Accepts one tier worse on every checked stat that has a tier. */
  function loosenAll() {
    for (const s of stats) {
      if (s.on && s.stat.max_tier !== null) s.stat.max_tier += 1;
    }
  }

  /** The rows an issue of the last plan is about (marked in the list). */
  const badRows = $derived(new Set(issueStats(issues).map((k) => sentRows[k])));
  /** The group chips an issue is about, and the ones to leave out. */
  const badGroups = $derived(new Set(issueGroups(issues).map((k) => sentGroups[k]?.id)));
  const droppable = $derived(dropStats(issues).length > 0 || dropGroups(issues).length > 0);
  /** Chips whose count is above what their ticked mods can give: Plan waits for the fix. */
  const tooFewNow = $derived(groups.some((g) => g.on && g.group.members.length && g.group.count > maxCount(g.group, pool)));

  /** Lowers a group's count to what its mods can give, and plans again. */
  function reduceGroup(k: number) {
    const to = reduceTo(issues, k);
    const g = sentGroups[k];
    if (g && to !== null) g.group = { ...g.group, count: to };
    issues = [];
    plan();
  }

  /** "Plan without the impossible rows": unchecks the rows the issues say to leave out. */
  function planWithoutImpossible() {
    for (const k of dropStats(issues)) {
      const row = stats[sentRows[k]];
      if (row) row.on = false;
    }
    for (const k of dropGroups(issues)) {
      const g = sentGroups[k];
      if (g) g.on = false;
    }
    issues = [];
    plan();
  }

  const ORIGIN_LABEL: Partial<Record<StatTarget["origin"], [MessageKey, MessageKey]>> = {
    fractured: ["craft.statOrigin.fractured", "craft.statOrigin.fracturedTitle"],
    desecrated: ["craft.statOrigin.desecrated", "craft.statOrigin.desecratedTitle"],
  };
  const hasFractured = $derived(stats.some((s) => s.on && s.stat.origin === "fractured"));

  /** Above this many divines a craft is not realistic: buy, or loosen the target. */
  const UNREALISTIC_DIV = 10_000;
  function unrealistic(v: number | null | undefined): boolean {
    const div = view?.divine_price;
    return v !== null && v !== undefined && !!div && v / div > UNREALISTIC_DIV;
  }

  /** Plans costing more than this many times the best one are kept out of the list. */
  const COSTLY_FACTOR = 20;
  const split = $derived.by(() => {
    const options = view?.plans.options ?? [];
    const best = options[0]?.plan.expected_cost ?? null;
    const costly = (o: CraftPlanOption) =>
      best !== null && best > 0 && o.plan.expected_cost !== null && o.plan.expected_cost > best * COSTLY_FACTOR;
    return { shown: options.filter((o) => !costly(o)), costly: options.filter(costly) };
  });

  /** What no price was found for, when it is the same for every plan: said once, on top. */
  const commonUnpriced = $derived.by(() => {
    const options = view?.plans.options ?? [];
    if (!options.length) return [];
    return options[0].plan.unpriced.filter((n) => options.every((o) => o.plan.unpriced.includes(n)));
  });
  const ownUnpriced = (o: CraftPlanOption) => o.plan.unpriced.filter((n) => !commonUnpriced.includes(n));

  const RISK: Record<string, MessageKey> = {
    low: "craft.risk.low",
    medium: "craft.risk.medium",
    high: "craft.risk.high",
  };

  function cancel() {
    invoke("cancel_craft_plan").catch((e) => console.warn("could not cancel the craft plan", e));
    if (!running) return;
    const seq = requestSeq;
    clearWatchdog();
    watchdog = setTimeout(() => giveUp(seq, t("craft.cancelled")), CANCEL_WATCHDOG_MS);
  }

  $effect(() => () => clearWatchdog());

  // The unit picker now sits in the folded "Ajustes do plano": read the rates here, so amounts
  // show in the view's unit with their icon from the start (as before the fold).
  $effect(() => {
    if (start?.target) loadMoney();
  });

  /** "See listings" on the Buy side: the trade search for the target item, ten at a time. */
  let listingsPage = $state<ListingsPage | null>(null);
  let loadingListings = $state(false);
  let listingsError = $state<string | null>(null);

  async function seeListings() {
    if (loadingListings || clickThrough) return;
    loadingListings = true;
    listingsError = null;
    try {
      listingsPage = await invoke<ListingsPage>("craft_listings", { source });
    } catch (e) {
      const d = describeSearchError(e);
      listingsPage = null;
      listingsError = d.noListings
        ? t("craft.noListings")
        : d.waitSecs > 0
          ? t("craft.rateLimit", { seconds: d.waitSecs })
          : d.text;
    } finally {
      loadingListings = false;
    }
  }

  async function searchBuyPrice() {
    if (searching || clickThrough) return;
    searching = true;
    searchError = null;
    try {
      const price = await invoke<Price>("craft_buy_price", { source, target: groups.some((g) => g.on) ? editedTarget() : null });
      if (view) {
        view.buy = [
          ...view.buy.filter((b) => b.label !== "Trade search"),
          { label: "Trade search", base_value: price.base_value, price, origin: price.origin },
        ];
      }
    } catch (e) {
      const err = e as SearchError;
      if (err?.message === "trade_disabled") searchError = t("craft.tradeOff");
      else if (err?.no_listings) searchError = t("craft.noListings");
      else if (err?.wait_secs) searchError = t("craft.rateLimit", { seconds: err.wait_secs });
      else searchError = err?.message ? reasonText(err.message, err.code) : String(e);
    } finally {
      searching = false;
    }
  }

  let searchingFractured = $state(false);
  let fracturedError = $state<string | null>(null);

  /** One trade search for a base with the fractured mod (only on this click, ADR 0005). */
  async function searchFracturedBase() {
    if (searchingFractured || clickThrough) return;
    searchingFractured = true;
    fracturedError = null;
    try {
      const price = await invoke<Price>("craft_fractured_base_price", { source });
      if (price.base_value !== null) {
        fracturedPrice = Math.round(price.base_value * 100) / 100;
        plan();
      } else {
        fracturedError = t("craft.noBasePrice");
      }
    } catch (e) {
      const err = e as SearchError;
      if (err?.message === "trade_disabled") fracturedError = t("craft.tradeOff");
      else if (err?.no_listings) fracturedError = t("craft.noFractured");
      else if (err?.wait_secs) fracturedError = t("craft.rateLimit", { seconds: err.wait_secs });
      else fracturedError = err?.message ? reasonText(err.message, err.code) : String(e);
    } finally {
      searchingFractured = false;
    }
  }

  function toggleOwned(name: string) {
    owned = owned.includes(name) ? owned.filter((n) => n !== name) : [...owned, name];
  }

  const short = (unit: string) => (unit === "Exalted Orb" ? "ex" : unit === "Divine Orb" ? "div" : unit);

  function fmtNum(n: number): string {
    const digits = n >= 100 ? 0 : n >= 1 ? 1 : 2;
    return formatNumber(n, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  }

  /** An amount in the base unit, in divines above one divine; capped past what is
   * realistic to craft. */
  function money(v: number | null | undefined): string {
    if (v === null || v === undefined || !Number.isFinite(v)) return "—";
    const unit = view?.plans.base_unit ?? "Exalted Orb";
    if (units.rates) return fmtIn(v, unitOf("craft"), unit);
    const div = view?.divine_price;
    if (div && v / div > UNREALISTIC_DIV) return t("craft.money.overDiv", { amount: formatNumber(UNREALISTIC_DIV) });
    if (div && v >= div) return t("craft.money.div", { amount: fmtNum(v / div) });
    return `${fmtNum(v)} ${short(unit)}`;
  }

  function pct(p: number | null | undefined): string {
    if (p === null || p === undefined) return "—";
    if (p > 0 && p < 0.001) return `<${formatNumber(0.1)}%`;
    const digits = p < 0.1 ? 1 : 0;
    return `${formatNumber(p * 100, { minimumFractionDigits: digits, maximumFractionDigits: digits })}%`;
  }

  const WEIGHTS: Record<WeightsOrigin, MessageKey> = {
    uniform: "craft.weights.uniform",
    data: "craft.weights.data",
    local: "craft.weights.local",
    server: "craft.weights.server",
  };

  const ORIGIN: Record<PriceOrigin, () => string> = {
    poe2scout: () => "poe2scout",
    trade: () => t("craft.origin.trade"),
    craft_estimate: () => t("upgrades.craftEstimate"),
  };

  /** Buy option labels the backend sends (`src-tauri/src/crafting.rs`). */
  const BUY_LABELS: Record<string, MessageKey> = {
    "Checked item": "craft.buy.checked",
    "Build price: budget": "craft.buy.budget",
    "Build price: recommended": "craft.buy.recommended",
    "Build price: ideal": "craft.buy.ideal",
    "Trade search": "craft.buy.trade",
  };
  const buyLabel = (label: string) => (BUY_LABELS[label] ? t(BUY_LABELS[label]) : label);

  function tierLabel(s: StatTarget): string {
    if (s.max_tier) return `T${s.max_tier}+`;
    if (s.min !== null) return `≥ ${s.min}`;
    return t("craft.anyTier");
  }

  /** The cheapest known buy price. */
  const bestBuy = $derived(
    (view?.buy ?? [])
      .filter((b) => b.base_value !== null)
      .sort((a, b) => (a.base_value ?? 0) - (b.base_value ?? 0))[0] ?? null,
  );
  const bestCraft = $derived(view?.plans.options[0]?.plan ?? null);
  const isUnrealistic = $derived(!!bestCraft && unrealistic(bestCraft.expected_cost));

  function verdict(): string | null {
    if (bestCraft && unrealistic(bestCraft.expected_cost)) {
      return t("craft.verdict.unrealistic");
    }
    if (!bestBuy || bestBuy.base_value === null || !bestCraft || bestCraft.expected_cost === null) return null;
    const buy = bestBuy.base_value;
    if (buy < bestCraft.expected_cost) {
      return bestCraft.p50 !== null && bestCraft.p50 < buy
        ? t("craft.verdict.buyMostly")
        : t("craft.verdict.buy");
    }
    return bestCraft.p90 !== null && bestCraft.p90 > buy
      ? t("craft.verdict.craftMostly")
      : t("craft.verdict.craft");
  }

  /** Guide lines that are decision points ("2. If …:", "Otherwise:", "Stop here", "Start over"). */
  const DECISION = /^\s*(?:[\d.]+\s+)?(If\b|Otherwise|Repeat until|Stop\b|Start over|If no preview)/;

  /** Buy vs craft at a glance: which side is cheaper, and by how much, when both prices are known. */
  const versus = $derived.by(() => {
    const buy = bestBuy?.base_value ?? null;
    const craft = bestCraft?.expected_cost ?? null;
    if (buy === null || craft === null || unrealistic(craft)) return { buy, craft, winner: null as "buy" | "craft" | null, percent: 0 };
    const winner = craft < buy ? "craft" : "buy";
    const [low, high] = winner === "craft" ? [craft, buy] : [buy, craft];
    return { buy, craft, winner, percent: high > 0 ? Math.round((1 - low / high) * 100) : 0 };
  });

  /** One log scale for every plan's range bar, so the cards can be compared by eye. */
  const scale = $derived.by(() => {
    const values: number[] = [];
    for (const o of split.shown) for (const v of [o.plan.p10, o.plan.p50, o.plan.p90, o.plan.expected_cost]) if (v !== null && v > 0) values.push(v);
    if (versus.buy !== null && versus.buy > 0) values.push(versus.buy);
    if (!values.length) return { min: 1, max: 10 };
    return { min: Math.min(...values) * 0.8, max: Math.max(...values) * 1.2 };
  });

  /** The currency, essence, omen and bones steps of a plan, in order, for the icon row. */
  function stepIcons(p: CraftPlanOption["plan"]) {
    return (p.flow ?? [])
      .filter((s) => s.method)
      .map((s) => {
        const single = s.method && !s.method.includes(" + ");
        const named = (s.method ?? "").split(" + ").map(gameName).join(" + ");
        const icon = single && (s.method_kind === "currency" || s.method_kind === "essence" || s.method_kind === "omen") ? iconOf(s.method!) : null;
        return { id: s.id, kind: s.kind, method_kind: s.method_kind, icon, name: named };
      });
  }
  const MAX_ICONS = 7;

  const RISK_TONE: Record<string, "ok" | "warn" | "error"> = { low: "ok", medium: "warn", high: "error" };
  const RISK_ICON: Record<string, "circle-check" | "triangle-alert"> = { low: "circle-check", medium: "triangle-alert", high: "triangle-alert" };

  /** Buy vs craft as two tiles: the number, where it comes from, the cheaper one marked. */
  const sides = $derived([
    { side: "buy" as const, value: bestBuy?.base_value ?? null, note: bestBuy ? buyLabel(bestBuy.label) : t("craft.noBuyPrice"), icon: "shopping-cart" as const },
    { side: "craft" as const, value: bestCraft?.expected_cost ?? null, note: bestCraft ? t("craft.vs.craftNote") : "", icon: "hammer" as const },
  ]);

  /** How many plan settings differ from the defaults, shown on the folded "Ajustes do plano" chip. */
  const settingsCount = $derived(
    (budget !== null && budget > 0 ? 1 : 0) + (owned.length ? 1 : 0) + (hasFractured && fracturedPrice !== null ? 1 : 0),
  );

  const dataWarn = $derived(
    view ? (view.data_origin.kind === "bundled" ? "bundled" : view.data_origin.kind === "stale" ? "stale" : view.plans.timed_out ? "partial" : null) : null,
  );

  const isSlot = $derived(source.kind === "slot");
  const slotName = $derived(source.kind === "slot" ? source.slot : null);
</script>

{#snippet amount(v: number | null | undefined)}{#if units.rates}<Money {...moneyIn(v, unitOf("craft"), view?.plans.base_unit ?? "Exalted Orb")} />{:else}{money(v)}{/if}{/snippet}

<section class="craft">
  <header class="head">
    <div class="who">
      <h2 class="x-title name">{#if start}{start.name}{:else}{t("craft.title")}{/if}</h2>
      {#if start?.target || slotName}
        <div class="tags">
          {#if start?.target}<span class="x-badge">{start.target.base_type ?? t("craft.unknownBase")}</span>{/if}
          {#if slotName}<span class="x-badge">{slotLabel(slotName)}</span>{/if}
          {#if start?.target}
            <label class="ilvl"
              ><span>{t("craft.ilvl")}</span>
              <NumberField min={1} max={100} size={3} bind:value={itemLevel} placeholder={t("craft.auto")} disabled={clickThrough} /></label
            >
          {/if}
        </div>
      {/if}
    </div>
    <IconAction class="change" icon="arrow-left-right" label={t("craft.changeItem")} onclick={() => navigate({ view: "craft" })} />
  </header>

  {#if startError}
    <p class="error">{startError}</p>
  {:else if start && !start.target}
    <p class="x-sec">{start.reason ? textOf(start.reason_text, start.reason) : t("craft.notCrafted")}</p>
  {:else if start?.target}
    <CraftEffects effects={start.target.effects ?? []} />
    <h3 class="x-cap cap">
      {t("craft.target")}
      {#if start.target.notes.length}
        <InfoTip label={t("craft.notesLabel")}>
          {#each textsOf(start.note_texts, start.target.notes) as n}<p>{n}</p>{/each}
        </InfoTip>
      {/if}
    </h3>
    <ul class="stats">
      {#each stats as s, row}
        {@const bad = s.on && badRows.has(row)}
        <li class="mod" class:off={!s.on} class:bad title={bad ? t("craft.issue.row") : undefined}>
          <span class="lines">
            {#if bad}<LucideIcon name="triangle-alert" size={18} />{/if}
            <span class="tx">
              <span>{s.stat.template}</span>
              {#each s.extra as e}<span>{e.template}</span>{/each}
            </span>
          </span>
          <span class="ctl">
            {#if ORIGIN_LABEL[s.stat.origin]}{@const o = ORIGIN_LABEL[s.stat.origin]!}<span class="x-badge gold" title={t(o[1])}>{t(o[0])}</span>{/if}
            {#if s.stat.max_tier !== null}
              <select class="tier" bind:value={s.stat.max_tier} disabled={clickThrough || !s.on} aria-label={t("craft.worstTier", { stat: s.stat.template })}>
                {#each Array.from({ length: Math.max(12, s.stat.max_tier) }, (_, i) => i + 1) as tier}<option value={tier}>T{tier}+</option>{/each}
              </select>
            {:else}
              <span class="x-badge">{tierLabel(s.stat)}</span>
            {/if}
            {#if s.stat.origin === "rolled" && !s.extra.length && pool.length}
              <IconAction icon="arrow-left-right" label={t("craft.group.broadenTitle", { mod: s.stat.template })} onclick={() => broadenStat(s)} disabled={clickThrough} />
            {/if}
            <Toggle checked={s.on} disabled={clickThrough} label={s.stat.template} onchange={(on) => (s.on = on)} />
          </span>
        </li>
      {/each}
      {#each groups as g (g.id)}
        {@const name = groupName(g.group)}
        {@const bad = g.on && badGroups.has(g.id)}
        <li class="mod group" class:off={!g.on} class:bad title={bad ? t("craft.issue.row") : undefined}>
          <button type="button" class="lines open" aria-expanded={editing === g.id} onclick={() => (editing = editing === g.id ? null : g.id)}>
            <LucideIcon name={bad ? "triangle-alert" : "layers"} size={18} />
            <span class="tx">{t("craft.group.chip", { count: g.group.count, name })}</span>
          </button>
          <span class="ctl">
            <IconAction
              icon={editing === g.id ? "chevron-down" : "pencil"}
              aria-expanded={editing === g.id}
              label={t("craft.group.edit", { name })}
              onclick={() => (editing = editing === g.id ? null : g.id)}
            />
            <Toggle checked={g.on} disabled={clickThrough} label={t("craft.group.chip", { count: g.group.count, name })} onchange={(on) => (g.on = on)} />
          </span>
        </li>
        {#if editing === g.id}
          <li class="editing">
            <CraftGroupEditor
              group={g.group}
              {pool}
              {presets}
              disabled={clickThrough}
              onchange={(next) => {
                g.group = next;
              }}
              ontoone={() => groupToOne(g)}
              onremove={() => removeGroup(g)}
            />
          </li>
        {/if}
      {/each}
    </ul>

    <div class="chips">
      {#if pool.length && presets.length}
        <button class="x-chip" onclick={addGroup} disabled={clickThrough}><LucideIcon name="plus" size={18} />{t("craft.group.add")}</button>
      {/if}
      <button class="x-chip" class:on={settingsOpen} onclick={() => (settingsOpen = !settingsOpen)} aria-expanded={settingsOpen}
        ><LucideIcon name="sliders-horizontal" size={18} />{t("craft.planSettings")}{#if settingsCount}<span class="count">{settingsCount}</span>{/if}</button
      >
      {#if isSlot && slotName}
        <button class="x-chip" title={t("craft.upgradesForSlot")} onclick={() => navigate({ view: "upgrades", slot: slotName })}
          ><LucideIcon name="trending-up" size={18} />{t("upgrades.title")}</button
        >
      {/if}
    </div>

    {#if settingsOpen}
      <div class="settings" role="group" aria-label={t("craft.planSettings")}>
        <div class="set">
          <span class="lbl">{t("craft.loosenRow")}</span>
          <button class="x-chip" onclick={loosenAll} disabled={clickThrough || !stats.some((s) => s.on && s.stat.max_tier !== null)}
            ><LucideIcon name="arrow-down" size={18} />{t("craft.loosen")}</button
          >
        </div>
        {#if hasFractured}
          <div class="set" title={t("craft.fracturedBase.title")}>
            <label class="lbl" for="craft-fractured">{t("craft.fracturedBase")}</label>
            <span class="field">
              <NumberField id="craft-fractured" min={0} max={BUDGET_MAX} decimals={2} size={6} bind:value={fracturedPrice} placeholder="?" disabled={clickThrough} />
              <span class="unit">{short(view?.plans.base_unit ?? "Exalted Orb")}</span>
            </span>
          </div>
          {#if tradeEnabled}
            <div class="set sub">
              <button class="x-chip" onclick={searchFracturedBase} disabled={searchingFractured || clickThrough}
                ><LucideIcon name="search" size={18} />{searchingFractured ? t("craft.searching") : t("craft.searchPrice")}</button
              >
            </div>
          {/if}
          {#if fracturedError}<p class="error">{fracturedError}</p>{/if}
        {/if}
        <div class="set">
          <label class="lbl" for="craft-budget">{t("upgrades.budget")}</label>
          <span class="field">
            <NumberField id="craft-budget" min={0} max={BUDGET_MAX} decimals={2} size={6} bind:value={budget} placeholder={t("craft.none")} disabled={clickThrough} />
          </span>
        </div>
        <div class="set sub unitrow">
          <UnitSelect view="craft" label="" disabled={clickThrough} />
        </div>
        <div class="set">
          <span class="lbl">{t("craft.currencies")} <Hint tip={t("craft.currencies.note")} /></span>
          <button class="x-chip" class:on={ownedOpen} onclick={() => (ownedOpen = !ownedOpen)} aria-expanded={ownedOpen}
            >{owned.length ? t("craft.ownedCount", { count: owned.length }) : t("craft.ownedAll")}<LucideIcon name={ownedOpen ? "chevron-down" : "chevron-right"} size={18} /></button
          >
        </div>
        {#if ownedOpen}
          <ul class="owned">
            {#each currencies as c, ci (c.name)}
              {@const id = `craft-cur-${ci}`}
              <li>
                <GameIcon url={iconOf(c.name)} alt="" size="28px" />
                <label class="cur" for={id}>
                  <span>{gameName(c.name)}</span>
                  <span class="x-sec">{c.base_value !== null ? money(c.base_value) : t("upgrades.noPrice")}</span>
                </label>
                <Toggle {id} checked={owned.includes(c.name)} disabled={clickThrough} onchange={() => toggleOwned(c.name)} />
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}

    <button class="x-btn go" onclick={plan} disabled={running || clickThrough || tooFewNow}
      ><LucideIcon name="hammer" size={20} />{running ? t("craft.planning") : t("craft.plan")}</button
    >
    {#if running}
      <div class="chips center">
        <button class="x-chip" onclick={cancel}><LucideIcon name="square" size={16} />{t("craft.cancel")}</button>
      </div>
    {/if}
  {:else}
    <p class="x-sec">{t("common.loading")}</p>
  {/if}

  {#if issues.length}
    <div class="x-card problem" role="alert">
      <p class="ptitle"><LucideIcon name="triangle-alert" size={20} />{t("craft.noPlan", { reason: t("craft.issue.intro") })}</p>
      <ul class="issues">
        {#each issues as i}{@const m = issueMessage(i)}<li>{t(m.key, m.values)}</li>{/each}
      </ul>
      <div class="chips">
        {#each issueGroups(issues) as k}
          {@const to = reduceTo(issues, k)}
          {#if to !== null && sentGroups[k]}
            <button class="x-chip" onclick={() => reduceGroup(k)} disabled={running || clickThrough}>{t("craft.issue.reduceGroup", { name: groupName(sentGroups[k].group), count: to })}</button>
          {/if}
        {/each}
        {#if droppable}
          <button class="x-chip" onclick={planWithoutImpossible} disabled={running || clickThrough}>{t("craft.issue.planWithout")}</button>
        {/if}
      </div>
    </div>
  {:else if failure}
    <p class="x-card problem" role="alert"><LucideIcon name="triangle-alert" size={20} />{t("craft.noPlan", { reason: failure })}</p>
  {/if}

  {#if view}
    {@const plans = view.plans}
    <div class="meta">
      <h3 class="x-cap">{t("craft.buyVsCraft")}</h3>
      {#if dataWarn === "bundled"}<span role="alert"><Chip tone="error" glyph="!">{t("craft.chip.bundled")}</Chip></span>
      {:else if dataWarn === "stale"}<Chip tone="warn" glyph="!">{t("craft.chip.stale")}</Chip>
      {:else if dataWarn === "partial"}<Chip tone="warn" glyph="!">{t("craft.chip.partial")}</Chip>{/if}
      <InfoTip label={t("craft.notesLabel")}>
        <p>{t("craft.sources", { weights: t(WEIGHTS[plans.weights]), data: plans.data_version, league: view.league })}</p>
        {#if view.data_origin.kind === "bundled"}
          <p>{t("craft.bundledData", { reason: view.data_origin.reason })}</p>
        {:else if view.data_origin.kind === "stale"}
          <p>
            {view.data_origin.since
              ? t("craft.staleData", { date: formatDate(view.data_origin.since * 1000) })
              : t("craft.staleDataUnknown")}
          </p>
        {/if}
        {#if commonUnpriced.length}<p>{t("craft.unpriced", { names: commonUnpriced.join(", ") })}</p>{/if}
        {#if plans.unmatched.length}<p>{t("craft.unmatched", { stats: plans.unmatched.join("; ") })}</p>{/if}
        {#if plans.timed_out}<p>{t("craft.timedOut")}</p>{/if}
      </InfoTip>
    </div>

    <div class="buy">
      <div class="vs" role="group" aria-label={t("craft.buyVsCraft")}>
        {#each sides as v (v.side)}
          <div class="x-tile side" class:win={versus.winner === v.side}>
            <span class="x-cap sidecap"><LucideIcon name={v.icon} size={16} />{t(v.side === "buy" ? "craft.vs.buy" : "craft.vs.craft")}</span>
            <span class="x-num big">{@render amount(v.value)}</span>
            {#if v.note}<span class="x-sec">{v.note}</span>{/if}
            {#if versus.winner === v.side}<span class="x-badge good"><LucideIcon name="check" size={16} />{t("craft.vs.cheaper")}</span>{/if}
          </div>
        {/each}
      </div>
      {#if (versus.winner && versus.percent > 0) || verdict()}
        <p class="save">
          {#if isUnrealistic}<Chip tone="warn" glyph="!">{t("craft.verdict.unrealisticShort")}</Chip>
          {:else if versus.winner && versus.percent > 0}<span class="x-badge good"><LucideIcon name="trending-down" size={16} />{t("craft.vs.saves", { percent: versus.percent, side: t(versus.winner === "craft" ? "craft.vs.craft" : "craft.vs.buy") })}</span>{/if}
          {#if verdict()}<Hint tip={verdict() ?? ""} />{/if}
        </p>
      {/if}
      <div class="chips">
        {#if view.buy.length > 1}
          <button class="x-chip" onclick={() => (pricesOpen = !pricesOpen)} aria-expanded={pricesOpen}
            ><LucideIcon name={pricesOpen ? "chevron-down" : "chevron-right"} size={18} />{t("craft.vs.otherPrices", { count: view.buy.length })}</button
          >
        {/if}
        {#if tradeEnabled}
          <button class="x-chip" onclick={searchBuyPrice} disabled={searching || clickThrough}
            ><LucideIcon name="search" size={18} />{searching ? t("craft.searching") : t("craft.searchBuy")}</button
          >
          <button class="x-chip" onclick={seeListings} disabled={loadingListings || clickThrough}
            ><LucideIcon name="list" size={18} />{loadingListings ? t("craft.searching") : t("hub.act.listings")}</button
          >
        {/if}
      </div>
      {#if pricesOpen && view.buy.length > 1}
        <ul class="prices">
          {#each view.buy as b}
            <li>
              <span class="pl">{buyLabel(b.label)}</span>
              {#if b.origin}<span class="x-badge">{ORIGIN[b.origin]()}</span>{/if}
              <strong>{@render amount(b.base_value)}</strong>
            </li>
          {/each}
        </ul>
      {/if}
      {#if !tradeEnabled}
        <p class="x-sec tradeoff">
          {t("craft.tradeOff")}
          <IconAction icon="settings" label={t("craft.openSettings")} onclick={onopensettings} />
        </p>
      {/if}
      {#if searchError}<p class="error">{searchError}</p>{/if}
      {#if listingsError}<p class="error" role="alert">{listingsError}</p>{/if}
      {#if listingsPage}<ListingsList bind:page={listingsPage} {clickThrough} buy={true} />{/if}
    </div>

    {#snippet planItem(o: CraftPlanOption, rank: number)}
      {@const p = o.plan}
      {@const icons = stepIcons(p)}
      <li class="x-card plan" class:hot={rank === 1}>
        <div class="top">
          <span class="rank" aria-hidden="true">{rank}</span>
          <span class="name">{textOf(p.method_text, p.method)}</span>
          {#if o.policy}<span class="x-badge gold">{t("craft.bestPolicy")}</span>{/if}
        </div>
        <div class="row">
          <span class="x-num cost">{@render amount(p.expected_cost)}</span>
          {#if icons.length}
            <ul class="icons" aria-label={t("craft.steps.label", { names: icons.map((i) => i.name).join(", ") })}>
              {#each icons.slice(0, MAX_ICONS) as ic (ic.id)}
                <li title={ic.name}><CraftIcon kind={ic.kind} method={ic.method_kind} icon={ic.icon} name={ic.name} /></li>
              {/each}
              {#if icons.length > MAX_ICONS}<li class="more-icons" aria-hidden="true">+{icons.length - MAX_ICONS}</li>{/if}
            </ul>
          {/if}
        </div>
        {#if p.p10 !== null || p.p50 !== null || p.p90 !== null}
          <RangeBar
            p10={p.p10}
            p50={p.p50}
            p90={p.p90}
            mean={p.expected_cost}
            reference={versus.buy}
            min={scale.min}
            max={scale.max}
            fmt={money}
            summary={t("craft.range.summary", { p10: money(p.p10), p50: money(p.p50), p90: money(p.p90), mean: money(p.expected_cost) })}
          />
        {/if}
        <div class="chances">
          {#if RISK[o.risk]}
            <Chip tone={RISK_TONE[o.risk] ?? "neutral"} icon={RISK_ICON[o.risk]}>{t("craft.risk", { risk: t(RISK[o.risk]) })}</Chip>
          {/if}
          <Chip tone="neutral" icon={p.figures === "exact" ? "check" : "dices"}>{t(p.figures === "exact" ? "rust.up_figures_exact" : "rust.up_figures_simulated")}</Chip>
          {#if p.success_chance !== null}<Chip tone="neutral" icon="percent">{t("craft.perAttempt", { chance: pct(p.success_chance) })}</Chip>{/if}
          {#if o.chance_within_budget !== null}<Chip tone="gold" icon="wallet">{t("craft.withinBudget", { chance: pct(o.chance_within_budget) })}</Chip>{/if}
        </div>
        {#if ownUnpriced(o).length}<p class="x-sec">{t("craft.unpriced", { names: ownUnpriced(o).join(", ") })}</p>{/if}
        <button class="x-chip more" onclick={() => (open = open === o.id ? null : o.id)} aria-expanded={open === o.id}
          ><LucideIcon name={open === o.id ? "chevron-down" : "chevron-right"} size={18} />{open === o.id ? t("craft.hideSteps") : t("craft.showSteps")}</button
        >
        {#if open === o.id}
          <div class="x-seg tabs" role="group" aria-label={t("craft.flow.show")}>
            <button aria-pressed={!writtenSteps} onclick={() => (writtenSteps = false)}><LucideIcon name="network" size={18} />{t("craft.flow.tab.diagram")}</button>
            <button aria-pressed={writtenSteps} onclick={() => (writtenSteps = true)}><LucideIcon name="list-checks" size={18} />{t("craft.flow.tab.text")}</button>
          </div>
          {#if writtenSteps}
            <ol class="steps">
              {#each textsOf(p.step_texts, p.steps) as step, i}
                <li class:decision={DECISION.test(p.steps[i])}>{step}</li>
              {/each}
            </ol>
          {:else}
            <CraftPlanView plan={p} target={plans.target} baseName={start?.target?.base_type ?? view?.name ?? ""} {money} {amount} {pct} />
          {/if}
          {#if o.notes.length}
            <ul class="notes">
              {#each textsOf(o.note_texts, o.notes) as n}<li>{n}</li>{/each}
            </ul>
          {/if}
        {/if}
      </li>
    {/snippet}
    {#if plans.options.length}
      <div class="plans-head">
        <h3 class="x-cap">{t("craft.plans")}</h3>
        <ul class="legend" aria-hidden="true">
          <li><i class="lg band"></i>p10–p90</li>
          <li><i class="lg med"></i>{t("range.median")}</li>
          <li><i class="lg avg"></i>{t("craft.legend.avg")}</li>
          {#if versus.buy !== null}<li><i class="lg buy"></i>{t("craft.legend.buy")}</li>{/if}
          <li class="sc">{t("craft.scale")}</li>
        </ul>
      </div>
      <ol class="plans">
        {#each split.shown as o, i (o.id)}{@render planItem(o, i + 1)}{/each}
      </ol>
      {#if split.costly.length}
        <div class="chips">
          <button class="x-chip" onclick={() => (costlyOpen = !costlyOpen)} aria-expanded={costlyOpen}
            ><LucideIcon name={costlyOpen ? "chevron-down" : "chevron-right"} size={18} />{t(costlyOpen ? "craft.hideCostly" : "craft.showCostly", { count: split.costly.length })}</button
          >
          {#if costlyOpen}<Hint tip={t("craft.costlyNote", { factor: COSTLY_FACTOR })} />{/if}
        </div>
        {#if costlyOpen}
          <ol class="plans">
            {#each split.costly as o, i (o.id)}{@render planItem(o, split.shown.length + i + 1)}{/each}
          </ol>
        {/if}
      {/if}
    {:else}
      <p class="error">{t("craft.noStrategy")}</p>
    {/if}
    {#if plans.skipped.length}
      <div class="chips">
        <button class="x-chip" onclick={() => (skippedOpen = !skippedOpen)} aria-expanded={skippedOpen}
          ><LucideIcon name={skippedOpen ? "chevron-down" : "chevron-right"} size={18} />{t(skippedOpen ? "craft.hideSkipped" : "craft.showSkipped", { count: plans.skipped.length })}</button
        >
      </div>
      {#if skippedOpen}
        <ul class="skipped">
          {#each plans.skipped as s}<li><code>{s.id}</code>: {textOf(s.reason_text, s.reason)}</li>{/each}
        </ul>
      {/if}
    {/if}
  {/if}
</section>

<style>
  .craft {
    margin-top: var(--gap-3);
    font-size: var(--fs-body);
  }
  .head {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
  }
  .who {
    flex: 1;
    min-width: 0;
  }
  .name {
    margin: 0 0 var(--gap-2);
    overflow-wrap: anywhere;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .ilvl {
    display: inline-flex;
    align-items: center;
    gap: var(--gap-2);
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .ilvl :global(input.num) {
    width: 64px;
    text-align: center;
  }
  h3.x-cap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-4) 0 var(--gap-2);
    padding: 0;
    font-weight: 400;
    background: none;
  }
  .stats {
    margin: 0 0 var(--gap-3);
    padding: 0;
    list-style: none;
  }
  .mod {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2) var(--gap-3);
    min-height: 56px;
    padding: var(--gap-2) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .lines {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    flex: 1 1 14em;
    min-width: 0;
    color: var(--r-magic);
  }
  .lines :global(svg) {
    flex: none;
  }
  .tx {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: var(--fs-body);
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  .group .lines {
    color: var(--primary-strong);
  }
  button.lines {
    justify-content: flex-start;
    padding: 0;
    font: inherit;
    text-align: left;
    background: none;
    border: 0;
    box-shadow: none;
  }
  button.lines:hover:not(:disabled) {
    color: var(--primary-strong);
    box-shadow: none;
  }
  .mod.off .lines {
    color: var(--text-muted);
  }
  .mod.bad .lines {
    color: var(--red);
  }
  .mod.bad {
    border-bottom-color: color-mix(in srgb, var(--red) 60%, transparent);
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin-left: auto;
  }
  select.tier {
    min-height: var(--chip-h);
    padding: 0 6px 0 12px;
    font-size: var(--fs-body);
    border-radius: calc(var(--chip-h) / 2);
    background: var(--surface-2);
  }
  .editing {
    list-style: none;
    padding-top: var(--gap-2);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
  }
  .chips.center {
    justify-content: center;
    margin-top: var(--gap-2);
  }
  .chips .x-chip {
    min-height: var(--tap);
  }
  .x-chip.on {
    color: var(--primary-strong);
    border-color: var(--primary);
    background: var(--gold-bg);
  }
  .count {
    display: inline-grid;
    place-items: center;
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    font-size: var(--fs-secondary);
    color: var(--btn-ink);
    background: var(--btn-bg);
    border-radius: 11px;
  }
  .settings {
    margin: 0 0 var(--gap-3);
    padding: var(--gap-1) var(--gap-3);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  .set {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
    min-height: 56px;
    padding: var(--gap-1) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .set.sub {
    justify-content: flex-end;
    min-height: 0;
    padding-top: 0;
  }
  .settings > .set:last-child,
  .settings > .owned:last-child {
    border-bottom: 0;
  }
  .lbl {
    display: inline-flex;
    align-items: center;
    gap: var(--gap-2);
    flex: 1 1 8em;
    min-width: 0;
    font-size: var(--fs-label);
    color: var(--text);
  }
  .field {
    display: inline-flex;
    align-items: center;
    gap: var(--gap-2);
  }
  .field :global(input.num) {
    width: 112px;
  }
  .unit {
    color: var(--text-muted);
  }
  .unitrow :global(select) {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .unitrow :global(.unit) {
    display: inline-flex;
    align-items: center;
    gap: var(--gap-2);
  }
  .owned {
    max-height: 320px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .owned li {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
    border-bottom: 1px solid var(--line-soft);
  }
  .cur {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    cursor: pointer;
  }
  .go {
    margin: var(--gap-2) 0 var(--gap-3);
  }
  .problem {
    color: var(--red);
    border-color: color-mix(in srgb, var(--red) 60%, transparent);
    background: var(--red-bg);
  }
  p.problem,
  .ptitle {
    display: flex;
    gap: var(--gap-2);
    align-items: flex-start;
    margin: 0 0 var(--gap-2);
  }
  .problem :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  .issues {
    margin: 0 0 var(--gap-2);
    padding-left: 30px;
    color: var(--text);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-4) 0 var(--gap-2);
  }
  .meta .x-cap {
    flex: 1;
    margin: 0;
  }
  .buy {
    display: grid;
    gap: var(--gap-3);
    margin: 0 0 var(--gap-3);
  }
  .buy .chips {
    margin: 0;
  }
  .vs {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--gap-3);
  }
  .side {
    gap: var(--gap-1);
    min-height: 150px;
    padding: var(--gap-3) var(--gap-2);
    text-align: center;
  }
  .side.win {
    border-color: var(--primary);
    background: var(--gold-bg);
    box-shadow: 0 0 28px -10px var(--glow);
  }
  .sidecap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .big {
    max-width: 100%;
    overflow-wrap: anywhere;
  }
  .save .x-badge {
    white-space: normal;
  }
  .save {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--gap-2);
    margin: 0;
  }
  .prices {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .prices li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--tap);
    border-bottom: 1px solid var(--line-soft);
  }
  .pl {
    flex: 1;
    min-width: 0;
  }
  .tradeoff {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
  }
  .plans-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2);
    margin: var(--gap-4) 0 var(--gap-2);
  }
  .plans-head .x-cap {
    margin: 0;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-1) var(--gap-3);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .lg {
    display: inline-block;
    margin-right: 5px;
    vertical-align: middle;
  }
  .lg.band {
    width: 18px;
    height: 8px;
    background: color-mix(in srgb, var(--primary) 55%, transparent);
    border: 1px solid var(--primary);
    border-radius: 2px;
  }
  .lg.med {
    width: 3px;
    height: 14px;
    background: var(--focus);
  }
  .lg.avg {
    width: 8px;
    height: 8px;
    background: var(--text);
    transform: rotate(45deg);
  }
  .lg.buy {
    height: 14px;
    border-left: 2px dashed var(--info);
  }
  .sc {
    font-style: italic;
  }
  .plans {
    display: grid;
    gap: 0;
    margin: 0 0 var(--gap-2);
    padding: 0;
    list-style: none;
  }
  .plan {
    display: grid;
    gap: var(--gap-2);
    min-width: 0;
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
  .rank {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    font-size: var(--fs-secondary);
    color: var(--text-2);
  }
  .plan.hot .rank {
    color: var(--btn-ink);
    background: var(--btn-bg);
    border-color: var(--primary);
  }
  .top .name {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-body);
    line-height: 1.3;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
  }
  .cost {
    display: inline-flex;
    align-items: center;
    font-variant-numeric: lining-nums tabular-nums;
  }
  .icons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-1);
    margin: 0 0 0 auto;
    padding: 0;
    list-style: none;
  }
  .icons li {
    display: grid;
    place-items: center;
    min-width: 32px;
    height: 32px;
    color: var(--primary-strong);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .more-icons {
    padding: 0 4px;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .chances {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-1) var(--gap-2);
  }
  .more {
    justify-self: start;
    min-height: var(--tap);
  }
  .tabs {
    margin: 0;
  }
  .steps {
    margin: 0;
    padding-left: 4px;
    font-size: var(--fs-body);
    white-space: pre-wrap;
  }
  .steps li {
    list-style: none;
    padding: 2px 0;
  }
  .steps li.decision {
    color: var(--r-rare);
  }
  .notes,
  .skipped {
    margin: 0 0 var(--gap-2);
    padding-left: 18px;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
</style>
