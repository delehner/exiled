<script lang="ts">
  // Craft view (issue #67): the best ways to craft a build slot or the last checked item,
  // and "buy vs craft".
  //
  // Policy: opening the view or planning reads only the poe2scout currency prices (no
  // trade request); plans run in the backend off the UI thread, with a time budget and
  // Cancel. A trade search happens only on a click on "Search buy price" (one search + one
  // fetch, ADR 0005). The target is edited here only as a local filter. Every number is an
  // estimate from the crafting data, labelled with where its weights come from.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import type { ItemSource } from "./nav.svelte";
  import { navigate } from "./nav.svelte";
  import { fmtIn, money as units, unitOf } from "./money.svelte";
  import UnitSelect from "./UnitSelect.svelte";
  import type {
    CraftError,
    CraftPlanOption,
    CraftPlans,
    CraftRequest,
    CraftTarget,
    Price,
    PriceOrigin,
    StatTarget,
    WeightsOrigin,
  } from "./domain";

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
      | { kind: "stale"; reason: string }
      | { kind: "bundled"; reason: string };
  }
  interface CraftFailure {
    id: number;
    error: CraftError | null;
    message: string;
  }
  interface CurrencyOption {
    name: string;
    base_value: number | null;
  }
  interface SearchError {
    message: string;
    wait_secs: number | null;
    no_listings: boolean;
  }
  /** A target stat as the view edits it. */
  interface EditStat {
    stat: StatTarget;
    on: boolean;
  }

  let start = $state<CraftStart | null>(null);
  let startError = $state<string | null>(null);
  let stats = $state<EditStat[]>([]);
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
      const s = await invoke<CraftStart>("craft_start", { source: src });
      start = s;
      stats = (s.target?.stats ?? []).map((stat) => ({ stat: { ...stat }, on: true }));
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

  function editedTarget(): CraftTarget | null {
    if (!start?.target) return null;
    return {
      ...start.target,
      min_item_level: itemLevel && itemLevel > 0 ? Math.round(itemLevel) : null,
      stats: stats.filter((s) => s.on).map((s) => ({ ...s.stat })),
    };
  }

  async function plan() {
    const target = editedTarget();
    if (!target) return;
    const seq = ++requestSeq;
    running = true;
    failure = null;
    clearWatchdog();
    watchdog = setTimeout(() => {
      cancel();
      giveUp(seq, "the planner did not answer in time: try again");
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
    } catch (e) {
      if (seq !== requestSeq) return;
      const f = e as CraftFailure;
      failure = f?.message ?? String(e);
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
      const p = planned.find((x) => x.template === s.stat.template && x.max_tier !== null);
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

  const ORIGIN_LABEL: Partial<Record<StatTarget["origin"], string>> = {
    fractured: "fractured: from a fractured base",
    desecrated: "desecrated: planned with bones",
  };
  const hasFractured = $derived(stats.some((s) => s.on && s.stat.origin === "fractured"));

  /** Above this many divines a craft is not realistic: buy, or loosen the target. */
  const UNREALISTIC_DIV = 10_000;
  function unrealistic(v: number | null | undefined): boolean {
    const div = view?.divine_price;
    return v !== null && v !== undefined && !!div && v / div > UNREALISTIC_DIV;
  }

  function cancel() {
    invoke("cancel_craft_plan").catch((e) => console.warn("could not cancel the craft plan", e));
    if (!running) return;
    const seq = requestSeq;
    clearWatchdog();
    watchdog = setTimeout(() => giveUp(seq, "cancelled"), CANCEL_WATCHDOG_MS);
  }

  $effect(() => () => clearWatchdog());

  async function searchBuyPrice() {
    if (searching || clickThrough) return;
    searching = true;
    searchError = null;
    try {
      const price = await invoke<Price>("craft_buy_price", { source });
      if (view) {
        view.buy = [
          ...view.buy.filter((b) => b.label !== "Trade search"),
          { label: "Trade search", base_value: price.base_value, price, origin: price.origin },
        ];
      }
    } catch (e) {
      const err = e as SearchError;
      if (err?.message === "trade_disabled") searchError = "The trade site is off in the settings.";
      else if (err?.no_listings) searchError = "No listings found for this item.";
      else if (err?.wait_secs) searchError = `Trade rate limit: try again in ${err.wait_secs}s.`;
      else searchError = err?.message ?? String(e);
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
        fracturedError = "The listings have no price in the base currency.";
      }
    } catch (e) {
      const err = e as SearchError;
      if (err?.message === "trade_disabled") fracturedError = "The trade site is off in the settings.";
      else if (err?.no_listings) fracturedError = "No fractured base listed.";
      else if (err?.wait_secs) fracturedError = `Trade rate limit: try again in ${err.wait_secs}s.`;
      else fracturedError = err?.message ?? String(e);
    } finally {
      searchingFractured = false;
    }
  }

  function toggleOwned(name: string) {
    owned = owned.includes(name) ? owned.filter((n) => n !== name) : [...owned, name];
  }

  const short = (unit: string) => (unit === "Exalted Orb" ? "ex" : unit === "Divine Orb" ? "div" : unit);

  function fmtNum(n: number): string {
    return n >= 100 ? n.toFixed(0) : n >= 1 ? n.toFixed(1) : n.toFixed(2);
  }

  /** An amount in the base unit, in divines above one divine; capped past what is
   * realistic to craft. */
  function money(v: number | null | undefined): string {
    if (v === null || v === undefined || !Number.isFinite(v)) return "—";
    const unit = view?.plans.base_unit ?? "Exalted Orb";
    if (units.rates) return fmtIn(v, unitOf("craft"), unit);
    const div = view?.divine_price;
    if (div && v / div > UNREALISTIC_DIV) return `> ${UNREALISTIC_DIV.toLocaleString("en")} div`;
    if (div && v >= div) return `${fmtNum(v / div)} div`;
    return `${fmtNum(v)} ${short(unit)}`;
  }

  function pct(p: number | null | undefined): string {
    if (p === null || p === undefined) return "—";
    if (p > 0 && p < 0.001) return "<0.1%";
    return `${(p * 100).toFixed(p < 0.1 ? 1 : 0)}%`;
  }

  const WEIGHTS: Record<WeightsOrigin, string> = {
    uniform: "estimate: every mod equally likely",
    data: "estimate from the game data (no real spawn weights)",
    local: "learned on this machine",
    server: "from players' aggregated crafts",
  };

  const ORIGIN: Record<PriceOrigin, string> = {
    poe2scout: "poe2scout",
    trade: "trade",
    craft_estimate: "craft estimate",
  };

  function tierLabel(s: StatTarget): string {
    if (s.max_tier) return `T${s.max_tier}+`;
    if (s.min !== null) return `≥ ${s.min}`;
    return "any";
  }

  /** The cheapest known buy price. */
  const bestBuy = $derived(
    (view?.buy ?? [])
      .filter((b) => b.base_value !== null)
      .sort((a, b) => (a.base_value ?? 0) - (b.base_value ?? 0))[0] ?? null,
  );
  const bestCraft = $derived(view?.plans.options[0]?.plan ?? null);

  function verdict(): string | null {
    if (bestCraft && unrealistic(bestCraft.expected_cost)) {
      return "Not realistic to craft: buy instead, or loosen the targets (untick mods, accept lower tiers).";
    }
    if (!bestBuy || bestBuy.base_value === null || !bestCraft || bestCraft.expected_cost === null) return null;
    const buy = bestBuy.base_value;
    if (buy < bestCraft.expected_cost) {
      return bestCraft.p50 !== null && bestCraft.p50 < buy
        ? "Buying is cheaper on average, but half of the crafts cost less than buying."
        : "Buying is cheaper.";
    }
    return bestCraft.p90 !== null && bestCraft.p90 > buy
      ? "Crafting is cheaper on average, but 1 craft in 10 costs more than buying."
      : "Crafting is cheaper.";
  }

  /** Guide lines that are decision points ("2. If …:", "Otherwise:", "Stop here", "Start over"). */
  const DECISION = /^\s*(?:[\d.]+\s+)?(If\b|Otherwise|Repeat until|Stop\b|Start over|If no preview)/;

  const isSlot = $derived(source.kind === "slot");
  const slotName = $derived(source.kind === "slot" ? source.slot : null);
</script>

<section class="craft">
  <h3>
    Craft{#if start}: {start.name}{/if}
    {#if slotName}<span class="slot">{slotName}</span>{/if}
  </h3>

  {#if startError}
    <p class="error">{startError}</p>
  {:else if start && !start.target}
    <p class="note">{start.reason ?? "This item is not crafted."}</p>
  {:else if start?.target}
    <p class="base">
      {start.target.base_type ?? "Unknown base"}
      <label class="ilvl"
        >ilvl <input type="number" min="1" max="100" bind:value={itemLevel} placeholder="auto" disabled={clickThrough} /></label
      >
    </p>
    <ul class="stats">
      {#each stats as s}
        <li class:off={!s.on}>
          <label>
            <input type="checkbox" bind:checked={s.on} disabled={clickThrough} />
            {s.stat.template}
            {#if ORIGIN_LABEL[s.stat.origin]}<span class="origin" title={ORIGIN_LABEL[s.stat.origin]}>{s.stat.origin}</span>{/if}
          </label>
          {#if s.stat.max_tier !== null}
            <select bind:value={s.stat.max_tier} disabled={clickThrough || !s.on} aria-label="Worst tier for {s.stat.template}">
              {#each Array.from({ length: Math.max(12, s.stat.max_tier) }, (_, i) => i + 1) as t}<option value={t}>T{t}+</option>{/each}
            </select>
          {:else}
            <span class="tier">{tierLabel(s.stat)}</span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if start.target.notes.length}
      <ul class="notes">
        {#each start.target.notes as n}<li>{n}</li>{/each}
      </ul>
    {/if}
    <div class="controls">
      <button class="text" onclick={loosenAll} disabled={clickThrough || !stats.some((s) => s.on && s.stat.max_tier !== null)}
        >Accept one tier lower</button
      >
      {#if hasFractured}
        <label title="What a base with the fractured mod costs; empty = counted as a plain base"
          >Fractured base <input type="number" min="0" bind:value={fracturedPrice} placeholder="?" disabled={clickThrough} />
          {short(view?.plans.base_unit ?? "Exalted Orb")}</label
        >
        {#if tradeEnabled}
          <button class="text" onclick={searchFracturedBase} disabled={searchingFractured || clickThrough}
            >{searchingFractured ? "Searching…" : "Search price"}</button
          >
        {/if}
      {/if}
    </div>
    {#if fracturedError}<p class="error">{fracturedError}</p>{/if}
    <div class="controls">
      <label>Budget <input type="number" min="0" bind:value={budget} placeholder="none" disabled={clickThrough} /></label>
      <UnitSelect view="craft" label="" disabled={clickThrough} />
      <button class="text" onclick={() => (ownedOpen = !ownedOpen)} aria-expanded={ownedOpen}
        >Currencies{#if owned.length}{" "}({owned.length}){/if}</button
      >
    </div>
    {#if ownedOpen}
      <div class="owned">
        <p class="note">Only use the currencies checked here (none checked = any with a price).</p>
        {#each currencies as c}
          <label class="cur">
            <input type="checkbox" checked={owned.includes(c.name)} onchange={() => toggleOwned(c.name)} disabled={clickThrough} />
            {c.name}
            <span class="muted">{c.base_value !== null ? money(c.base_value) : "no price"}</span>
          </label>
        {/each}
      </div>
    {/if}
    <div class="actions">
      <button class="primary" onclick={plan} disabled={running || clickThrough}>{running ? "Planning…" : "Plan"}</button>
      {#if running}<button onclick={cancel}>Cancel</button>{/if}
      {#if isSlot && slotName}
        <button class="link" onclick={() => navigate({ view: "upgrades", slot: slotName })}>Upgrades for this slot</button>
      {/if}
    </div>
  {:else}
    <p class="note">Loading…</p>
  {/if}

  {#if failure}
    <p class="error">No plan: {failure}</p>
  {/if}

  {#if view}
    {@const plans = view.plans}
    <p class="label">
      Estimates · weights {WEIGHTS[plans.weights]} · data {plans.data_version} · prices poe2scout ({view.league})
    </p>
    {#if view.data_origin.kind === "bundled"}
      <p class="error" role="alert">
        The crafting data for this league could not be downloaded ({view.data_origin.reason}): these plans use the
        made-up test data bundled with exiled and are not real figures.
      </p>
    {:else if view.data_origin.kind === "stale"}
      <p class="note">Using older crafting data ({view.data_origin.reason}).</p>
    {/if}
    {#if plans.unmatched.length}
      <p class="note">Not in the crafting data, left out: {plans.unmatched.join("; ")}</p>
    {/if}
    {#if plans.timed_out}
      <p class="note">Stopped before every strategy was priced; the list may miss cheaper ones.</p>
    {/if}

    <div class="buy">
      <h4>Buy vs craft</h4>
      {#if view.buy.length}
        <ul>
          {#each view.buy as b}
            <li>
              {b.label}: <strong>{money(b.base_value)}</strong>
              {#if b.origin}<span class="origin">{ORIGIN[b.origin]}</span>{/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p class="note">No buy price yet{#if isSlot}{" "}(price the build or search){/if}.</p>
      {/if}
      {#if bestCraft}
        <p>
          Craft ({bestCraft.method}): mean <strong>{money(bestCraft.expected_cost)}</strong>, p50 {money(bestCraft.p50)},
          p90 {money(bestCraft.p90)} <span class="origin">craft estimate</span>
        </p>
      {/if}
      {#if verdict()}<p class="verdict">{verdict()}</p>{/if}
      {#if tradeEnabled}
        <button onclick={searchBuyPrice} disabled={searching || clickThrough}
          >{searching ? "Searching…" : "Search buy price"}</button
        >
      {:else}
        <p class="note">
          The trade site is off: <button class="link" onclick={onopensettings}>open settings</button> to search a buy price.
        </p>
      {/if}
      {#if searchError}<p class="error">{searchError}</p>{/if}
    </div>

    {#if plans.options.length}
      <ol class="plans">
        {#each plans.options as o (o.id)}
          {@const p = o.plan}
          <li>
            <button class="plan" onclick={() => (open = open === o.id ? null : o.id)} aria-expanded={open === o.id}>
              <span class="name">{p.method}{#if o.policy}<span class="badge">best policy</span>{/if}</span>
              <span class="cost">{money(p.expected_cost)}</span>
            </button>
            <p class="figures">
              p50 {money(p.p50)} · p90 {money(p.p90)}
              {#if p.success_chance !== null} · {pct(p.success_chance)} per attempt{/if}
              {#if o.chance_within_budget !== null} · {pct(o.chance_within_budget)} within budget{/if}
              · risk {o.risk} · {p.figures}
            </p>
            {#if p.unpriced.length}<p class="note">Counted as free (no price): {p.unpriced.join(", ")}</p>{/if}
            {#if open === o.id}
              <ol class="steps">
                {#each p.steps as step}
                  <li class:decision={DECISION.test(step)}>{step}</li>
                {/each}
              </ol>
              {#if o.notes.length}
                <ul class="notes">
                  {#each o.notes as n}<li>{n}</li>{/each}
                </ul>
              {/if}
            {/if}
          </li>
        {/each}
      </ol>
    {:else}
      <p class="error">No strategy reaches this target with the available currencies.</p>
    {/if}
    {#if plans.skipped.length}
      <button class="text" onclick={() => (skippedOpen = !skippedOpen)} aria-expanded={skippedOpen}
        >{skippedOpen ? "Hide" : "Show"} {plans.skipped.length} strategies not used</button
      >
      {#if skippedOpen}
        <ul class="skipped">
          {#each plans.skipped as s}<li><code>{s.id}</code>: {s.reason}</li>{/each}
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
  .ilvl input {
    width: 44px;
  }
  .stats {
    margin: 0 0 6px;
    padding: 0;
    list-style: none;
  }
  .stats li {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    padding: 1px 0;
    color: var(--r-magic);
  }
  .stats li.off {
    opacity: 0.5;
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
  .controls input {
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
  .label,
  .note {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .buy {
    margin: 6px 0;
    padding: 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .buy ul {
    margin: 0 0 4px;
    padding-left: 16px;
  }
  .buy p {
    margin: 4px 0;
  }
  .origin {
    margin-left: 4px;
    padding: 0 4px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .verdict {
    color: var(--text);
  }
  .plans {
    margin: 6px 0;
    padding-left: 18px;
  }
  .plans > li {
    margin-bottom: 6px;
  }
  .plan {
    display: flex;
    justify-content: space-between;
    width: 100%;
    text-align: left;
  }
  .badge {
    margin-left: 6px;
    padding: 0 4px;
    font-size: var(--fs-2xs);
    color: var(--on-accent);
    background: var(--accent);
    border-radius: var(--radius-sm);
  }
  .figures {
    margin: 2px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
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
