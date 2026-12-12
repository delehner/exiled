<script lang="ts">
  import type { Snippet } from "svelte";
  import GameIcon from "./GameIcon.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { slotIcon } from "./character/slots";
  import { slotName } from "./i18n/names";
  import { t } from "./i18n/index.svelte";
  import type { LucideName } from "./ui/lucide";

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
    /** A short line under the slot name (the captured item, "captured 3 days ago"); text, never colour alone. */
    note?: string;
  }

  // The equipment as a paper doll in the inventory's layout (change overlay-ia-personagem-hub,
  // mockup 03): one button per slot with the slot's Lucide icon (or the item's icon when given), its
  // price in a chip and a coloured bar along the bottom for how much the slot needs an upgrade. The
  // colour is never alone: the arrows and the button's accessible name say it too. Empty core slots
  // are dashed with "+". During a guided gear capture the cells carry its progress (`capture`,
  // `note`) and show the slot name. Other equipped slots (swaps, flasks, charms) follow the ten.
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
    "Ring 1": "r1",
    Amulet: "am",
    "Ring 2": "r2",
    Gloves: "gl",
    Belt: "bl",
    Boots: "bt",
  };
  const ARROWS: Record<Need, string> = { high: "▲▲▲", mid: "▲▲", ok: "▲", unknown: "" };

  const all = $derived<SlotCell[]>([
    ...Object.keys(CORE).map((slot) => cells.find((c) => c.slot === slot) ?? { slot, item: null, icon: null, rarity: null, need: "unknown" as Need }),
    ...cells.filter((c) => !(c.slot in CORE)),
  ]);
  const needText = (n: Need) => t(`slotGrid.need.${n}`);

  type Capture = NonNullable<SlotCell["capture"]>;
  // The capture state as a badge: a Lucide icon plus the word, so it never rests on colour alone.
  const CAPTURE: Record<Capture, { icon: LucideName; tone: string; key: "gear.state.pending" | "gear.state.current" | "gear.state.captured" | "gear.state.skipped" | "gear.state.empty" }> = {
    pending: { icon: "circle-dashed", tone: "", key: "gear.state.pending" },
    current: { icon: "circle-dot", tone: "gold", key: "gear.state.current" },
    captured: { icon: "check", tone: "good", key: "gear.state.captured" },
    skipped: { icon: "skip-forward", tone: "", key: "gear.state.skipped" },
    empty: { icon: "circle", tone: "", key: "gear.state.empty" },
  };
</script>

<div class="doll" role="group" aria-label={t("slotGrid.label")}>
  {#each all as c (c.slot)}
    {@const empty = c.item === null}
    <button
      type="button"
      class={["slot", empty && "empty", !empty && c.need, c.capture === "current" && "cur", (c.capture === "skipped" || c.capture === "empty") && "skip", !(c.slot in CORE) && "extra", c.capture && "cap"].filter(Boolean).join(" ")}
      class:selected={selected === c.slot}
      style:grid-area={CORE[c.slot] ?? "auto"}
      aria-pressed={selected === c.slot}
      aria-label={empty ? [`${slotName(c.slot)}: ${t("slotGrid.empty")}`, c.capture && t(CAPTURE[c.capture].key), c.note].filter(Boolean).join(", ") : [`${slotName(c.slot)}: ${c.item}`, c.capture ? t(CAPTURE[c.capture].key) : needText(c.need), c.note !== c.item ? c.note : null, priceText?.(c)].filter(Boolean).join(", ")}
      title={empty ? slotName(c.slot) : `${slotName(c.slot)}: ${c.item}`}
      onclick={() => onselect(c.slot)}
    >
      <span class="ico {c.rarity ?? ''}">
        {#if c.icon}<GameIcon url={c.icon} alt="" size="100%">{#snippet fallback()}<LucideIcon name={slotIcon(c.slot)} size={30} stroke={1.6} />{/snippet}</GameIcon>{:else}<LucideIcon name={slotIcon(c.slot)} size={30} stroke={1.6} />{/if}
      </span>
      {#if c.capture || !(c.slot in CORE)}<span class="sn">{slotName(c.slot)}</span>{/if}
      {#if c.capture}{@const st = CAPTURE[c.capture]}<span class="x-badge st {st.tone}" aria-hidden="true"><LucideIcon name={st.icon} size={14} stroke={2.4} /><span class="stt">{t(st.key)}</span></span>{/if}
      {#if c.note && c.capture}<span class="nt">{c.note}</span>{/if}
      {#if empty}
        {#if !c.capture}<span class="plus" aria-hidden="true"><LucideIcon name="plus" size={20} /></span>{/if}
      {:else if price || c.need !== "unknown"}
        <span class="pr"
          >{#if c.need !== "unknown"}<span class="arrows" aria-hidden="true">{ARROWS[c.need]}</span>{/if}{#if price}{@render price(c)}{/if}</span
        >
      {/if}
      <span class="bar" aria-hidden="true"></span>
    </button>
  {/each}
</div>

<style>
  .doll {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-template-areas:
      "w1 hm w2"
      "w1 bd w2"
      "r1 am r2"
      "gl bl bt";
    gap: var(--gap-2);
    width: 100%;
  }
  .slot {
    --c: transparent;
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: 0;
    min-height: 58px;
    padding: var(--gap-2) var(--gap-1) var(--gap-3);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    letter-spacing: 0;
    color: var(--text-2);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    box-shadow: none;
    overflow: hidden;
  }
  .slot:hover:not(:disabled) {
    border-color: var(--primary);
  }
  .slot.selected {
    border-color: var(--primary);
    box-shadow: 0 0 16px -6px var(--glow);
  }
  .slot.empty {
    color: var(--text-faint);
    background: transparent;
    border-style: dashed;
    flex-direction: row;
  }
  /* During a capture an empty cell stacks name and badge like the others. */
  .slot.empty.cap {
    flex-direction: column;
  }
  .slot.high {
    --c: var(--red);
  }
  .slot.mid {
    --c: var(--amber);
  }
  .slot.ok {
    --c: var(--good);
  }
  .slot.cur {
    color: var(--text);
    border-color: var(--focus);
    border-style: solid;
    background: var(--ui-surface-hot);
  }
  .slot.skip {
    opacity: 0.6;
  }
  .bar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 4px;
    background: var(--c);
  }
  .ico {
    --rc: var(--primary-strong);
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    color: var(--rc);
  }
  .empty .ico {
    --rc: var(--text-faint);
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
  .plus {
    display: grid;
    place-items: center;
  }
  .sn {
    max-width: 100%;
    font-size: var(--fs-secondary);
    line-height: 1.2;
    text-align: center;
    overflow-wrap: anywhere;
  }
  .st {
    max-width: 100%;
    padding: 0 8px;
  }
  .stt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nt {
    max-width: 100%;
    font-size: var(--fs-secondary);
    line-height: 1.2;
    text-align: center;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .pr {
    max-width: 100%;
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-label);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--primary-strong);
  }
  .arrows {
    margin-right: 4px;
    font-size: 0.6rem;
    letter-spacing: -1px;
    color: var(--c);
    vertical-align: 2px;
  }
</style>
