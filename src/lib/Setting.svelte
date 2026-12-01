<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "./i18n/index.svelte";
  import InfoPanel from "./InfoPanel.svelte";
  import InfoTip from "./InfoTip.svelte";

  // One setting row: the control on the first line, its help one tap away behind (i).
  let { note, children }: { note: Snippet; children: Snippet } = $props();
  let open = $state(false);
  const id = `note-${Math.random().toString(36).slice(2, 9)}`;
</script>

<div class="setting">
  <div class="line">
    {@render children()}
    <InfoTip label={t("common.moreInfo")} bind:open panel={false} />
  </div>
  {#if open}<InfoPanel {id}>{@render note()}</InfoPanel>{/if}
</div>

<style>
  .setting {
    margin: 4px 0;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .line > :global(.row) {
    flex: 1;
    min-width: 0;
    margin: 0;
  }
</style>
