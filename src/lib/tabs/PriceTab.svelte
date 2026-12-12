<script lang="ts">
  // Tab Preço (change overlay-ia-personagem-hub; chunk B). Step 0 stub: the price view moved out
  // of App.svelte as it was (empty state, "not an item", the ItemHub of the last F2), with the
  // "compare to my slot" choices it needs. Local data only: the build from `get_build` and the
  // slot list from `item_slots`; no trade search, no clipboard read.
  import { t } from "../i18n/index.svelte";
  import Rich from "../i18n/Rich.svelte";
  import Hint from "../Hint.svelte";
  import ItemHub from "../ItemHub.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { buildForActive } from "../buildLink";
  import { gear } from "../gear.svelte";
  import { hub } from "../itemHubStore.svelte";
  import type { BuildSummary, CheckEvent, Settings } from "../types";

  let {
    check,
    settings,
    clickThrough,
    onsettings,
    onopensettings,
  }: {
    check: CheckEvent | null;
    settings: Settings;
    clickThrough: boolean;
    onsettings: (s: Settings) => void;
    onopensettings: () => void;
  } = $props();

  const priceKey = $derived(settings.hotkeys.price_check);

  /** Every slot name of the active character's build (swaps included), or null without one. */
  let buildSlots = $state<string[] | null>(null);
  /** Slots the checked item's class fits. */
  let itemSlots = $state<string[]>([]);

  // Read each time the price tab mounts, so a build imported meanwhile counts.
  $effect(() => {
    const active = gear.info?.active;
    let stale = false;
    invoke<BuildSummary | null>("get_build")
      .then((b) => {
        const own = buildForActive(b, active);
        if (!stale) buildSlots = own ? own.equipment.flatMap((eq) => eq.slots) : null;
      })
      .catch((e) => console.warn("could not read the build", e));
    return () => (stale = true);
  });

  const checkedClass = $derived(check && "item" in check ? check.item.item_class : null);
  $effect(() => {
    const itemClass = checkedClass;
    itemSlots = [];
    if (!itemClass) return;
    let stale = false;
    invoke<string[]>("item_slots", { itemClass })
      .then((slots) => {
        if (!stale) itemSlots = slots;
      })
      .catch((e) => console.warn("could not read the item's slots", e));
    return () => (stale = true);
  });

  /** "Compare to my slot" choices: the item's slots the build has (all of them when it
   * has none, e.g. no ring equipped); empty without a build. */
  const compareSlots = $derived.by(() => {
    if (!buildSlots || !itemSlots.length) return [];
    const have = buildSlots;
    const equipped = itemSlots.filter((s) => have.includes(s));
    return equipped.length ? equipped : itemSlots;
  });
</script>

{#if !check}
  {#if !priceKey}
    <p class="muted">{t("app.price.hotkeyOff")}</p>
  {:else if settings.copy_item}
    <p class="muted"><Rich text={t("app.price.hover")}>{#snippet key()}<kbd>{priceKey}</kbd>{/snippet}</Rich></p>
  {:else}
    <p class="muted"><Rich text={t("app.price.copyFirst")}>{#snippet key()}<kbd>{priceKey}</kbd>{/snippet}</Rich></p>
  {/if}
{:else if check.status === "not_an_item"}
  {#if settings.copy_item}
    <p class="muted">{t("app.price.notAnItem.short")} <Hint tip={t("app.price.notAnItem")} /></p>
  {:else}
    <p class="muted">{t("app.price.notAnItemClipboard")}</p>
  {/if}
{:else if check.status === "unsupported_language"}
  <p class="muted">{t("app.price.unsupportedLanguage.short")} <Hint tip={t("app.price.unsupportedLanguage")} /></p>
{:else if check.status === "unknown_language"}
  <p class="muted">{t("app.price.unknownLanguage.short")} <Hint tip={t("app.price.unknownLanguage")} /></p>
{:else}
  {#key hub.seq}
    <ItemHub
      {check}
      {settings}
      {clickThrough}
      {compareSlots}
      {onsettings}
      {onopensettings}
      askPrompt={t("app.askPrompt", { name: check.item.name ?? check.item.base_type })}
    />
  {/key}
{/if}
