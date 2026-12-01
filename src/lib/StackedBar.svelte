<script lang="ts">
  export type BarTone = "good" | "caution" | "bad" | "info" | "neutral";
  export interface BarPart {
    id: string;
    value: number;
    tone: BarTone;
    /** Shown on hover and read by screen readers, e.g. "Helmet: 45 ex". */
    label: string;
  }

  // One bar split in proportion to each part's value. Not decorative on its own: `summary` is
  // the text alternative, and each part carries its label as a tooltip.
  let { parts, summary, height = 12 }: { parts: BarPart[]; summary: string; height?: number } = $props();
</script>

<div class="stack" role="img" aria-label={summary} style:height="{height}px">
  {#each parts.filter((p) => p.value > 0) as p (p.id)}
    <span class="part {p.tone}" style:flex-grow={p.value} title={p.label}></span>
  {/each}
</div>

<style>
  .stack {
    display: flex;
    gap: 2px;
    width: 100%;
    background: var(--surface-sunken);
    border-radius: 3px;
  }
  .part {
    --c: var(--text-muted);
    flex-basis: 0;
    min-width: 3px;
    border-radius: 2px;
    background: var(--c);
  }
  .good {
    --c: var(--success);
  }
  .caution {
    --c: var(--warn);
  }
  .bad {
    --c: var(--danger);
  }
  .info {
    --c: var(--info);
  }
  .neutral {
    --c: var(--line-strong);
  }
</style>
