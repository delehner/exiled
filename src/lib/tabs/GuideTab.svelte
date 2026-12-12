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

  const stepId = $derived(nav.route.view === "guide" ? nav.route.stepId : undefined);
  const view = $derived(picked ?? (stepId || campaignOver(guideState?.campaign) ? "levels" : "campaign"));
</script>

{#if gear.info && !gear.info.active}
  <p class="need-char" role="status" data-testid="need-character">
    <button class="link" onclick={() => navigate({ view: "character" })}>{t("app.char.pointer")}</button>
  </p>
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
{:else}
  <GuidePanel {stepId} />
{/if}

<style>
  .need-char {
    margin: 0 0 var(--gap-3);
    font-size: var(--fs-body);
    color: var(--caution);
  }
  .need-char .link {
    color: inherit;
    font-size: var(--fs-body);
  }
</style>
