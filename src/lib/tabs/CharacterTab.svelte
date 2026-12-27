<script lang="ts">
  // Tab Personagem (change overlay-ia-personagem-hub; chunk A). With no active character only the
  // chooser shows ("Quem é você?", no sub-tabs, nothing of any profile). The strip's "Trocar" opens
  // the switcher here. Otherwise the sub-tabs: Resumo (next upgrade, the doll), Build (the code,
  // tree, skills, edits), Equip. (the doll with prices, compare, captured gear; "Craftar" is an
  // action) and Melhorias (the plan by gain per divine). A running gear capture shows in Equip.
  import { t, type MessageKey } from "../i18n/index.svelte";
  import BuildPanel from "../BuildPanel.svelte";
  import UpgradesPanel from "../UpgradesPanel.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import Chooser from "../character/Chooser.svelte";
  import Switcher from "../character/Switcher.svelte";
  import Summary from "../character/Summary.svelte";
  import { gear, refreshGear } from "../gear.svelte";
  import IconAction from "../ui/IconAction.svelte";
  import { picker } from "../pickerState.svelte";
  import { CHARACTER_TABS, characterTab, nav, navigate, type CharacterTab } from "../nav.svelte";
  import type { LogProgress } from "../types";

  let {
    clickThrough,
    progress,
    onopensettings,
  }: { clickThrough: boolean; progress: LogProgress | null; onopensettings: () => void } = $props();

  const LABELS: Record<CharacterTab, MessageKey> = {
    summary: "shell.sub.summary",
    build: "shell.sub.build",
    gear: "shell.sub.gear",
    upgrades: "shell.sub.upgrades",
  };

  const capturing = $derived(gear.info?.session != null);
  // A running capture belongs to Equip.: Resumo and Build show it there (a finished one lets Build
  // open, for "Importar árvore").
  const walking = $derived(!!gear.info?.session && !gear.info.session.done);
  const tab = $derived<CharacterTab>(walking && characterTab(nav.route) !== "upgrades" ? "gear" : characterTab(nav.route));
  const neutral = $derived(!!gear.info && !gear.info.active);
  const route = $derived(nav.route.view === "character" ? nav.route : null);
</script>

{#if !gear.info && gear.failed}
  <!-- The gear did not answer in time (bounded.ts): said, with a retry, never "Loading…" forever. -->
  <section class="x-card empty" role="alert" data-testid="character-failed">
    <p>{t(gear.failed === "timeout" ? "char.gearTimedOut" : "char.gearFailed")}</p>
    <IconAction icon="refresh-cw" label={t("common.retry")} onclick={() => void refreshGear()} data-testid="character-retry" />
  </section>
{:else if !gear.info}
  <p class="x-sec">{t("common.loading")}</p>
{:else if neutral}
  <Chooser {progress} />
{:else if picker.open}
  <Switcher {progress} />
{:else}
  <nav class="x-seg" aria-label={t("shell.sub.label")}>
    {#each CHARACTER_TABS as sub (sub)}
      <button
        type="button"
        aria-current={tab === sub ? "page" : undefined}
        data-testid="subtab-{sub}"
        onclick={() => navigate({ view: "character", tab: sub })}>{t(LABELS[sub])}</button
      >
    {/each}
  </nav>
  {#if tab === "upgrades"}
    {#key route}
      <UpgradesPanel slot={route?.slot} compare={route?.compare} onopenbuild={() => navigate({ view: "character", tab: "build" })} />
    {/key}
  {:else if tab === "summary"}
    <Summary />
  {:else if tab === "build"}
    <BuildPanel part="build" {clickThrough} {onopensettings} />
  {:else}
    {#if !capturing}
      <p class="actions">
        <button type="button" class="x-chip" data-testid="open-craft" onclick={() => navigate({ view: "craft" })}
          ><LucideIcon name="hammer" size={18} />{t("shell.craft")}</button
        >
      </p>
    {/if}
    {#key route?.slot}<BuildPanel part="gear" slot={route?.slot ?? null} {clickThrough} {onopensettings} />{/key}
  {/if}
{/if}

<style>
  .empty {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2);
  }
  .empty p {
    margin: 0;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    margin: 0 0 var(--gap-3);
  }
  .actions .x-chip {
    min-height: var(--tap);
  }
</style>
