<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import { navigate } from "./nav.svelte";
  import CraftCustom from "./CraftCustom.svelte";
  import Hint from "./Hint.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { LucideName } from "./ui/lucide";
  import { slotIcon } from "./character/slots";
  import type { BuildSummary, Item } from "./types";
  import { buildForActive } from "./buildLink";
  import { gear, refreshGear } from "./gear.svelte";
  // The start screen of the Craft tab: what to craft. The last price-checked item (the default
  // when one was just checked), a slot of the imported build, or a custom item built by hand.
  // Choosing only navigates: the plan runs in the Craft view, on its own.
  let { item, clickThrough }: { item: Item | null; clickThrough: boolean } = $props();

  type Source = "checked" | "slot" | "custom";
  /** The source the player picked; until then, the last checked item when there is one. */
  let picked = $state<Source | null>(null);
  const source = $derived<Source>(picked ?? (item ? "checked" : "custom"));
  let build = $state<BuildSummary | null>(null);
  let buildRead = $state(false);

  const craftable = $derived(!!item && item.rarity !== "unique" && ["normal", "magic", "rare"].includes(item.rarity));
  const slots = $derived((build?.equipment ?? []).filter((e) => e.item?.rarity !== "unique"));

  onMount(() => {
    // Only the active profile's build (change character-profiles).
    Promise.all([invoke<BuildSummary | null>("get_build"), gear.info ? null : refreshGear()])
      .then(([b]) => (build = buildForActive(b, gear.info?.active, gear.info?.league ?? null)))
      .catch((e) => console.warn("could not read the build", e))
      .finally(() => (buildRead = true));
  });

  // v2 (change overlay-ia-personagem-hub, G.1): the three sources as tiles, like the
  // character chooser; history = the last checked item, a slot icon = the build, pencil = custom.
  const SOURCES: { id: Source; icon: LucideName; label: "craft.start.checked" | "craft.start.slot" | "craft.start.custom" }[] = [
    { id: "checked", icon: "history", label: "craft.start.checked" },
    { id: "slot", icon: "shirt", label: "craft.start.slot" },
    { id: "custom", icon: "pencil", label: "craft.start.custom" },
  ];
</script>

<section class="start">
  <h2 class="x-title">{t("craft.start.title")}</h2>
  <div class="sources" role="group" aria-label={t("craft.start.sources")}>
    {#each SOURCES as s (s.id)}
      <button type="button" class="x-tile src" aria-pressed={source === s.id} onclick={() => (picked = s.id)}
        ><LucideIcon name={s.icon} size={26} stroke={1.75} /><span class="tn">{t(s.label)}</span></button
      >
    {/each}
  </div>

  {#if source === "checked"}
    {#if !item}
      <p class="x-sec note">{t("craft.start.checkedNoneShort")} <Hint tip={t("craft.start.checkedNone")} /></p>
    {:else if !craftable}
      <p class="x-sec note">{t("craft.start.notCraftableShort", { name: item.name ?? item.base_type })} <Hint tip={t("craft.start.checkedNotCraftable", { name: item.name ?? item.base_type })} /></p>
    {:else}
      <div class="x-card chosen">
        <span class="name">{item.name ?? item.base_type}</span>
        <span class="x-badge">{item.base_type}</span>
      </div>
      <button class="x-btn" disabled={clickThrough} onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}>
        <LucideIcon name="hammer" size={20} />{t("craft.start.checkedGo")}
      </button>
    {/if}
  {:else if source === "slot"}
    {#if !buildRead}
      <p class="x-sec note">{t("common.loading")}</p>
    {:else if !build}
      <p class="x-sec note">{t("craft.start.slotNone")}</p>
      <button class="x-chip" onclick={() => navigate({ view: "build" })}><LucideIcon name="arrow-right" size={18} />{t("craft.start.openBuild")}</button>
    {:else if !slots.length}
      <p class="x-sec note">{t("craft.start.slotEmpty")}</p>
    {:else}
      <ul class="slots" aria-label={t("craft.start.slot")}>
        {#each slots as eq (eq.slots[0])}
          <li>
            <button type="button" class="x-tile slot" disabled={clickThrough} onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: eq.slots[0] } })}>
              <LucideIcon name={slotIcon(eq.slots[0])} size={24} stroke={1.75} />
              <span class="tn">{slotName(eq.slots[0])}</span>
              <span class="x-sec item">{eq.name}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {:else}
    <CraftCustom {clickThrough} onplan={() => navigate({ view: "craft", target: { kind: "custom" } })} />
  {/if}
</section>

<style>
  .start {
    margin-top: var(--gap-3);
    font-size: var(--fs-body);
  }
  .sources {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap-3);
    margin: 0 0 var(--gap-4);
  }
  .src {
    min-height: 96px;
    padding: var(--gap-3) var(--gap-2);
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
    color: var(--text-2);
  }
  .src[aria-pressed="true"] {
    color: var(--primary-strong);
    border-color: var(--primary);
    background: var(--gold-bg);
    box-shadow: 0 0 22px -10px var(--glow);
  }
  .tn {
    max-width: 100%;
    font-size: var(--fs-body);
    line-height: 1.25;
    text-align: center;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .note {
    margin: 0 0 var(--gap-3);
    font-size: var(--fs-body);
  }
  .chosen {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
  }
  .name {
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    color: var(--r-rare);
  }
  .slots {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: var(--gap-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .slot {
    width: 100%;
    min-height: 104px;
    padding: var(--gap-3) var(--gap-2);
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
    color: var(--primary-strong);
  }
  .slot:hover:not(:disabled),
  .src:hover:not(:disabled) {
    border-color: var(--primary);
  }
  .item {
    max-width: 100%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
