<script lang="ts">
  import type { FlowKind, FlowMethodKind } from "./domain";
  import GameIcon from "./GameIcon.svelte";
  import { short } from "./moneyStore.svelte";
  // The glyph of a flow step: what kind of currency it uses, or what the step is.
  // A currency, essence or omen node shows the game's icon when the plan names one and the
  // icon is available (`icon`, a CDN URL from poe2scout); otherwise the glyph.
  let {
    kind,
    method,
    icon = null,
    name = "",
  }: { kind: FlowKind; method: FlowMethodKind | null; icon?: string | null; name?: string } = $props();
  const glyph = $derived(method ?? kind);
  // A currency without its game icon shows its abbreviation, never a generic coin.
  const abbr = $derived.by(() => {
    const unit = short(name);
    if (unit !== name) return unit;
    const words = name.split(/\s+/).filter(Boolean);
    return words.length ? words.map((w) => w[0]).join("").slice(0, 3).toLowerCase() : "·";
  });
</script>

<GameIcon url={icon} alt={name} size="20px">{#snippet fallback()}{#if glyph === "currency"}<span class="abbr currency" title={name} aria-hidden="true">{abbr}</span>{:else}<svg class="icon {glyph}" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false">
  {#if glyph === "essence"}
    <path d="M8 1.8 C8 1.8 3.6 6.4 3.6 9.6 a4.4 4.4 0 0 0 8.8 0 C12.4 6.4 8 1.8 8 1.8 Z" />
  {:else if glyph === "omen"}
    <path d="M1.4 8 C3.2 4.6 5.4 3.4 8 3.4 s4.8 1.2 6.6 4.6 C12.8 11.4 10.6 12.6 8 12.6 S3.2 11.4 1.4 8 Z" />
    <circle cx="8" cy="8" r="1.9" />
  {:else if glyph === "bones"}
    <path d="M3.2 12.8 L12.8 3.2" />
    <circle cx="2.8" cy="10.6" r="1.5" />
    <circle cx="5.4" cy="13.2" r="1.5" />
    <circle cx="10.6" cy="2.8" r="1.5" />
    <circle cx="13.2" cy="5.4" r="1.5" />
  {:else if glyph === "decision" || glyph === "foresee"}
    <path d="M8 1.8 L14.2 8 L8 14.2 L1.8 8 Z" />
  {:else if glyph === "repeat" || glyph === "use_until"}
    <path d="M12.6 5.6 A5 5 0 1 0 13 9.4" />
    <path d="M12.8 2.4 V5.8 H9.4" />
  {:else if glyph === "other"}
    <circle cx="3.6" cy="8" r="1.1" />
    <circle cx="8" cy="8" r="1.1" />
    <circle cx="12.4" cy="8" r="1.1" />
  {:else if glyph === "restart"}
    <path d="M3.4 3.4 L12.6 12.6 M12.6 3.4 L3.4 12.6" />
  {:else}
    <path d="M3 8.6 L6.6 12 L13 4.4" />
  {/if}
</svg>{/if}{/snippet}</GameIcon>

<style>
  .icon {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .currency {
    color: var(--r-currency);
  }
  .abbr {
    font-family: var(--font-ui);
    font-size: var(--fs-xs);
    font-weight: 700;
    line-height: 1;
  }
  .essence {
    color: var(--r-magic);
  }
  .omen {
    color: var(--info);
  }
  .bones {
    color: var(--r-unique);
  }
  .restart {
    color: var(--danger);
  }
  .stop {
    color: var(--success);
  }
  .decision,
  .foresee,
  .repeat,
  .use_until {
    color: var(--r-rare);
  }
</style>
