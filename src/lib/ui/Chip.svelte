<script lang="ts" module>
  export type ChipTone = "neutral" | "info" | "warn" | "error" | "ok" | "magic";
</script>

<script lang="ts">
  import type { Snippet } from "svelte";

  // The one chip style: a state, a tag, a warning. Colour is always paired with a glyph or the
  // text itself (`glyph` is decorative; put the meaning in the text or in `label`). `dashed`
  // marks "not yet". Tones: info, warn, error, ok, plus neutral and magic (a support gem).
  let {
    tone = "neutral",
    glyph = "",
    dashed = false,
    label,
    children,
  }: { tone?: ChipTone; glyph?: string; dashed?: boolean; label?: string; children: Snippet } = $props();
</script>

<span class="chip {tone}" class:dashed>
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
    min-height: 22px;
    padding: 1px var(--ui-pad-x) 1px 8px;
    border: 1px solid color-mix(in srgb, var(--c) 70%, transparent);
    border-radius: var(--ui-radius-pill);
    font-size: var(--ui-detail-fs);
    line-height: 1.3;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 9%, var(--surface));
    vertical-align: middle;
  }
  .chip.dashed {
    border-style: dashed;
    background: transparent;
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
  .g {
    flex: none;
    display: inline-grid;
    place-items: center;
    min-width: 14px;
    height: 14px;
    padding: 0 2px;
    font-size: 0.72rem;
    font-weight: 700;
    line-height: 1;
    color: var(--surface);
    background: var(--c);
    border-radius: var(--ui-radius-pill);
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
