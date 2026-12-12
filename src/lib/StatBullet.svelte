<script lang="ts">
  import { formatNumber, t } from "./i18n/index.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";

  // One stat as a bullet bar: the candidate's value as the fill, the current value as a tick and
  // the build's target as a bracket. The fill is green once the target is reached. The numbers are
  // written next to it, so the bar never carries the meaning alone.
  let {
    label,
    current,
    candidate,
    target,
  }: { label: string; current: number; candidate: number; target: number | null } = $props();

  const top = $derived(Math.max(current, candidate, target ?? 0, 1) * 1.08);
  const pct = (v: number) => `${Math.min(100, Math.max(0, (v / top) * 100))}%`;
  const fmt = (v: number) => formatNumber(v, { maximumFractionDigits: Number.isInteger(v) ? 0 : 1 });
  const met = $derived(target !== null && candidate >= target);
  const worse = $derived(candidate < current);
</script>

<div class="bullet" class:met class:worse>
  <p class="line">
    <span class="lab">{label}</span>
    <span class="nums"
      >{fmt(current)} → {fmt(candidate)}{#if target !== null}{" "}<span class="want">({t("upgrades.wants", { value: fmt(target) })})</span>{/if}</span
    >
    <span class="mark" aria-hidden="true">{#if met}<LucideIcon name="check" size={16} />{:else if worse}<LucideIcon name="trending-down" size={16} />{/if}</span>
  </p>
  <div class="track" aria-hidden="true">
    <span class="fill" style:width={pct(candidate)}></span>
    <span class="cur" style:left={pct(current)}></span>
    {#if target !== null}<span class="tgt" style:left={pct(target)}></span>{/if}
  </div>
</div>

<style>
  .bullet {
    --c: var(--primary);
    font-size: var(--fs-secondary);
  }
  .bullet.met {
    --c: var(--good);
  }
  .bullet.worse {
    --c: var(--red);
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    margin: 0;
    color: var(--text-2);
  }
  .lab {
    flex: 1 1 8em;
    min-width: 0;
    overflow-wrap: anywhere;
    font-size: var(--fs-body);
    color: var(--text);
  }
  .nums {
    font-variant-numeric: tabular-nums;
  }
  .want {
    color: var(--text-muted);
  }
  .mark {
    display: inline-flex;
    align-items: center;
    min-width: 16px;
    color: var(--c);
  }
  .track {
    position: relative;
    height: 8px;
    margin-top: 4px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
  }
  .fill {
    position: absolute;
    inset: 1px auto 1px 0;
    background: color-mix(in srgb, var(--c) 70%, transparent);
    border-radius: 1px;
  }
  .cur,
  .tgt {
    position: absolute;
    top: -3px;
    bottom: -3px;
    width: 0;
  }
  .cur {
    border-left: 2px solid var(--text);
  }
  .tgt {
    border-left: 2px dashed var(--primary-strong);
  }
</style>
