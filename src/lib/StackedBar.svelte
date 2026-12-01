<script lang="ts">
  import { shares } from "./stackedBar";
  export type BarTone = "good" | "caution" | "bad" | "info" | "neutral";
  export interface BarPart {
    id: string;
    value: number;
    tone: BarTone;
    /** Shown on hover and read by screen readers, e.g. "Helmet: 45 ex". */
    label: string;
  }

  // One bar split in proportion to each part's value, always filling the whole width. The text
  // alternative is `summary`, the optional `total` and the largest shares by name.
  let { parts, summary, total = "", height = 12 }: { parts: BarPart[]; summary: string; total?: string; height?: number } = $props();

  const fractions = $derived(shares(parts));
  const alt = $derived.by(() => {
    const top = [...fractions]
      .sort((a, b) => b.fraction - a.fraction)
      .slice(0, 3)
      .map((f) => `${parts.find((p) => p.id === f.id)?.label ?? f.id} ${Math.round(f.fraction * 100)}%`);
    return [total ? `${summary} (${total})` : summary, top.join(", ")].filter(Boolean).join(": ");
  });
</script>

<div class="stack" role="img" aria-label={alt} style:height="{height}px">
  {#each fractions as f (f.id)}
    {@const p = parts.find((x) => x.id === f.id)}
    {#if p}<span class="part {p.tone}" style:flex-grow={f.fraction * 1000} title={p.label}></span>{/if}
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
