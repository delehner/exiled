<script lang="ts">
  import type { Snippet } from "svelte";

  // One number to read at a glance: a small caption, the figure at display size, and a note.
  // `win` highlights it (cheaper side of a comparison, the total); `ribbon` names why, in words.
  let {
    label,
    note = "",
    ribbon = "",
    win = false,
    size = "lg",
    children,
  }: { label: string; note?: string; ribbon?: string; win?: boolean; size?: "md" | "lg"; children: Snippet } = $props();
</script>

<div class="big {size}" class:win>
  {#if ribbon}<span class="ribbon">{ribbon}</span>{/if}
  <span class="k">{label}</span>
  <span class="num">{@render children()}</span>
  {#if note}<span class="n">{note}</span>{/if}
</div>

<style>
  .big {
    position: relative;
    display: grid;
    gap: 4px;
    justify-items: center;
    min-width: 0;
    padding: var(--space-4) var(--space-2) var(--space-3);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
    color: var(--text-2);
  }
  .big.win {
    border-color: var(--success);
    background: color-mix(in srgb, var(--success) 10%, var(--surface));
    box-shadow: 0 0 22px -10px var(--success);
  }
  .k {
    font-family: var(--font-display);
    font-size: var(--fs-secondary);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    text-align: center;
    color: var(--heading-fg);
  }
  .num {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    font-family: var(--font-display);
    font-weight: 700;
    font-variant-numeric: lining-nums tabular-nums;
    line-height: 1.1;
    color: var(--text);
  }
  .lg .num {
    font-size: var(--fs-num);
  }
  .md .num {
    font-size: var(--fs-num-sm);
  }
  .win .num {
    color: var(--success);
  }
  .n {
    font-size: var(--fs-secondary);
    text-align: center;
    color: var(--text-muted);
  }
  .ribbon {
    position: absolute;
    top: -10px;
    padding: 2px 10px;
    border-radius: calc(var(--badge-h) / 2);
    background: var(--success);
    color: var(--btn-ink);
    font-size: var(--fs-secondary);
    font-weight: 700;
    white-space: nowrap;
  }
</style>
