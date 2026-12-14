<script lang="ts">
  // Tab Preço (change overlay-ia-personagem-hub, chunk B): the last F2 item (ItemHub), or before
  // the first one "Mouse no item + F2"; under either, "Recentes", whose rows reopen a stored
  // result without a new search (B.4). Local data only: the build from `get_build`, the slot
  // list from `item_slots` and the recent list from localStorage; no trade search, no clipboard read.
  import { t } from "../i18n/index.svelte";
  import Rich from "../i18n/Rich.svelte";
  import Hint from "../Hint.svelte";
  import ItemHub from "../ItemHub.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { buildForActive } from "../buildLink";
  import { gear } from "../gear.svelte";
  import { hub, recent, rememberCheck, reopen } from "../itemHubStore.svelte";
  import { recentOf, recentKey } from "../price/recent";
  import RecentList from "../price/RecentList.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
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

  // Each priced press goes to the top of "Recentes" (under the League setting it was priced in).
  $effect(() => {
    const c = check;
    if (c?.status === "priced") untrack(() => rememberCheck(c, settings.league ?? null));
  });
  /** The recent items of the league selected now. */
  const recents = $derived(recentOf(recent.items, settings.league ?? null));
  /** A reopened recent item, while it is of the league selected now. */
  const open = $derived(recent.open && recents.some((r) => r.key === recent.open?.key) ? recent.open : null);
  /** The row of the item on screen (the reopened one, else the last press). */
  const currentKey = $derived(open ? open.key : check?.status === "priced" ? recentKey(check) : null);
  function pick(key: string) {
    const item = recents.find((r) => r.key === key) ?? null;
    // The last press's own row goes back to it (its live result), never a stored copy.
    reopen(item && check?.status === "priced" && recentKey(check) === key ? null : item);
  }

  /** Every slot name of the active character's build (swaps included), or null without one. */
  let buildSlots = $state<string[] | null>(null);
  /** Slots the checked item's class fits. */
  let itemSlots = $state<string[]>([]);

  // Read each time the price tab mounts, so a build imported meanwhile counts.
  $effect(() => {
    const active = gear.info?.active;
    const league = gear.info?.league ?? null;
    let stale = false;
    invoke<BuildSummary | null>("get_build")
      .then((b) => {
        const own = buildForActive(b, active, league);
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

{#if open}
  {#key open.key}
    <ItemHub
      check={open.check}
      {settings}
      {clickThrough}
      compareSlots={[]}
      {onsettings}
      {onopensettings}
      askPrompt=""
      stored
    />
  {/key}
{:else if !check}
  <div class="x-card hot f2" data-testid="price-empty">
    <p class="keys" aria-hidden="true">
      <LucideIcon name="mouse-pointer-2" size={52} stroke={1.5} />
      <span class="plus">+</span>
      <kbd class="cap">{priceKey ?? "F2"}</kbd>
    </p>
    {#if !priceKey}
      <p class="lead">{t("app.price.hotkeyOff")}</p>
    {:else}
      <p class="lead">{t("price.empty", { key: priceKey })}</p>
      {#if !settings.copy_item}
        <p class="x-sec"><Rich text={t("app.price.copyFirst")}>{#snippet key()}<kbd>{priceKey}</kbd>{/snippet}</Rich></p>
      {/if}
    {/if}
  </div>
{:else if check.status === "not_an_item"}
  <p class="state">
    {#if settings.copy_item}{t("app.price.notAnItem.short")} <Hint tip={t("app.price.notAnItem")} />{:else}{t("app.price.notAnItemClipboard")}{/if}
  </p>
{:else if check.status === "unsupported_language"}
  <p class="state">{t("app.price.unsupportedLanguage.short")} <Hint tip={t("app.price.unsupportedLanguage")} /></p>
{:else if check.status === "unknown_language"}
  <p class="state">{t("app.price.unknownLanguage.short")} <Hint tip={t("app.price.unknownLanguage")} /></p>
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

<RecentList items={recents} current={currentKey} onpick={pick} />

<style>
  .f2 {
    display: grid;
    justify-items: center;
    gap: var(--gap-3);
    margin: 0 0 var(--gap-4);
    padding: var(--gap-5) var(--screen-pad);
    text-align: center;
  }
  .keys {
    display: flex;
    align-items: center;
    gap: var(--gap-4);
    margin: 0;
    color: var(--primary-strong);
  }
  .plus {
    font-size: var(--fs-num-sm);
    color: var(--text-muted);
  }
  .cap {
    min-width: 84px;
    padding: var(--gap-3) var(--gap-4);
    font-size: var(--fs-num-sm);
    border-radius: var(--card-radius);
  }
  .lead {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    color: var(--text);
  }
  .x-sec {
    margin: 0;
    font-size: var(--fs-body);
  }
  .state {
    margin: 0 0 var(--gap-4);
    text-align: center;
    font-size: var(--fs-body);
    color: var(--text-muted);
  }
</style>
