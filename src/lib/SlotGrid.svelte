<script lang="ts">
  import type { Snippet } from "svelte";
  import GameIcon from "./GameIcon.svelte";
  import { slotName } from "./i18n/names";
  import { t } from "./i18n/index.svelte";

  export type Need = "high" | "mid" | "ok" | "unknown";
  export interface SlotCell {
    /** Canonical slot name (Path of Building), e.g. "Body Armour". */
    slot: string;
    item: string | null;
    icon: string | null;
    rarity: string | null;
    need: Need;
    /** Progress of a guided gear capture: the slot waited for, taken or skipped. */
    capture?: "pending" | "current" | "captured" | "skipped" | "empty";
    /** A short line under the slot name (capture state, "captured 3 days ago"); text, never colour alone. */
    note?: string;
  }

  // The equipment as a paper doll: one button per slot, with the item's icon, the slot name,
  // a price line from `price`, and a coloured bottom edge plus 1-3 arrows for how much the slot
  // needs an upgrade (colour is never alone: the arrows and the cell's text say it too).
  // During a guided gear capture the cells carry its progress (`capture`, `note`). Empty core slots are drawn dashed; other equipped slots (swaps, flasks, charms) follow.
  let {
    cells,
    selected = null,
    onselect,
    price,
    priceText,
  }: {
    cells: SlotCell[];
    selected?: string | null;
    onselect: (slot: string) => void;
    price?: Snippet<[SlotCell]>;
    /** The price as text, for the button's accessible name. */
    priceText?: (cell: SlotCell) => string;
  } = $props();

  const CORE: Record<string, string> = {
    "Weapon 1": "w1",
    Helmet: "hm",
    "Weapon 2": "w2",
    "Body Armour": "bd",
    Gloves: "gl",
    Amulet: "am",
    Boots: "bt",
    "Ring 1": "r1",
    Belt: "bl",
    "Ring 2": "r2",
  };
  const GLYPH: Record<string, string> = {
    "Weapon 1": "M7 3c9 3 9 15 0 18 M7 3v18 M7 12h13 M17 9l3 3-3 3",
    "Weapon 2": "M7 3c9 3 9 15 0 18 M7 3v18 M7 12h13 M17 9l3 3-3 3",
    Helmet: "M5 18V11a7 7 0 0114 0v7h-4v-4H9v4z",
    "Body Armour": "M8 4l-4 3 2 4 2-1v10h8V10l2 1 2-4-4-3-4 2z",
    Gloves: "M7 20v-9l-2-3 2-1 2 3V5h2v6V4h2v7V5h2v8l3-2 1 2-4 7z",
    Boots: "M8 4h6v9l5 3v4H6v-4h2z",
    Amulet: "M6 4c0 8 12 8 12 0 M12 12l4 4-4 5-4-5z",
    "Ring 1": "M12 9a6 6 0 100 12 6 6 0 000-12z M9 7l3-3 3 3-3 2z",
    "Ring 2": "M12 9a6 6 0 100 12 6 6 0 000-12z M9 7l3-3 3 3-3 2z",
    Belt: "M3 9h18v6H3z M10 8h4v8h-4z",
  };
  const OTHER = "M6 12h12 M12 6v12";
  const ARROWS: Record<Need, string> = { high: "▲▲▲", mid: "▲▲", ok: "▲", unknown: "" };

  const all = $derived<SlotCell[]>([
    ...Object.keys(CORE).map((slot) => cells.find((c) => c.slot === slot) ?? { slot, item: null, icon: null, rarity: null, need: "unknown" as Need }),
    ...cells.filter((c) => !(c.slot in CORE)),
  ]);
  const needText = (n: Need) => t(`slotGrid.need.${n}`);
</script>

<div class="doll" role="group" aria-label={t("slotGrid.label")}>
  {#each all as c (c.slot)}
    {@const empty = c.item === null}
    <button
      type="button"
      class="slot {empty ? 'none' : c.need}"
      class:sel={selected === c.slot}
      class:cur={c.capture === "current"}
      class:skip={c.capture === "skipped" || c.capture === "empty"}
      class:extra={!(c.slot in CORE)}
      style:grid-area={CORE[c.slot]}
      aria-pressed={selected === c.slot}
      aria-label={empty ? [`${slotName(c.slot)}: ${t("slotGrid.empty")}`, c.note].filter(Boolean).join(", ") : [`${slotName(c.slot)}: ${c.item}`, c.capture ? null : needText(c.need), c.note, priceText?.(c)].filter(Boolean).join(", ")}
      onclick={() => onselect(c.slot)}
    >
      <span class="ico {c.rarity ?? ''}">
        {#if c.icon}<GameIcon url={c.icon} alt="" size="100%">{#snippet fallback()}{@render glyph(c.slot)}{/snippet}</GameIcon>{:else}{@render glyph(c.slot)}{/if}
      </span>
      <span class="sn">{slotName(c.slot)}</span>
      {#if c.note}<span class="nt">{c.note}</span>{/if}
      {#if !empty}
        <span class="pr"
          >{#if c.need !== "unknown"}<span class="arrows" aria-hidden="true">{ARROWS[c.need]}</span>{/if}{#if price}{@render price(c)}{/if}</span
        >
      {/if}
    </button>
  {/each}
</div>

{#snippet glyph(slot: string)}
  <svg viewBox="0 0 24 24" width="62%" height="62%" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true" focusable="false"
    ><path d={GLYPH[slot] ?? OTHER} /></svg
  >
{/snippet}

<style>
  .doll {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-template-areas:
      "w1 hm w2"
      "w1 bd w2"
      "gl am bt"
      "r1 bl r2";
    gap: var(--space-2);
    width: 100%;
    max-width: 380px;
    margin: 0 auto;
  }
  .slot {
    --c: var(--line-strong);
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 2px;
    min-width: 0;
    min-height: 96px;
    padding: 8px 4px 6px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-bottom: 4px solid var(--c);
    border-radius: var(--radius);
    color: var(--text-2);
  }
  .slot.high {
    --c: var(--danger);
  }
  .slot.mid {
    --c: var(--warn);
  }
  .slot.ok {
    --c: var(--success);
  }
  .slot.none {
    border-bottom-color: var(--line);
    border-style: dashed;
    background: transparent;
    color: var(--text-muted);
  }
  .slot.cur {
    border-color: var(--focus);
    border-bottom-color: var(--focus);
    border-style: solid;
    background: var(--surface-active);
    color: var(--text);
  }
  .slot.skip {
    opacity: 0.6;
  }
  .slot.sel {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
    background: var(--surface-active);
  }
  .ico {
    --rc: var(--text-muted);
    display: grid;
    place-items: center;
    width: 100%;
    max-width: 52px;
    aspect-ratio: 1;
    color: var(--rc);
  }
  .ico.rare {
    --rc: var(--r-rare);
  }
  .ico.unique {
    --rc: var(--r-unique);
  }
  .ico.magic {
    --rc: var(--r-magic);
  }
  .sn {
    max-width: 100%;
    font-size: var(--fs-xs);
    line-height: 1.2;
    text-align: center;
    overflow-wrap: anywhere;
  }
  .nt {
    max-width: 100%;
    font-size: var(--fs-2xs);
    line-height: 1.2;
    text-align: center;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .pr {
    font-size: var(--fs-sm);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .arrows {
    margin-right: 4px;
    font-size: 0.6rem;
    letter-spacing: -1px;
    color: var(--c);
    vertical-align: 1px;
  }
</style>
