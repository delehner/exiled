<script lang="ts">
  // Tab Guia (change overlay-ia-personagem-hub; chunk C). Step 0 stub: the CURRENT GuidePanel,
  // with the pointer to Personagem while no character is active.
  import { t } from "../i18n/index.svelte";
  import GuidePanel from "../GuidePanel.svelte";
  import { gear } from "../gear.svelte";
  import { navigate } from "../nav.svelte";
</script>

{#if gear.info && !gear.info.active}
  <p class="need-char" role="status" data-testid="need-character">
    <button class="link" onclick={() => navigate({ view: "character" })}>{t("app.char.pointer")}</button>
  </p>
{/if}
<GuidePanel />

<style>
  .need-char {
    margin: 0 0 var(--gap-2);
    font-size: var(--fs-body);
    color: var(--caution);
  }
  .need-char .link {
    color: inherit;
  }
</style>
