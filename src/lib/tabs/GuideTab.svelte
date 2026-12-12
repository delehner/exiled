<script lang="ts">
  // Tab Guia (change overlay-ia-personagem-hub; chunk C): Campanha (act rings, "Você está aqui",
  // the next zones, "Zona concluída") and Níveis da build (GuidePanel). Opens on Níveis da build
  // when the campaign is behind the player, or when the route names a build step. With no active
  // character, a pointer to Personagem; the campaign state still shows, nothing checkable.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "../i18n/index.svelte";
  import GuidePanel from "../GuidePanel.svelte";
  import Campaign from "../guide/Campaign.svelte";
  import { campaignOver } from "../guide/campaign";
  import type { GuideState } from "../activeGuide";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import { gear } from "../gear.svelte";
  import { nav, navigate } from "../nav.svelte";
  import { openPicker } from "../pickerState.svelte";

  let guideState = $state<GuideState | null>(null);
  /** The player's pick; null until they choose (then the default below applies). */
  let picked = $state<"campaign" | "levels" | null>(null);

  $effect(() => {
    invoke<GuideState>("get_active_guide")
      .then((s) => (guideState = s))
      .catch((e) => console.warn("could not read the active guide", e));
    // Also after a pick in the character picker (Rust sends that character's marks) and after
    // a tick in the in-game guide window.
    const unlisten = listen<GuideState>("active-guide", (e) => (guideState = e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  });

  /** No confirmed character (the neutral profile state): the build guide belongs to the active
   * profile, so Níveis da build shows only the way to choose one. The log's own confirmation
   * (`character_known`) gates only the campaign marks: the levels work without the log. */
  const noCharacter = $derived(gear.info !== null && !gear.info.active);
  const stepId = $derived(nav.route.view === "guide" ? nav.route.stepId : undefined);
  const view = $derived(picked ?? (stepId || campaignOver(guideState?.campaign) ? "levels" : "campaign"));
</script>

{#if gear.info && !gear.info.active}
  <!-- Neutral banner (C-guia-sem-personagem): a card with the person icon, not an ember chip. -->
  <div class="x-card need-char" role="status" data-testid="need-character">
    <LucideIcon name="user-round" size={24} />
    <span class="nt">{t("app.char.pointer")}</span>
    <button type="button" class="x-chip tap" onclick={() => navigate({ view: "character" })}><LucideIcon name="arrow-right" size={18} />{t("shell.tab.character")}</button>
  </div>
{/if}

<div class="x-seg" role="group" aria-label={t("shell.tab.guide")}>
  <button type="button" aria-pressed={view === "campaign"} onclick={() => (picked = "campaign")}>
    <LucideIcon name="map" size={18} />{t("guide.view.campaign")}
  </button>
  <button type="button" aria-pressed={view === "levels"} onclick={() => (picked = "levels")}>
    <LucideIcon name="trending-up" size={18} />{t("guide.view.levels")}
  </button>
</div>

{#if view === "campaign"}
  <Campaign guide={guideState} />
{:else if noCharacter}
  <!-- The build guide is per character: none without one, only the way to choose it. -->
  <p class="who" role="status" data-testid="levels-need-character">
    <button type="button" class="x-chip tap" onclick={openPicker}><LucideIcon name="user-round" size={18} />{t("app.char.which")}</button>
  </p>
{:else}
  <GuidePanel {stepId} />
{/if}

<style>
  .need-char {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
    margin: 0 0 var(--gap-3);
  }
  .need-char > :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .nt {
    flex: 1 1 12em;
    min-width: 0;
    font-size: var(--fs-body);
    color: var(--text);
  }
  .who {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .tap {
    min-height: var(--tap);
  }
</style>
