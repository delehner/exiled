<script lang="ts">
  // Tab Personagem (change overlay-ia-personagem-hub; chunk A). Step 0 stub: the sub-tabs Resumo,
  // Build, Equip. and Melhorias over the CURRENT panels (BuildPanel for the first three, one
  // instance kept across them; UpgradesPanel for Melhorias). Craft is an action of Equip., not a
  // tab. With no active character only the chooser shows (BuildPanel's neutral state): never
  // another character's data.
  import { t, type MessageKey } from "../i18n/index.svelte";
  import BuildPanel from "../BuildPanel.svelte";
  import UpgradesPanel from "../UpgradesPanel.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import { gear } from "../gear.svelte";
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

  const tab = $derived(characterTab(nav.route));
  const neutral = $derived(!!gear.info && !gear.info.active);
  const route = $derived(nav.route.view === "character" ? nav.route : null);
</script>

{#if neutral}
  <BuildPanel {clickThrough} {onopensettings} {progress} />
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
  {:else}
    {#if tab === "gear"}
      <p class="actions">
        <button type="button" class="x-chip" data-testid="open-craft" onclick={() => navigate({ view: "craft" })}
          ><LucideIcon name="hammer" size={18} />{t("shell.craft")}</button
        >
      </p>
    {/if}
    <BuildPanel {clickThrough} {onopensettings} {progress} />
  {/if}
{/if}

<style>
  .actions {
    display: flex;
    justify-content: flex-end;
    margin: 0 0 var(--gap-3);
  }
</style>
