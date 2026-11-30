<script lang="ts">
  import type { Quote, TradeFilters } from "./types";
  import TradeFilterEditor from "./TradeFilterEditor.svelte";

  // Remounted for every price check (App keys it on the check), so `edited` starts empty.
  let {
    quote = null,
    filters = null,
    skippedMods = [],
    reason = null,
    clickThrough = false,
  }: {
    /** The hotkey quote; null when the check got no price (e.g. no listings). */
    quote?: Quote | null;
    /** The trade search the check built, editable; null when there is none. */
    filters?: TradeFilters | null;
    skippedMods?: string[];
    /** Why the check got no price, shown until a "Search again" finds one. */
    reason?: string | null;
    clickThrough?: boolean;
  } = $props();

  /** Result of "Search again"; the hotkey quote until the player searches with edits. */
  let edited = $state<Quote | null>(null);
  /** The last "Search again" found no listings; cleared when the next one starts, so a
   * later rate-limit or network error doesn't keep saying so. */
  let noListings = $state(false);
  const shown = $derived(noListings ? null : (edited ?? quote));

  function onquote(q: Quote) {
    edited = q;
    noListings = false;
  }

  const INLINE_SKIPPED_MAX = 2;

  const fmt = (n: number) => (n >= 100 ? n.toFixed(0) : n >= 1 ? n.toFixed(1) : n.toFixed(2));

  function ordinal(n: number): string {
    const rem100 = n % 100;
    if (rem100 >= 11 && rem100 <= 13) return `${n}th`;
    switch (n % 10) {
      case 1:
        return `${n}st`;
      case 2:
        return `${n}nd`;
      case 3:
        return `${n}rd`;
      default:
        return `${n}th`;
    }
  }

  const isTrade = $derived(shown?.source === "trade");
  const listings = $derived(shown?.volume ?? 0);
</script>

{#if shown}
  <p class="value">{fmt(shown.value)} <span class="unit">{shown.unit}</span></p>

  {#if isTrade}
    <p class="muted">
      median of {listings} {listings === 1 ? "listing" : "listings"}{#if edited}
        <span class="edited">· edited search</span>{/if}
    </p>
    {#if shown.low !== null && shown.high !== null}
      <p class="muted">
        cheapest–{ordinal(listings)}: {fmt(shown.low)}–{fmt(shown.high)} {shown.unit}
      </p>
    {/if}
  {:else if shown.low !== null && shown.high !== null}
    <p class="muted">range {fmt(shown.low)}–{fmt(shown.high)} {shown.unit}</p>
  {/if}
{:else if noListings}
  <p class="muted" role="status">No listings for this search.</p>
{:else if reason}
  <p class="muted">{reason}</p>
{/if}

{#if skippedMods.length > INLINE_SKIPPED_MAX}
  <details class="skipped">
    <summary>Not searched: {skippedMods.length} mods</summary>
    <ul>
      {#each skippedMods as mod}<li>{mod}</li>{/each}
    </ul>
  </details>
{:else if skippedMods.length}
  <p class="skipped">Not searched: {skippedMods.join("; ")}</p>
{/if}

{#if shown}
  <p class="source">
    {isTrade ? "trade site" : shown.source} · {shown.league}{#if !isTrade && shown.volume !== null}
      · vol {shown.volume}{/if}
  </p>
{/if}

{#if filters}
  <TradeFilterEditor
    initial={filters}
    {clickThrough}
    open={quote === null}
    {onquote}
    onnolistings={() => (noListings = true)}
    onsearch={() => (noListings = false)}
  />
{/if}

<style>
  .value {
    margin: 2px 0 4px;
    text-align: center;
    font-family: var(--font-display);
    font-size: var(--fs-price);
    font-weight: 700;
    font-variant-numeric: lining-nums tabular-nums;
    line-height: 1.1;
    letter-spacing: 0.02em;
    background: var(--title-grad);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    filter: drop-shadow(0 2px 10px rgb(0 0 0 / 0.6));
  }
  .unit {
    font-family: var(--font-ui);
    font-size: var(--fs-md);
    font-weight: 400;
    letter-spacing: 0;
    -webkit-background-clip: border-box;
    background-clip: border-box;
    background: none;
    color: var(--text-2);
  }
  .muted,
  .source {
    margin: 2px 0;
    text-align: center;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .source {
    font-size: var(--fs-xs);
  }
  .edited {
    color: var(--accent);
  }
  .skipped {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-faint);
  }
  .skipped summary {
    cursor: pointer;
  }
  .skipped summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .skipped ul {
    margin: 2px 0 0;
    padding-left: 16px;
  }
</style>
