<script lang="ts">
  import type { Quote } from "./types";

  let { quote }: { quote: Quote } = $props();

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

  const isTrade = $derived(quote.source === "trade");
  const listings = $derived(quote.volume ?? 0);
</script>

<p class="value">{fmt(quote.value)} <span class="unit">{quote.unit}</span></p>

{#if isTrade}
  <p class="muted">median of {listings} {listings === 1 ? "listing" : "listings"}</p>
  {#if quote.low !== null && quote.high !== null}
    <p class="muted">
      cheapest–{ordinal(listings)}: {fmt(quote.low)}–{fmt(quote.high)} {quote.unit}
    </p>
  {/if}
{:else if quote.low !== null && quote.high !== null}
  <p class="muted">range {fmt(quote.low)}–{fmt(quote.high)} {quote.unit}</p>
{/if}

{#if quote.skipped_mods.length > INLINE_SKIPPED_MAX}
  <details class="skipped">
    <summary>Not searched: {quote.skipped_mods.length} mods</summary>
    <ul>
      {#each quote.skipped_mods as mod}<li>{mod}</li>{/each}
    </ul>
  </details>
{:else if quote.skipped_mods.length}
  <p class="skipped">Not searched: {quote.skipped_mods.join("; ")}</p>
{/if}

<p class="source">
  {isTrade ? "trade site" : quote.source} · {quote.league}{#if !isTrade && quote.volume !== null}
    · vol {quote.volume}{/if}
</p>

<style>
  .value {
    font-size: 22px;
    font-weight: 600;
    margin: 0;
  }
  .unit {
    font-size: 13px;
    font-weight: 400;
    color: #c8a46a;
  }
  .muted,
  .source {
    color: #9a9080;
    margin: 4px 0;
  }
  .source {
    font-size: 11px;
  }
  .skipped {
    margin: 4px 0;
    font-size: 11px;
    color: #7d7466;
  }
  .skipped summary {
    cursor: pointer;
  }
  .skipped summary:focus-visible {
    outline: 2px solid #c8a46a;
    outline-offset: 1px;
  }
  .skipped ul {
    margin: 2px 0 0;
    padding-left: 16px;
  }
</style>
