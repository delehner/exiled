<script lang="ts">
  import type { Snippet } from "svelte";

  export type ChipTone = "neutral" | "good" | "caution" | "bad" | "info" | "magic";

  // A small pill: a state, a mod, a tag. Colour is always paired with a glyph or the text itself
  // (`glyph` is decorative; put the meaning in the text or in `label`). `dashed` marks "not yet".
  let {
    tone = "neutral",
    glyph = "",
    dashed = false,
    label,
    children,
  }: { tone?: ChipTone; glyph?: string; dashed?: boolean; label?: string; children: Snippet } = $props();
</script>

<span class="chip {tone}" class:dashed title={label}>
  {#if glyph}<span class="g" aria-hidden="true">{glyph}</span>{/if}
  <span class="t">{@render children()}</span>
  {#if label}<span class="sr">{label}</span>{/if}
</span>

<style>
  .chip {
    position: relative;
    --c: var(--text-2);
    display: inline-flex;
    align-items: baseline;
    gap: 5px;
    max-width: 100%;
    padding: 1px 10px;
    border: 1px solid var(--c);
    border-radius: 99px;
    font-size: var(--fs-xs);
    line-height: 1.4;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 9%, transparent);
  }
  .chip.dashed {
    border-style: dashed;
    background: transparent;
  }
  .good {
    --c: var(--success);
  }
  .caution {
    --c: var(--caution);
  }
  .bad {
    --c: var(--danger);
  }
  .info {
    --c: var(--info);
  }
  .magic {
    --c: var(--r-magic);
  }
  .g {
    flex: none;
  }
  .t {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
