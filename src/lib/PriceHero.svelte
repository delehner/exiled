<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import Money from "./Money.svelte";
  import InfoTip from "./InfoTip.svelte";
  import ListingStrip from "./ListingStrip.svelte";
  import ConfidenceBar from "./ConfidenceBar.svelte";
  import type { Quote } from "./types";

  // The price, big: the median, the strip of the cheapest listings and how much to trust it.
  // Its own component so the look can be adjusted without touching the item view's logic.
  let {
    quote,
    points = [],
    edited = false,
    stack = 1,
    stackable = true,
  }: {
    quote: Quote;
    /** Listing prices in the quote's unit, when the listings are loaded and share it. */
    points?: number[];
    /** The search has edits: the price is not the item's default search's. */
    edited?: boolean;
    /** Items in the stack that was price-checked (poe2scout prices one unit). */
    stack?: number;
    /** The item stacks (currency): only then is the price "per unit" with a range. */
    stackable?: boolean;
  } = $props();

  const trade = $derived(quote.source === "trade");
  const pinned = $derived(quote.source === "pin");
  const ninja = $derived(quote.source === "poe.ninja");
  const estimate = $derived(quote.source === "poe2scout" && stackable);
  const minutes = $derived(quote.fetched_at === null ? null : Math.max(0, Math.round((Date.now() / 1000 - quote.fetched_at) / 60)));
  const count = $derived(quote.volume ?? 0);
</script>

<div class="hero">
  <p class="big"><Money amount={quote.value} unit={quote.unit} /></p>
  <p class="sub">
    {#if trade}
      {t("quote.median", { count })}{#if edited}<span class="edited"> · {t("quote.edited")}</span>{/if}
    {:else if pinned}
      {t("quote.pinSource")}
    {:else if !stackable}
      {quote.source}
    {:else if quote.low !== null && quote.high !== null}
      {t("quote.perUnit")} · {t("quote.range", { low: quote.low.toFixed(2), high: quote.high.toFixed(2), unit: quote.unit })}
    {:else}
      {t("quote.perUnit")}
    {/if}
    <InfoTip label={t("hub.price.why")}
      ><p>{trade ? t("hub.price.explainTrade") : estimate ? t("quote.scoutEstimateTip") : t("hub.price.explainScout")}</p></InfoTip
    >
  </p>
  {#if !trade && stack > 1}
    <p class="sub stack">
      {t("quote.stackTotal", { count: stack })}: <Money amount={quote.value * stack} unit={quote.unit} />
    </p>
  {/if}
</div>

{#if trade && quote.low !== null && quote.high !== null}
  <ListingStrip
    low={quote.low}
    high={quote.high}
    median={quote.value}
    {points}
    label={t("quote.spread", { count, low: quote.low.toFixed(1), high: quote.high.toFixed(1), unit: quote.unit })}
  />
  <ConfidenceBar {count} />
{/if}

<p class="source">
  {trade ? t("quote.tradeSite") : pinned ? t("quote.pinSource") : estimate ? t("quote.scoutEstimate") : ninja && quote.ninja_pair ? t(quote.ninja_pair === "exalted" ? "quote.ninjaExalted" : "quote.ninjaDivine") : quote.source}{" · "}{quote.league}{#if !trade && !pinned && quote.volume !== null}{" · "}{t(ninja ? "quote.volumeHour" : "quote.volume", { volume: quote.volume })}{/if}{#if ninja && minutes !== null}{" · "}{t("quote.ago", { minutes })}{/if}
  {#if estimate && quote.ninja_unreachable}<InfoTip label={t("quote.ninjaUnreachable")}><p>{t("quote.ninjaUnreachable")}</p></InfoTip>{/if}
</p>

<style>
  .hero {
    text-align: center;
    padding: var(--space-2) 0 0;
    background: radial-gradient(60% 90% at 50% 40%, var(--gold-haze), transparent);
  }
  .big {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-price);
    font-weight: 700;
    line-height: 1.1;
    font-variant-numeric: lining-nums tabular-nums;
    letter-spacing: 0.02em;
    color: var(--r-currency, var(--text));
    filter: var(--text-shadow-deep);
  }
  .sub {
    margin: 2px 0 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .stack {
    color: var(--text);
  }
  .edited {
    color: var(--accent);
  }
  .source {
    margin: 0;
    text-align: center;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
</style>
