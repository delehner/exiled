<script lang="ts">
  import { formatNumber, t } from "./i18n/index.svelte";
  import { rangePos } from "./price/range";
  // The price's range (change overlay-ia-personagem-hub, B.1): a bar from the cheapest to the
  // dearest of the listings, a tick at the median and a dot per listing when they share the
  // quote's currency; min, "median" and max under it. `label` says it all to a screen reader.
  let {
    low,
    high,
    median,
    points = [],
    label,
  }: { low: number; high: number; median: number; points?: number[]; label: string } = $props();

  const x = (v: number) => rangePos(v, low, high);
  const fmt = (n: number) => {
    const digits = Math.abs(n) >= 100 ? 0 : Math.abs(n) >= 1 ? 1 : 2;
    return formatNumber(n, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  };
</script>

<div class="range">
  <div class="bar" role="img" aria-label={label}>
    <span class="track"></span>
    <span class="end" style:left="0%"></span>
    <span class="end" style:left="100%"></span>
    {#each points as p, i (i)}<span class="dot" style:left="{x(p)}%"></span>{/each}
    <span class="med" style:left="{x(median)}%"></span>
  </div>
  <p class="ends" aria-hidden="true">
    <span>{fmt(low)}</span><span class="lbl">{t("price.median")}</span><span>{fmt(high)}</span>
  </p>
</div>

<style>
  .bar {
    position: relative;
    height: 28px;
    margin: 0 4px;
  }
  .bar span {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
  }
  .track {
    left: 50%;
    width: 100%;
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--line-strong), var(--primary), var(--line-strong));
  }
  .end {
    width: 2px;
    height: 16px;
    background: var(--text-muted);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--primary);
    opacity: 0.7;
  }
  .med {
    width: 4px;
    height: 28px;
    border-radius: 2px;
    background: var(--primary-strong);
    box-shadow: 0 0 10px var(--glow);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin: var(--gap-1) 0 0;
    font-size: var(--fs-body);
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .lbl {
    color: var(--text-muted);
  }
</style>
