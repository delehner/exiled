<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "./i18n/index.svelte";
  import Money from "./Money.svelte";
  import Chip from "./ui/Chip.svelte";
  import Hint from "./Hint.svelte";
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
    extra,
  }: {
    /** More controls for the source row (the pencil that sets your own price). */
    extra?: Snippet;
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
  // poe.ninja names the pair only for items priced through one; the Divine and Exalted Orbs
  // are the rate itself (`ninja_pair` null) and read just "poe.ninja".
  const sourceName = $derived(
    trade
      ? t("quote.tradeSite")
      : pinned
        ? t("quote.pinSource")
        : estimate
          ? t("quote.scoutEstimate")
          : ninja
            ? quote.ninja_pair === "exalted"
              ? t("quote.ninjaExalted")
              : quote.ninja_pair === "divine"
                ? t("quote.ninjaDivine")
                : "poe.ninja"
            : quote.source,
  );
</script>

<div class="hero">
  <p class="big"><Money amount={quote.value} unit={quote.unit} /></p>
  {#if trade || (stackable && !pinned) || (!trade && stack > 1)}
    <p class="sub">
      {#if trade}
        {t("quote.median", { count })}{#if edited}<span class="edited"> · {t("quote.edited")}</span>{/if}
      {:else if stackable && !pinned}
        {t("quote.perUnit")}
      {/if}
      {#if !trade && stack > 1}
        {#if stackable && !pinned}{" · "}{/if}<span class="stack">{t("quote.stackTotal", { count: stack })}: <Money amount={quote.value * stack} unit={quote.unit} /></span>
      {/if}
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

<div class="source">
  <Chip tone="neutral">{sourceName}{" · "}{quote.league}{#if !trade && !pinned && quote.volume !== null}{" · "}{t(ninja ? "quote.volumeHour" : "quote.volume", { volume: quote.volume })}{/if}{#if ninja && minutes !== null}{" · "}{t("quote.ago", { minutes })}{/if}</Chip>
  <Hint name={t("hub.price.why")}>
    {#if estimate && quote.low !== null && quote.high !== null}<p>{t("quote.range", { low: quote.low.toFixed(2), high: quote.high.toFixed(2), unit: quote.unit })}</p>{/if}
    <p>{trade ? t("hub.price.explainTrade") : estimate ? t("quote.scoutEstimateTip") : t("hub.price.explainScout")}</p>
    {#if estimate && quote.ninja_unreachable}<p>{t("quote.ninjaUnreachable")}</p>{/if}
  </Hint>
  {@render extra?.()}
</div>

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
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    margin: 0;
  }
</style>
