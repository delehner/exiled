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
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { navigate } from "./nav.svelte";
  import {
    TIERS,
    type BuildCost,
    type BuildPriceState,
    type BuildProgress,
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

  async function price() {
    if (busy || clickThrough) return;
    busy = true;
    cancelling = false;
    error = null;
    cancelledEarly = false;
    progress = null;
    try {
      cost = await invoke<BuildCost>("price_build");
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

  const short = (unit: string) => (unit === "Exalted Orb" ? "ex" : unit === "Divine Orb" ? "div" : unit);

  function fmtNum(n: number): string {
    return n >= 100 ? n.toFixed(0) : n >= 1 ? n.toFixed(1) : n.toFixed(2);
  }

  /** An amount in the build's base unit, in divines above one divine. */
  function fmtBase(v: number, c: BuildCost): string {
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
    <button class="primary" onclick={price} disabled={busy || clickThrough}>
      {cost ? "Price again" : "Price this build"}
    </button>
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
    {#if cost.stopped === "cancelled"}
      <p class="note">Cancelled. Price again to finish; finished searches are reused for 30 minutes.</p>
    {:else if cost.stopped}
      <p class="error">Stopped: {cost.stopped}</p>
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
