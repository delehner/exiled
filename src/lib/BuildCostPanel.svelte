<script lang="ts">
  import { currentHotkeys } from "./hotkeys.svelte";
  // Price of the imported build: per slot and in total, in three tiers.
  //
  // Policy (ADR 0006): searches happen only when the player clicks "Price this build",
  // one at a time through the backend's rate limiter. Progress and rate-limit waits come
  // as `build-price` events; Cancel stops before the next search. Nothing is priced
  // automatically, on input or on a timer. The run lives in the backend: a view opened
  // during it reads its state (`get_build_price_state`) and gets the result from
  // `build-price-done`, so switching views never loses Cancel or the progress.
  //
  // The last result is saved per build and league (build-price.json) and shown again with
  // its age; past 30 minutes it is marked stale but stays. A run stopped early (rate limit,
  // Cancel) can be resumed with "Price missing only", which searches only the tiers left
  // pending; "Re-price all" prices everything again (still one click, one search at a time).
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { navigate } from "./nav.svelte";
  import { fmtIn, fmtNum, money, short, unitOf } from "./money.svelte";
  import UnitSelect from "./UnitSelect.svelte";
  import {
    TIERS,
    type BuildCost,
    type BuildPriceState,
    type BuildProgress,
    type PriceMode,
    type Tier,
    type TierOutcome,
  } from "./types";

  let {
    clickThrough,
    tradeEnabled,
    onopensettings,
  }: { clickThrough: boolean; tradeEnabled: boolean; onopensettings: () => void } = $props();

  let cost = $state<BuildCost | null>(null);
  let busy = $state(false);
  let cancelling = $state(false);
  let progress = $state<BuildProgress | null>(null);
  let error = $state<string | null>(null);
  /** Cancelled before any search (while the build was loading): not an error. */
  let cancelledEarly = $state(false);

  const TIER_LABEL: Record<Tier, string> = { budget: "Budget", recommended: "Recommended", ideal: "Ideal" };
  /** Same rule as the backend's search cache (ADR 0006). */
  const STALE_SECS = 30 * 60;

  let now = $state(Math.floor(Date.now() / 1000));
  $effect(() => {
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 30_000);
    return () => clearInterval(t);
  });

  /** Tiers "Price missing only" would price: not reached, or skipped while trade was off. */
  const missing = $derived(
    cost
      ? cost.slots.reduce(
          (n, s) =>
            n +
            TIERS.filter((t) => s.tiers[t].status === "pending" || (tradeEnabled && s.tiers[t].status === "trade_disabled"))
              .length,
          0,
        )
      : 0,
  );

  /** Oldest price of the result (Unix seconds), else when the run ended. */
  const oldest = $derived.by(() => {
    if (!cost) return null;
    let min: number | null = null;
    for (const s of cost.slots)
      for (const t of TIERS) {
        const o = s.tiers[t];
        if (o.status === "priced" && o.at !== null && (min === null || o.at < min)) min = o.at;
      }
    return min ?? (cost.priced_at > 0 ? cost.priced_at : null);
  });
  const stale = $derived(cost !== null && (oldest === null || now - oldest >= STALE_SECS));

  function age(secs: number): string {
    if (secs < 60) return "just now";
    if (secs < 3600) return `${Math.floor(secs / 60)} min ago`;
    if (secs < 86400) return `${Math.floor(secs / 3600)} h ago`;
    return `${Math.floor(secs / 86400)} d ago`;
  }

  $effect(() => {
    // A done event that arrives before a reply below makes that reply stale.
    let doneSeen = false;
    invoke<BuildCost | null>("get_build_cost")
      .then((c) => {
        if (!doneSeen) cost = c;
      })
      .catch((e) => console.warn("could not read the build cost", e));
    const unlisten = [
      listen<BuildProgress>("build-price", (e) => {
        busy = true;
        progress = e.payload;
      }),
      // `null` when the run ended without a result (error, cancelled while loading).
      listen<BuildCost | null>("build-price-done", (e) => {
        doneSeen = true;
        if (e.payload) cost = e.payload;
        busy = false;
        cancelling = false;
        progress = null;
      }),
    ];
    // Listen first, then read the state, so no event of a running build falls between.
    Promise.all(unlisten)
      .then(() => invoke<BuildPriceState>("get_build_price_state"))
      .then((s) => {
        if (!s.running || doneSeen) return;
        busy = true;
        cancelling = s.cancelling;
        progress = s.progress;
      })
      .catch((e) => console.warn("could not read the build price state", e));
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  async function price(mode: PriceMode) {
    if (busy || clickThrough) return;
    busy = true;
    cancelling = false;
    error = null;
    cancelledEarly = false;
    progress = null;
    try {
      cost = await invoke<BuildCost>("price_build", { mode });
    } catch (e: unknown) {
      // The backend answers "cancelled" when Cancel came before the first search.
      if (String(e) === "cancelled") cancelledEarly = true;
      else error = String(e);
    } finally {
      busy = false;
      progress = null;
    }
  }

  function cancel() {
    cancelling = true;
    invoke("cancel_build_price").catch((e) => console.warn("could not cancel", e));
  }

  /** An amount in the build's base unit, in the view's unit (Unit picker); without
   * poe2scout rates, in divines above one divine as before. */
  function fmtBase(v: number, c: BuildCost): string {
    if (money.rates) return fmtIn(v, unitOf("build_cost"), c.unit);
    if (c.divine_price && v >= c.divine_price) return `${fmtNum(v / c.divine_price)} div`;
    return `${fmtNum(v)} ${short(c.unit ?? "")}`;
  }

  function cell(o: TierOutcome, c: BuildCost): string {
    switch (o.status) {
      case "priced":
        return o.base !== null ? fmtBase(o.base, c) : `${fmtNum(o.value)} ${short(o.unit)}`;
      case "failed":
        return "—";
      case "trade_disabled":
        return "off";
      case "pending":
        return "…";
    }
  }

  function title(o: TierOutcome): string {
    switch (o.status) {
      case "priced":
        return o.listings !== null ? `${o.listings} listings` : "";
      case "failed":
        return o.reason;
      case "trade_disabled":
        return "The trade site is off in the settings";
      case "pending":
        return "Not priced: the run stopped first";
    }
  }
</script>

<section class="cost" aria-labelledby="cost-title">
  <h3 id="cost-title">Build cost</h3>
  {#if !tradeEnabled}
    <p class="note">
      The trade site is off: only uniques are priced (poe2scout).
      <button class="link" onclick={onopensettings}>Open settings</button>
    </p>
  {:else}
    <p class="note">
      Each rare or magic item takes up to 3 trade searches (budget, recommended, ideal), sent one at a time within the
      trade site's rate limit. A build can take a few minutes; nothing is searched until you click.
    </p>
  {/if}

  <div class="actions">
    {#if cost && missing > 0}
      <button class="primary" onclick={() => price("missing")} disabled={busy || clickThrough} title="Keeps what is priced and searches only the {missing} missing tiers">
        Price missing only ({missing})
      </button>
      <button onclick={() => price("all")} disabled={busy || clickThrough}>Re-price all</button>
    {:else}
      <button class="primary" onclick={() => price("all")} disabled={busy || clickThrough}>
        {cost ? "Re-price all" : "Price this build"}
      </button>
    {/if}
    <UnitSelect view="build_cost" />
    {#if busy}
      <button onclick={cancel} disabled={cancelling}>{cancelling ? "Cancelling…" : "Cancel"}</button>
    {/if}
  </div>
  {#if clickThrough}
    <p class="note">Click-through is on: {#if currentHotkeys.click_through}press <kbd>{currentHotkeys.click_through}</kbd> (or open the overlay from the tray) to use the overlay{:else}open the overlay from the tray to use the overlay{/if}.</p>
  {/if}

  {#if busy}
    <p class="progress" role="status">
      {#if progress?.kind === "waiting"}
        Waiting for the trade rate limit: {progress.wait_secs} s · {progress.done}/{progress.total}
      {:else if progress?.kind === "searching"}
        Searching {progress.slot} ({progress.tier}) · {progress.done}/{progress.total}
      {:else}
        Preparing…
      {/if}
    </p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if cancelledEarly && !busy}<p class="note">Cancelled before any search.</p>{/if}

  {#if cost}
    {#if oldest !== null}
      <p class="note" class:stale>
        Priced {age(now - oldest)}{#if cost.reused} · {cost.reused} tiers kept from the last run{/if}{#if stale}
          · stale: prices may have moved; Re-price all to refresh{/if}
      </p>
    {/if}
    {#if cost.stopped === "cancelled"}
      <p class="note">Cancelled. Price missing only to finish; nothing priced is searched again.</p>
    {:else if cost.stopped}
      <p class="error">Stopped: {cost.stopped}. Price missing only to resume later.</p>
    {/if}
    <table>
      <thead>
        <tr>
          <th scope="col">Slot</th>
          {#each TIERS as tier}<th scope="col" class="num">{TIER_LABEL[tier]}</th>{/each}
        </tr>
      </thead>
      <tbody>
        {#each cost.slots as slot}
          <tr>
            <th scope="row" class={slot.rarity} title={slot.skipped_mods.length ? `Not searched: ${slot.skipped_mods.join("; ")}` : ""}>
              <span class="slot">{slot.slots[0]}</span>
              {slot.name}
              {#if slot.rarity !== "unique"}
                <button
                  class="link craft"
                  onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: slot.slots[0] } })}
                  aria-label="Craft vs buy: {slot.slots[0]}">Craft vs buy</button
                >
              {/if}
            </th>
            {#each TIERS as tier}
              <td class="num {slot.tiers[tier].status}" title={title(slot.tiers[tier])}>{cell(slot.tiers[tier], cost)}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
      <tfoot>
        <tr>
          <th scope="row">Total</th>
          {#each TIERS as tier}
            <td class="num">
              {cost.unit ? fmtBase(cost.totals[tier].value, cost) : "—"}
              {#if cost.totals[tier].missing}<span class="missing" title="slots without a price">+{cost.totals[tier].missing}?</span>{/if}
            </td>
          {/each}
        </tr>
      </tfoot>
    </table>
    <p class="source">
      Median of the 10 cheapest listings per tier (uniques: poe2scout){#if cost.league} · {cost.league}{/if}
      · {cost.searches} trade {cost.searches === 1 ? "search" : "searches"}
    </p>
  {/if}
</section>

<style>
  .cost {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  h3 {
    margin: 0 0 4px;
    font-size: var(--fs-sm);
    color: var(--accent);
  }
  .note,
  .source {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 6px 0;
  }
  button {
    padding: 2px 8px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text);
    background: var(--surface-active);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  button.primary,
  .link {
    color: var(--accent);
    background: var(--chip-bg);
  }
  .link {
    padding: 0 6px;
    font-size: var(--fs-xs);
  }
  .link.craft {
    display: block;
    margin-top: 2px;
    font-size: var(--fs-2xs);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .note.stale {
    color: var(--accent);
  }
  .progress {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--accent);
  }
  .error {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--danger);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-xs);
  }
  th,
  td {
    padding: 2px 3px;
    text-align: left;
    font-weight: 400;
    border-bottom: 1px solid var(--line);
  }
  thead th {
    color: var(--text-faint);
    font-size: var(--fs-2xs);
  }
  tfoot th,
  tfoot td {
    font-weight: 600;
    border-bottom: none;
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .slot {
    display: block;
    font-size: var(--fs-2xs);
    color: var(--text-faint);
  }
  th.rare { color: var(--r-rare); }
  th.unique { color: var(--r-unique); }
  th.magic { color: var(--r-magic); }
  td.failed,
  td.trade_disabled,
  td.pending {
    color: var(--text-faint);
  }
  .missing {
    font-size: var(--fs-2xs);
    font-weight: 400;
    color: var(--text-faint);
  }
  kbd {
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    padding: 0 3px;
  }
</style>
