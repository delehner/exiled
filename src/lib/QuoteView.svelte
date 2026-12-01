<script lang="ts">
  import { formatNumber, t } from "./i18n/index.svelte";
  import type { Quote, TradeFilters } from "./types";
  import TradeFilterEditor from "./TradeFilterEditor.svelte";
  import GameIcon from "./GameIcon.svelte";
  import Money from "./Money.svelte";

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

  const fmt = (n: number) => {
    const digits = n >= 100 ? 0 : n >= 1 ? 1 : 2;
    return formatNumber(n, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  };

  const isTrade = $derived(shown?.source === "trade");
  const listings = $derived(shown?.volume ?? 0);
</script>

{#if shown}
  {#if shown.icon}
    <p class="item-icon"><GameIcon url={shown.icon} alt={t("icon.item")} size="32px" /></p>
  {/if}
  <p class="value"><Money amount={shown.value} unit={shown.unit} /></p>

  {#if isTrade}
    <p class="muted">
      {t("quote.median", { count: listings })}{#if edited}
        <span class="edited">· {t("quote.edited")}</span>{/if}
    </p>
    {#if shown.low !== null && shown.high !== null}
      <p class="muted">
        {t("quote.spread", { count: listings, low: fmt(shown.low), high: fmt(shown.high), unit: shown.unit })}
      </p>
    {/if}
  {:else if shown.low !== null && shown.high !== null}
    <p class="muted">{t("quote.range", { low: fmt(shown.low), high: fmt(shown.high), unit: shown.unit })}</p>
  {/if}
{:else if noListings}
  <p class="muted" role="status">{t("quote.noListings")}</p>
{:else if reason}
  <p class="muted">{reason}</p>
{/if}

{#if skippedMods.length > INLINE_SKIPPED_MAX}
  <details class="skipped">
    <summary>{t("quote.notSearchedCount", { count: skippedMods.length })}</summary>
    <ul>
      {#each skippedMods as mod}<li>{mod}</li>{/each}
    </ul>
  </details>
{:else if skippedMods.length}
  <p class="skipped">{t("quote.notSearched", { mods: skippedMods.join("; ") })}</p>
{/if}

{#if shown}
  <p class="source">
    {isTrade ? t("quote.tradeSite") : shown.source} · {shown.league}{#if !isTrade && shown.volume !== null}
      · {t("quote.volume", { volume: shown.volume })}{/if}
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
    filter: var(--text-shadow-deep);
  }
  .item-icon {
    margin: 0;
    text-align: center;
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
