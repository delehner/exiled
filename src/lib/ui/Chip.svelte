<script lang="ts" module>
  export type ChipTone = "neutral" | "info" | "warn" | "error" | "ok" | "magic";
</script>

<script lang="ts">
  import type { Snippet } from "svelte";

  // The one chip style, the site's tag (exiled-site .tag / .tag-launch): a state, a tag, a
  // warning. Colour is always paired with a glyph or the text itself (`glyph` is decorative and
  // small; put the meaning in the text or in `label`). Neutral is the site's dashed stone tag;
  // the tones are its solid, tinted .tag-launch. `dashed` marks "not yet". `caps={false}` keeps
  // sentence case for chips that hold a sentence or a mod line rather than a label. `compact`
  // (dense rows such as the overlay's status line): tighter padding and tracking, one line, and
  // the text ends in an ellipsis when the row runs out of room.
  let {
    tone = "neutral",
    glyph = "",
    dashed = false,
    caps = true,
    compact = false,
    label,
    children,
  }: { tone?: ChipTone; glyph?: string; dashed?: boolean; caps?: boolean; compact?: boolean; label?: string; children: Snippet } = $props();
</script>

<span class="chip {tone}" class:dashed class:caps class:compact>
  {#if glyph}<span class="g" aria-hidden="true">{glyph}</span>{/if}
  <span class="t">{@render children()}</span>
  {#if label}<span class="sr">{label}</span>{/if}
</span>

<style>
  .chip {
    position: relative;
    --c: var(--text-2);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 100%;
    min-height: 20px;
    padding: 1px 7px;
    border: 1px solid color-mix(in srgb, var(--c) 75%, transparent);
    border-radius: var(--ui-radius-tag);
    font-size: var(--ui-detail-fs);
    line-height: 1.3;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 12%, transparent);
    vertical-align: middle;
  }
  .chip.caps {
    font-family: var(--ui-tag-font);
    font-weight: var(--ui-tag-weight);
    letter-spacing: var(--ui-tag-tracking);
    text-transform: var(--ui-tag-case);
  }
  .chip.compact {
    min-width: 0;
    min-height: 18px;
    padding: 0 5px;
    gap: 3px;
    letter-spacing: 0.03em;
  }
  .chip.compact .t {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow-wrap: normal;
  }
  .chip.neutral,
  .chip.dashed {
    border-style: dashed;
    background: transparent;
  }
  .chip.neutral {
    border-color: var(--line-strong);
  }
  .ok {
    --c: var(--success);
  }
  .warn {
    --c: var(--caution);
  }
  .error {
    --c: var(--danger);
  }
  .info {
    --c: var(--info);
  }
  .magic {
    --c: var(--r-magic);
  }
  /* A small, light mark in the tone's colour, no badge (the filled round badge made ▲ and ● heavy). */
  .g {
    flex: none;
    font-family: var(--font-ui);
    font-size: 0.72em;
    font-weight: 700;
    letter-spacing: 0;
    line-height: 1;
    color: var(--c);
    opacity: 0.85;
  }
  .t {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .sr {
    text-transform: none;
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
