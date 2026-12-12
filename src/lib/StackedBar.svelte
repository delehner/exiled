<script lang="ts">
  import { shares } from "./stackedBar";
  import { t, type MessageKey } from "./i18n/index.svelte";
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

  const TONE_KEY: Record<BarTone, MessageKey> = {
    good: "bar.tone.good",
    caution: "bar.tone.caution",
    bad: "bar.tone.bad",
    info: "bar.tone.info",
    neutral: "bar.tone.neutral",
  };
  const labelOf = (p: BarPart) => `${p.label} (${t(TONE_KEY[p.tone])})`;
  const fractions = $derived(shares(parts));
  const alt = $derived.by(() => {
    const top = [...fractions]
      .sort((a, b) => b.fraction - a.fraction)
      .slice(0, 3)
      .map((f) => {
        const p = parts.find((x) => x.id === f.id);
        return `${p ? labelOf(p) : f.id} ${Math.round(f.fraction * 100)}%`;
      });
    return [total ? `${summary} (${total})` : summary, top.join(", ")].filter(Boolean).join(": ");
  });
</script>

<div class="stack" role="img" aria-label={alt} style:height="{height}px">
  {#each fractions as f (f.id)}
    {@const p = parts.find((x) => x.id === f.id)}
    {#if p}<span class="part {p.tone}" style:flex-grow={f.fraction * 1000} title={labelOf(p)}></span>{/if}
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
    background: repeating-linear-gradient(45deg, var(--c) 0 3px, var(--surface-sunken) 3px 5px);
  }
  .bad {
    --c: var(--danger);
    background: radial-gradient(circle at 50% 50%, var(--surface-sunken) 0 1px, transparent 1.5px) 0 0 / 4px 4px, var(--c);
  }
  .info {
    --c: var(--info);
    background: repeating-linear-gradient(90deg, var(--c) 0 2px, var(--surface-sunken) 2px 4px);
  }
  .neutral {
    --c: var(--line-strong);
  }
</style>
