<script lang="ts">
  import { t } from "./i18n/index.svelte";

  // Where a cost typically lands: the p10 to p90 band, the median tick, the mean diamond and
  // an optional dashed reference (the buy price), on a log scale shared by every bar that is
  // given the same `min`/`max`. `fmt` writes an amount; `summary` is the text alternative.
  let {
    p10,
    p50,
    p90,
    mean = null,
    reference = null,
    min,
    max,
    fmt,
    summary,
  }: {
    p10: number | null;
    p50: number | null;
    p90: number | null;
    mean?: number | null;
    reference?: number | null;
    min: number;
    max: number;
    fmt: (v: number) => string;
    summary: string;
  } = $props();

  const floor = $derived(Number.isFinite(min) && min > 0 ? min : 1e-6);
  const span = $derived(Math.log(Math.max(max, floor * 1.01)) - Math.log(floor));
  const pos = (v: number) => Math.min(100, Math.max(0, ((Math.log(Math.max(v, floor)) - Math.log(floor)) / span) * 100));
  const ordered = $derived(p10 !== null && p90 !== null && p10 > p90 ? [p90, p10] : [p10, p90]);
  const lo = $derived(ordered[0] !== null ? pos(ordered[0]) : null);
  const hi = $derived(ordered[1] !== null ? pos(ordered[1]) : null);
</script>

<div class="range">
  <div class="rng" role="img" aria-label={summary}>
    <span class="track"></span>
    {#if lo !== null && hi !== null}<span class="band" style:left="{lo}%" style:width="{Math.max(hi - lo, 1)}%"></span>{/if}
    {#if p50 !== null}<span class="med" style:left="{pos(p50)}%"></span>{/if}
    {#if mean !== null}<span class="avg" style:left="{pos(mean)}%"></span>{/if}
    {#if reference !== null}<span class="ref" style:left="{pos(reference)}%"></span>{/if}
  </div>
  <p class="ends" aria-hidden="true">
    <span>{ordered[0] !== null ? fmt(ordered[0]) : "—"}</span>
    {#if p50 !== null}<span class="mid">{t("range.median")} {fmt(p50)}</span>{/if}
    <span>{ordered[1] !== null ? fmt(ordered[1]) : "—"}</span>
  </p>
</div>

<style>
  .rng {
    position: relative;
    height: 24px;
  }
  .rng span {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
  }
  .track {
    left: 50%;
    width: 100%;
    height: 4px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
  }
  .band {
    height: 10px;
    background: color-mix(in srgb, var(--primary) 55%, transparent);
    border: 1px solid var(--primary);
    border-radius: 3px;
    transform: translate(0, -50%) !important;
  }
  .med {
    width: 3px;
    height: 20px;
    background: var(--focus);
  }
  .avg {
    width: 9px;
    height: 9px;
    background: var(--text);
    border: 1px solid var(--bg-solid);
    transform: translate(-50%, -50%) rotate(45deg) !important;
  }
  .ref {
    width: 0;
    height: 22px;
    border-left: 2px dashed var(--info);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
    margin: 0;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
