<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { confidenceCells, confidenceOf } from "./price/range";
  // How much to trust the price (change overlay-ia-personagem-hub, B.1): five segments, one per
  // two of the listings the median is based on (up to 10), and the level as a badge.
  let { count }: { count: number } = $props();

  const level = $derived(confidenceOf(count));
  const lit = $derived(confidenceCells(count));
  const word = $derived(t(`hub.confidence.${level}`));
  const n = $derived(Math.min(Math.max(count, 0), 10));
  const TONE = { high: "good", medium: "amber", low: "red" } as const;
</script>

<div class="conf" title={t("hub.confidence.explain")}>
  <span class="ico"><LucideIcon name="signal" size={18} /></span>
  <div
    class="meter {level}"
    role="meter"
    aria-label={t("hub.confidence")}
    aria-valuemin="0"
    aria-valuemax="10"
    aria-valuenow={n}
    aria-valuetext="{word}, {n}/10"
  >
    {#each Array(5) as _, i (i)}<span class:on={i < lit}></span>{/each}
  </div>
  <span class="x-badge {TONE[level]}">{word}</span>
</div>

<style>
  .conf {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
  }
  .ico {
    display: inline-flex;
    color: var(--text-muted);
  }
  .meter {
    --c: var(--good);
    flex: 1;
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 4px;
  }
  .meter.medium {
    --c: var(--amber);
  }
  .meter.low {
    --c: var(--red);
  }
  .meter span {
    height: 10px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
  }
  .meter span.on {
    background: var(--c);
    border-color: var(--c);
  }
</style>
