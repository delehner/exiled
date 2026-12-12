<script lang="ts">
  import Hint from "./Hint.svelte";
  import { t } from "./i18n/index.svelte";
  import type { Snippet } from "svelte";
  import { spread } from "./craftFlow";
  // How the total cost of the plan spreads over many crafts: bars of equal probability
  // (taller = more crafts end there), with the cheap end, the median, the expensive end and
  // the mean marked. Amounts come in the view's selected unit through `money`.
  let {
    quantiles,
    p10,
    p50,
    p90,
    mean,
    money,
    amount,
  }: {
    quantiles: number[];
    p10: number | null;
    p50: number | null;
    p90: number | null;
    mean: number | null;
    money: (v: number | null | undefined) => string;
    amount: Snippet<[number | null | undefined]>;
  } = $props();

  const s = $derived(spread(quantiles, [p10, p50, p90, mean]));
  const marks = $derived(
    s
      ? [
          { id: "p10", v: p10, label: t("craft.chart.p10") },
          { id: "p50", v: p50, label: t("craft.chart.p50") },
          { id: "mean", v: mean, label: t("craft.chart.mean") },
          { id: "p90", v: p90, label: t("craft.chart.p90") },
        ]
          .map((m) => ({ ...m, x: s.at(m.v) }))
          .filter((m): m is typeof m & { x: number } => m.x !== null)
      : [],
  );
  const summary = $derived(
    t("craft.chart.summary", { p10: money(p10), p50: money(p50), mean: money(mean), p90: money(p90) }),
  );
</script>

{#if s}
  <figure class="chart">
    <figcaption class="x-cap">{t("craft.chart.title")}</figcaption>
    <div class="plot" role="img" aria-label={summary}>
      <svg viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true">
        <line class="base" x1="0" y1="39.5" x2="100" y2="39.5" />
        {#each s.bars as b}
          <rect class="bar" x={b.x * 100} y={39 - b.h * 36} width={Math.max(b.w * 100 - 0.4, 0.3)} height={b.h * 36} />
        {/each}
        {#each marks as m (m.id)}
          <line class="mark {m.id}" x1={m.x * 100} y1="1" x2={m.x * 100} y2="39.5" />
        {/each}
      </svg>
    </div>
    <ul class="legend">
      {#each marks as m (m.id)}
        <li><span class="key {m.id}" aria-hidden="true"></span>{m.label}: <strong>{@render amount(m.v)}</strong></li>
      {/each}
    </ul>
    <Hint tip={t("craft.chart.hint")} />
  </figure>
{/if}

<style>
  .chart {
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    background: var(--surface-sunken);
  }
  figcaption {
    display: block;
  }
  .plot {
    height: 64px;
    margin: 4px 0;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .base {
    stroke: var(--line-strong);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .bar {
    fill: var(--primary);
    fill-opacity: 0.45;
  }
  .mark {
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .mark.p10,
  .mark.p90 {
    stroke: var(--text-muted);
  }
  .mark.p10 {
    stroke-dasharray: 4 3;
  }
  .mark.p90 {
    stroke-dasharray: 1 3;
  }
  .mark.p50 {
    stroke: var(--info);
  }
  .mark.mean {
    stroke: var(--ember);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--fs-secondary);
    color: var(--text-2);
  }
  .key {
    display: inline-block;
    width: 10px;
    height: 0;
    margin-right: 4px;
    border-top: 2px solid var(--text-muted);
    vertical-align: middle;
  }
  .key.p10 {
    border-top-style: dashed;
  }
  .key.p90 {
    border-top-style: dotted;
  }
  .key.p50 {
    border-top-color: var(--info);
  }
  .key.mean {
    border-top-color: var(--ember);
  }
  .hint {
    margin: 4px 0 0;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
</style>
