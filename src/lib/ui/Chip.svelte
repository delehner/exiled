<script lang="ts" module>
  export type ChipTone = "neutral" | "info" | "warn" | "error" | "ok" | "magic" | "good" | "amber" | "red" | "gold";
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import LucideIcon from "./LucideIcon.svelte";
  import { lucideOf, type AnyIcon, type LucideName } from "./lucide";

  // The one chip style: the v2 badge (`.x-badge` in theme.css, change overlay-ia-personagem-hub):
  // rounded, sentence case, a state or a tag. Colour is always paired with an icon or the text
  // itself (put the meaning in the text or in `label`). Tones: good (ok), amber (warn), red
  // (error), gold (info), magic (the rarity colour); neutral is the plain badge. `icon` is a Lucide icon; the old
  // text `glyph`s are drawn as their Lucide equivalent. `dashed` marks "not yet". `compact`
  // (dense rows): one line, the text ends in an ellipsis when the row runs out of room. `caps`
  // is kept for old callers and ignored: badges are always sentence case.
  let {
    tone = "neutral",
    icon,
    glyph = "",
    dashed = false,
    caps: _caps = true,
    compact = false,
    label,
    children,
  }: {
    tone?: ChipTone;
    icon?: AnyIcon;
    glyph?: string;
    dashed?: boolean;
    caps?: boolean;
    compact?: boolean;
    label?: string;
    children: Snippet;
  } = $props();

  const TONE: Record<ChipTone, string> = {
    neutral: "",
    ok: "good",
    good: "good",
    warn: "amber",
    amber: "amber",
    error: "red",
    red: "red",
    info: "gold",
    magic: "magic",
    gold: "gold",
  };
  const GLYPH: Record<string, LucideName> = {
    "!": "triangle-alert",
    "▲": "triangle-alert",
    "✓": "check",
    "+": "plus",
    "−": "minus",
    "=": "equal",
    "×": "x",
    "◈": "diamond",
    "◆": "diamond",
    "◌": "circle-dashed",
    "●": "circle",
    "★": "star",
    "⚒": "hammer",
    $: "coins",
  };
  const drawn = $derived(icon ? lucideOf(icon) : glyph ? GLYPH[glyph] : undefined);
</script>

<span class="x-badge chip {TONE[tone]}" class:dashed class:compact>
  {#if drawn}<LucideIcon name={drawn} size={16} />{:else if glyph}<span class="g" aria-hidden="true">{glyph}</span>{/if}
  <span class="t">{@render children()}</span>
  {#if label}<span class="sr">{label}</span>{/if}
</span>

<style>
  .chip {
    position: relative;
    max-width: 100%;
    font-family: var(--font-ui);
    line-height: 1.25;
    white-space: normal;
    vertical-align: middle;
  }
  .chip.magic {
    color: var(--r-magic);
    border-color: color-mix(in srgb, var(--r-magic) 60%, transparent);
    background: color-mix(in srgb, var(--r-magic) 12%, transparent);
  }
  .chip.dashed {
    border-style: dashed;
    background: transparent;
  }
  .chip.compact {
    min-width: 0;
    gap: 4px;
    padding: 0 8px;
  }
  .chip.compact .t {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow-wrap: normal;
  }
  .g {
    flex: none;
    font-weight: 700;
    line-height: 1;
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
