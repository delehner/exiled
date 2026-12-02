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
  import { fmtIn, money as units, moneyIn, unitOf } from "./moneyStore.svelte";
  import Money from "./Money.svelte";
  import ListingsList from "./ListingsList.svelte";
  import { describeSearchError } from "./searchError";
  import UnitSelect from "./UnitSelect.svelte";
  import CraftPlanView from "./CraftPlanView.svelte";
  import BigNumber from "./BigNumber.svelte";
  import Chip from "./ui/Chip.svelte";
  import Icon from "./Icon.svelte";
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
      open = v.plans.options[0]?.id ?? null;
      // Usage telemetry: the class is mapped to a category in Rust; no stat, base or name goes.
      trackCraft({
        itemClass: target.item_class,
        targetSize: target.stats.length,
        groups: target.groups?.length ?? 0,
        methodId: open,
        result: v.plans.timed_out ? "timed_out" : open ? "planned" : "infeasible",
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
    if (div && v / div > UNREALISTIC_DIV) return `> ${formatNumber(UNREALISTIC_DIV)} div`;
    if (div && v >= div) return `${fmtNum(v / div)} div`;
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
  const RISK_GLYPH: Record<string, string> = { low: "●", medium: "◆", high: "▲" };

  const dataWarn = $derived(
    view ? (view.data_origin.kind === "bundled" ? "bundled" : view.data_origin.kind === "stale" ? "stale" : view.plans.timed_out ? "partial" : null) : null,
  );

  const isSlot = $derived(source.kind === "slot");
  const slotName = $derived(source.kind === "slot" ? source.slot : null);
</script>

{#snippet amount(v: number | null | undefined)}{#if units.rates}<Money {...moneyIn(v, unitOf("craft"), view?.plans.base_unit ?? "Exalted Orb")} />{:else}{money(v)}{/if}{/snippet}

<section class="craft">
  <h3>
    {#if start}{t("craft.titleOf", { name: start.name })}{:else}{t("craft.title")}{/if}
    {#if slotName}<span class="slot">{slotLabel(slotName)}</span>{/if}
    <IconAction class="change" icon="swap" label={t("craft.changeItem")} onclick={() => navigate({ view: "craft" })} />
  </h3>

  {#if startError}
    <p class="error">{startError}</p>
  {:else if start && !start.target}
    <p class="note">{start.reason ? textOf(start.reason_text, start.reason) : t("craft.notCrafted")}</p>
  {:else if start?.target}
    <p class="base">
      {start.target.base_type ?? t("craft.unknownBase")}
      <label class="ilvl"
        >{t("craft.ilvl")} <NumberField min={1} max={100} size={3} bind:value={itemLevel} placeholder={t("craft.auto")} disabled={clickThrough} /></label
      >
    </p>
    <CraftEffects effects={start.target.effects ?? []} />
    <ul class="stats">
      {#each stats as s, row}
        <li class:off={!s.on} class:bad={s.on && badRows.has(row)} title={s.on && badRows.has(row) ? t("craft.issue.row") : undefined}>
          <label>
            <input type="checkbox" bind:checked={s.on} disabled={clickThrough} />
            <span class="lines">
              <span>{s.stat.template}</span>
              {#each s.extra as e}<span>{e.template}</span>{/each}
            </span>
            {#if ORIGIN_LABEL[s.stat.origin]}{@const o = ORIGIN_LABEL[s.stat.origin]!}<span class="origin" title={t(o[1])}>{t(o[0])}</span>{/if}
          </label>
          {#if s.stat.max_tier !== null}
            <select bind:value={s.stat.max_tier} disabled={clickThrough || !s.on} aria-label={t("craft.worstTier", { stat: s.stat.template })}>
              {#each Array.from({ length: Math.max(12, s.stat.max_tier) }, (_, i) => i + 1) as tier}<option value={tier}>T{tier}+</option>{/each}
            </select>
          {:else}
            <span class="tier">{tierLabel(s.stat)}</span>
          {/if}
          {#if s.stat.origin === "rolled" && !s.extra.length && pool.length}
            <button class="broaden" onclick={() => broadenStat(s)} disabled={clickThrough} title={t("craft.group.broadenTitle", { mod: s.stat.template })} aria-label={t("craft.group.broadenTitle", { mod: s.stat.template })}>⇆</button>
          {/if}
        </li>
      {/each}
      {#each groups as g (g.id)}
        {@const name = groupName(g.group)}
        <li class="group" class:off={!g.on} class:bad={g.on && badGroups.has(g.id)} title={g.on && badGroups.has(g.id) ? t("craft.issue.row") : undefined}>
          <label>
            <input type="checkbox" bind:checked={g.on} disabled={clickThrough} />
            {t("craft.group.chip", { count: g.group.count, name })}
          </label>
          <button
            class="broaden"
            onclick={() => (editing = editing === g.id ? null : g.id)}
            aria-expanded={editing === g.id}
            aria-label={t("craft.group.edit", { name })}
            title={t("craft.group.edit", { name })}>{editing === g.id ? "▴" : "▾"}</button
          >
        </li>
      {/each}
    </ul>
    {#each groups as g (g.id)}
      {#if editing === g.id}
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
      {/if}
    {/each}
    {#if pool.length && presets.length}
      <button class="text add-group" onclick={addGroup} disabled={clickThrough}>+ {t("craft.group.add")}</button>
    {/if}
    {#if start.target.notes.length}
      <InfoTip label={t("craft.notesLabel")}>
        {#each textsOf(start.note_texts, start.target.notes) as n}<p>{n}</p>{/each}
      </InfoTip>
    {/if}
    <div class="controls">
      <button class="text" onclick={loosenAll} disabled={clickThrough || !stats.some((s) => s.on && s.stat.max_tier !== null)}
        >{t("craft.loosen")}</button
      >
      {#if hasFractured}
        <label title={t("craft.fracturedBase.title")}
          >{t("craft.fracturedBase")} <NumberField min={0} max={BUDGET_MAX} decimals={2} size={6} bind:value={fracturedPrice} placeholder="?" disabled={clickThrough} />
          {short(view?.plans.base_unit ?? "Exalted Orb")}</label
        >
        {#if tradeEnabled}
          <button class="text" onclick={searchFracturedBase} disabled={searchingFractured || clickThrough}
            >{searchingFractured ? t("craft.searching") : t("craft.searchPrice")}</button
          >
        {/if}
      {/if}
    </div>
    {#if fracturedError}<p class="error">{fracturedError}</p>{/if}
    <div class="controls">
      <label>{t("upgrades.budget")} <NumberField min={0} max={BUDGET_MAX} decimals={2} size={6} bind:value={budget} placeholder={t("craft.none")} disabled={clickThrough} /></label>
      <UnitSelect view="craft" label="" disabled={clickThrough} />
      <button class="text" onclick={() => (ownedOpen = !ownedOpen)} aria-expanded={ownedOpen}
        >{t("craft.currencies")}{#if owned.length}{" "}({owned.length}){/if}</button
      >
    </div>
    {#if ownedOpen}
      <div class="owned">
        <Hint tip={t("craft.currencies.note")} />
        {#each currencies as c}
          <label class="cur">
            <input type="checkbox" checked={owned.includes(c.name)} onchange={() => toggleOwned(c.name)} disabled={clickThrough} />
            {c.name}
            <span class="muted">{c.base_value !== null ? money(c.base_value) : t("upgrades.noPrice")}</span>
          </label>
        {/each}
      </div>
    {/if}
    <div class="actions">
      <button class="primary" onclick={plan} disabled={running || clickThrough || tooFewNow}>{running ? t("craft.planning") : t("craft.plan")}</button>
      {#if running}<IconAction icon="stop" tone="danger" label={t("craft.cancel")} onclick={cancel} />{/if}
      {#if isSlot && slotName}
        <IconAction icon="upgrades" label={t("upgrades.title")} tip={t("craft.upgradesForSlot")} onclick={() => navigate({ view: "upgrades", slot: slotName })} />
      {/if}
    </div>
  {:else}
    <p class="note">{t("common.loading")}</p>
  {/if}

  {#if issues.length}
    <div class="error" role="alert">
      <p>{t("craft.noPlan", { reason: t("craft.issue.intro") })}</p>
      <ul class="issues">
        {#each issues as i}{@const m = issueMessage(i)}<li>{t(m.key, m.values)}</li>{/each}
      </ul>
      {#each issueGroups(issues) as k}
        {@const to = reduceTo(issues, k)}
        {#if to !== null && sentGroups[k]}
          <button class="text" onclick={() => reduceGroup(k)} disabled={running || clickThrough}>{t("craft.issue.reduceGroup", { name: groupName(sentGroups[k].group), count: to })}</button>
        {/if}
      {/each}
      {#if droppable}
        <button class="text" onclick={planWithoutImpossible} disabled={running || clickThrough}>{t("craft.issue.planWithout")}</button>
      {/if}
    </div>
  {:else if failure}
    <p class="error">{t("craft.noPlan", { reason: failure })}</p>
  {/if}

  {#if view}
    {@const plans = view.plans}
    <div class="meta">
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
      <h4>{t("craft.buyVsCraft")}</h4>
      <div class="vs" role="group" aria-label={t("craft.buyVsCraft")}>
        <BigNumber
          label={t("craft.vs.buy")}
          win={versus.winner === "buy"}
          ribbon={versus.winner === "buy" ? t("craft.vs.cheaper") : ""}
          note={bestBuy ? buyLabel(bestBuy.label) : t("craft.noBuyPrice")}
        >
          {@render amount(bestBuy?.base_value ?? null)}
        </BigNumber>
        <span class="versus" aria-hidden="true">{t("craft.vs.versus")}</span>
        <BigNumber
          label={t("craft.vs.craft")}
          win={versus.winner === "craft"}
          ribbon={versus.winner === "craft" ? t("craft.vs.cheaper") : ""}
          note={bestCraft ? t("craft.vs.craftNote") : ""}
        >
          {@render amount(bestCraft?.expected_cost ?? null)}
        </BigNumber>
      </div>
      {#if (versus.winner && versus.percent > 0) || verdict()}
        <p class="save">
          {#if isUnrealistic}<Chip tone="warn" glyph="!">{t("craft.verdict.unrealisticShort")}</Chip>
          {:else if versus.winner && versus.percent > 0}<span aria-hidden="true">▼</span> {t("craft.vs.saves", { percent: versus.percent, side: t(versus.winner === "craft" ? "craft.vs.craft" : "craft.vs.buy") })}{/if}
          {#if verdict()}<Hint tip={verdict() ?? ""} />{/if}
        </p>
      {/if}
      {#if view.buy.length > 1}
        <details>
          <summary>{t("craft.vs.otherPrices", { count: view.buy.length })}</summary>
          <ul>
            {#each view.buy as b}
              <li>
                {buyLabel(b.label)}: <strong>{@render amount(b.base_value)}</strong>
                {#if b.origin}<span class="origin">{ORIGIN[b.origin]()}</span>{/if}
              </li>
            {/each}
          </ul>
        </details>
      {/if}
      {#if tradeEnabled}
        <div class="actions">
          <button onclick={searchBuyPrice} disabled={searching || clickThrough}
            ><Icon name="price" size={16} />{searching ? t("craft.searching") : t("craft.searchBuy")}</button
          >
          <button onclick={seeListings} disabled={loadingListings || clickThrough}
            ><Icon name="listings" size={16} />{loadingListings ? t("craft.searching") : t("hub.act.listings")}</button
          >
        </div>
      {:else}
        <p class="note actions">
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
      <li class="plan" class:best={o.policy}>
        <div class="top">
          <span class="rank" aria-hidden="true">{rank}</span>
          <span class="name">{textOf(p.method_text, p.method)}</span>
          {#if o.policy}<span class="badge">{t("craft.bestPolicy")}</span>{/if}
        </div>
        <div class="row">
          <span class="cost">{@render amount(p.expected_cost)}</span>
          {#if icons.length}
            <ul class="icons" aria-label={t("craft.steps.label", { names: icons.map((i) => i.name).join(", ") })}>
              {#each icons.slice(0, MAX_ICONS) as ic (ic.id)}
                <li title={ic.name}><CraftIcon kind={ic.kind} method={ic.method_kind} icon={ic.icon} name={ic.name} /></li>
              {/each}
              {#if icons.length > MAX_ICONS}<li class="more-icons" aria-hidden="true">+{icons.length - MAX_ICONS}</li>{/if}
            </ul>
          {/if}
          {#if RISK[o.risk]}
            <span class="risk"><Chip tone={RISK_TONE[o.risk] ?? "neutral"} glyph={RISK_GLYPH[o.risk] ?? ""}>{t("craft.risk", { risk: t(RISK[o.risk]) })}</Chip></span>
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
          <Chip tone="neutral">{t(p.figures === "exact" ? "rust.up_figures_exact" : "rust.up_figures_simulated")}</Chip>
          {#if p.success_chance !== null}<Chip tone="info">{t("craft.perAttempt", { chance: pct(p.success_chance) })}</Chip>{/if}
          {#if o.chance_within_budget !== null}<Chip tone="info">{t("craft.withinBudget", { chance: pct(o.chance_within_budget) })}</Chip>{/if}
        </div>
        {#if ownUnpriced(o).length}<p class="note">{t("craft.unpriced", { names: ownUnpriced(o).join(", ") })}</p>{/if}
        <button class="text more" onclick={() => (open = open === o.id ? null : o.id)} aria-expanded={open === o.id}
          >{open === o.id ? t("craft.hideSteps") : t("craft.showSteps")}</button
        >
        {#if open === o.id}
          <div class="tabs" role="group" aria-label={t("craft.flow.show")}>
            <button class="text" aria-pressed={!writtenSteps} onclick={() => (writtenSteps = false)}>{t("craft.flow.tab.diagram")}</button>
            <button class="text" aria-pressed={writtenSteps} onclick={() => (writtenSteps = true)}>{t("craft.flow.tab.text")}</button>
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
      <h4 class="plans-title">{t("craft.plans")} <span class="sc">{t("craft.scale")}</span></h4>
      <ul class="legend" aria-hidden="true">
        <li><i class="lg band"></i>p10 – p90</li>
        <li><i class="lg med"></i>{t("range.median")}</li>
        <li><i class="lg avg"></i>{t("craft.legend.avg")}</li>
        {#if versus.buy !== null}<li><i class="lg buy"></i>{t("craft.legend.buy")}</li>{/if}
      </ul>
      <ol class="plans">
        {#each split.shown as o, i (o.id)}{@render planItem(o, i + 1)}{/each}
      </ol>
      {#if split.costly.length}
        <button class="text" onclick={() => (costlyOpen = !costlyOpen)} aria-expanded={costlyOpen}
          >{t(costlyOpen ? "craft.hideCostly" : "craft.showCostly", { count: split.costly.length })}</button
        >
        {#if costlyOpen}
          <Hint tip={t("craft.costlyNote", { factor: COSTLY_FACTOR })} />
          <ol class="plans">
            {#each split.costly as o, i (o.id)}{@render planItem(o, split.shown.length + i + 1)}{/each}
          </ol>
        {/if}
      {/if}
    {:else}
      <p class="error">{t("craft.noStrategy")}</p>
    {/if}
    {#if plans.skipped.length}
      <button class="text" onclick={() => (skippedOpen = !skippedOpen)} aria-expanded={skippedOpen}
        >{t(skippedOpen ? "craft.hideSkipped" : "craft.showSkipped", { count: plans.skipped.length })}</button
      >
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
    margin-top: 8px;
    font-size: var(--fs-sm);
  }
  .slot {
    margin-left: 6px;
    font-size: var(--fs-2xs);
    color: var(--text-faint);
  }
  .base {
    display: flex;
    justify-content: space-between;
    margin: 2px 0 4px;
    color: var(--r-rare);
  }
  .ilvl :global(input.num) {
    width: 44px;
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0 0 6px;
    padding: 0;
    list-style: none;
  }
  .stats li {
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    padding: 2px 8px;
    border: 1px solid var(--r-magic);
    border-radius: var(--ui-radius-tag);
    font-size: var(--fs-xs);
    color: var(--r-magic);
    background: color-mix(in srgb, var(--r-magic) 9%, transparent);
  }
  .stats li.group {
    border-style: solid;
    border-color: var(--info);
    color: var(--info);
    background: color-mix(in srgb, var(--info) 9%, transparent);
  }
  .broaden {
    padding: 0 4px;
    min-width: 1.6em;
    font-size: var(--fs-xs);
    line-height: 1.3;
  }
  .add-group {
    margin: 0 0 6px;
  }
  .stats li.group.bad,
  .stats li.bad {
    border-color: var(--danger);
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
  }
  .lines {
    display: flex;
    flex-direction: column;
  }
  .issues {
    margin: 2px 0 4px;
    padding-left: 18px;
  }
  .stats li.off {
    border-style: dashed;
    background: transparent;
    opacity: 0.6;
  }
  .stats select {
    min-width: 4.6em;
  }
  .stats label {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 6px;
    align-items: center;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .tier {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }
  .controls,
  .actions {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 6px 0;
  }
  .controls :global(input.num) {
    width: 60px;
  }
  .owned {
    max-height: 140px;
    overflow-y: auto;
    padding: 4px;
    border: 1px solid var(--line);
  }
  .cur {
    display: flex;
    gap: 4px;
    font-size: var(--fs-xs);
  }

  .note {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .buy {
    display: grid;
    gap: var(--space-2);
    margin: var(--space-2) 0;
  }
  .buy h4 {
    margin: 0;
  }
  .buy ul {
    margin: 0 0 4px;
    padding-left: 16px;
  }
  .buy p {
    margin: 0;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-2) 0 0;
  }
  .vs {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: stretch;
    gap: var(--space-2);
  }
  .versus {
    align-self: center;
    font-family: var(--font-display);
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .save {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    font-weight: 700;
    color: var(--success);
  }
  .origin {
    margin-left: 4px;
    padding: 0 4px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .plans-title {
    margin: var(--space-3) 0 0;
  }
  .sc {
    font-family: var(--font-ui);
    font-weight: 400;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin: 4px 0;
    padding: 0;
    list-style: none;
    font-size: var(--fs-xs);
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
  .plans {
    display: grid;
    gap: var(--space-2);
    margin: 6px 0;
    padding: 0;
    list-style: none;
  }
  .plan {
    display: grid;
    gap: 6px;
    min-width: 0;
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .plan.best {
    border-color: var(--primary);
    box-shadow: inset 3px 0 0 var(--primary);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .rank {
    display: grid;
    place-items: center;
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .name {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }
  .cost {
    display: inline-flex;
    align-items: center;
    font-family: var(--font-display);
    font-size: var(--fs-xl);
    font-weight: 700;
    font-variant-numeric: lining-nums tabular-nums;
    color: var(--text);
  }
  .icons {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .icons li {
    display: grid;
    place-items: center;
    min-width: 28px;
    height: 28px;
    color: var(--primary-strong);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .more-icons {
    padding: 0 4px;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .risk {
    margin-left: auto;
  }
  .chances {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .more {
    justify-self: start;
    font-size: var(--fs-xs);
  }
  .badge {
    flex: none;
    padding: 0 8px;
    font-size: var(--fs-xs);
    font-weight: 700;
    color: var(--on-accent);
    background: var(--accent);
    border-radius: var(--ui-radius-tag);
  }
  .tabs {
    display: flex;
    gap: 6px;
    margin: 4px 0;
  }
  .tabs button[aria-pressed="true"] {
    color: var(--accent);
    border-bottom: 2px solid var(--accent);
  }
  .steps {
    margin: 4px 0;
    padding-left: 16px;
    font-size: var(--fs-xs);
    white-space: pre-wrap;
  }
  .steps li {
    list-style: none;
  }
  .steps li.decision {
    color: var(--r-rare);
  }
  .notes,
  .skipped {
    margin: 4px 0;
    padding-left: 16px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
  }
</style>
