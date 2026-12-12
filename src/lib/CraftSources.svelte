<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import { navigate } from "./nav.svelte";
  import CraftCustom from "./CraftCustom.svelte";
  import Hint from "./Hint.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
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
      .then(([b]) => (build = buildForActive(b, gear.info?.active)))
      .catch((e) => console.warn("could not read the build", e))
      .finally(() => (buildRead = true));
  });

  const SOURCES: { id: Source; icon: IconName; label: "craft.start.checked" | "craft.start.slot" | "craft.start.custom" }[] = [
    { id: "checked", icon: "price", label: "craft.start.checked" },
    { id: "slot", icon: "build", label: "craft.start.slot" },
    { id: "custom", icon: "edit", label: "craft.start.custom" },
  ];
</script>

<section class="start">
  <h3>{t("craft.start.title")}</h3>
  <div class="tabs" role="group" aria-label={t("craft.start.sources")}>
    {#each SOURCES as s (s.id)}
      <button class="text" aria-pressed={source === s.id} onclick={() => (picked = s.id)}><Icon name={s.icon} size={14} />{t(s.label)}</button>
    {/each}
  </div>

  {#if source === "checked"}
    {#if !item}
      <p class="note">{t("craft.start.checkedNoneShort")} <Hint tip={t("craft.start.checkedNone")} /></p>
    {:else if !craftable}
      <p class="note">{t("craft.start.notCraftableShort", { name: item.name ?? item.base_type })} <Hint tip={t("craft.start.checkedNotCraftable", { name: item.name ?? item.base_type })} /></p>
    {:else}
      <p class="chosen">{item.name ?? item.base_type}<span class="tag">{item.base_type}</span></p>
      <button class="primary" disabled={clickThrough} onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}>
        {t("craft.start.checkedGo")}
      </button>
    {/if}
  {:else if source === "slot"}
    {#if !buildRead}
      <p class="note">{t("common.loading")}</p>
    {:else if !build}
      <p class="note">{t("craft.start.slotNone")} <button class="link" onclick={() => navigate({ view: "build" })}>{t("craft.start.openBuild")}</button></p>
    {:else if !slots.length}
      <p class="note">{t("craft.start.slotEmpty")}</p>
    {:else}
      <ul class="slots" aria-label={t("craft.start.slot")}>
        {#each slots as eq (eq.slots[0])}
          <li>
            <button disabled={clickThrough} onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: eq.slots[0] } })}>
              <span>{slotName(eq.slots[0])}</span><span class="tag">{eq.name}</span>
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
    margin-top: 8px;
    font-size: var(--fs-sm);
  }
  h3 {
    margin: 0 0 6px;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 4px 0 8px;
  }
  .tabs button[aria-pressed="true"] {
    color: var(--accent);
    border-bottom: 2px solid var(--accent);
  }
  .note {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .chosen {
    margin: 0 0 6px;
    color: var(--r-rare);
  }
  .tag {
    margin-left: 6px;
    padding: 0 4px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .slots {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .slots li + li {
    margin-top: 2px;
  }
  .slots button {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
    text-align: left;
  }
</style>
