<script lang="ts">
  import { formatNumber } from "./i18n/index.svelte";
  // The strip chart of the cheapest listings: a band from the cheapest to the dearest, a dot
  // per listing when they share the quote's currency, and a bar at the median. Decorative:
  // the numbers are in the text around it, and `label` says it all to a screen reader.
  let {
    low,
    high,
    median,
    points = [],
    label,
  }: { low: number; high: number; median: number; points?: number[]; label: string } = $props();

  const pad = $derived((high - low || Math.abs(median) || 1) * 0.12);
  const x = (v: number) => ((v - (low - pad)) / (high - low + 2 * pad)) * 100;
  const fmt = (n: number) => {
    const digits = Math.abs(n) >= 100 ? 0 : Math.abs(n) >= 1 ? 1 : 2;
    return formatNumber(n, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  };
</script>

<div class="strip">
  <div class="sc" role="img" aria-label={label}>
    <span class="axis"></span>
    <span class="band" style:left="{x(low)}%" style:width="{Math.max(x(high) - x(low), 1)}%"></span>
    {#each points as p, i (i)}<span class="dot" style:left="{x(p)}%"></span>{/each}
    <span class="med" style:left="{x(median)}%"></span>
  </div>
  <p class="ends" aria-hidden="true"><span>{fmt(low)}</span><span>{fmt(high)}</span></p>
</div>

<style>
  .sc {
    position: relative;
    height: 30px;
  }
  .sc span {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
  }
  .axis {
    left: 50%;
    width: 100%;
    height: 2px;
    background: var(--line-strong);
  }
  .band {
    height: 14px;
    background: var(--primary-faint);
    border-radius: 3px;
    transform: translateY(-50%) !important;
  }
  .dot {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--primary);
    border: 2px solid var(--surface);
  }
  .med {
    width: 3px;
    height: 28px;
    background: var(--focus);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
