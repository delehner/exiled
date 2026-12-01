<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "./i18n/index.svelte";
  import InfoPanel from "./InfoPanel.svelte";
  import InfoTip from "./InfoTip.svelte";

  // One setting row: the control on the first line, its help below. Help that discloses what is
  // read or sent (`visible`) stays on screen next to the control, as the control's
  // `aria-describedby` target (`id`); any other help is one tap away behind (i).
  let {
    note,
    children,
    visible = false,
    id = `note-${Math.random().toString(36).slice(2, 9)}`,
  }: { note: Snippet; children: Snippet; visible?: boolean; id?: string } = $props();
  let open = $state(false);
</script>

<div class="setting">
  <div class="line">
    {@render children()}
    {#if !visible}<InfoTip label={t("common.moreInfo")} bind:open panel={false} controls={id} />{/if}
  </div>
  {#if visible}<p {id} class="note">{@render note()}</p>{:else if open}<InfoPanel {id}>{@render note()}</InfoPanel>{/if}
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
