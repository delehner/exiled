<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "./i18n/index.svelte";
  import Hint from "./Hint.svelte";

  // One setting row: the control on the first line. Help that discloses what is read or sent
  // (`visible`) stays on screen below it as one short line, the control's `aria-describedby`
  // target (`id`); any other help floats behind (i) (tap, focus or hover), never as a paragraph.
  let {
    note,
    children,
    visible = false,
    short = "",
    id = `note-${Math.random().toString(36).slice(2, 9)}`,
  }: { note: Snippet; children: Snippet; visible?: boolean; short?: string; id?: string } = $props();
</script>

<div class="setting">
  <div class="line">
    {@render children()}
    {#if !visible}<Hint name={t("common.moreInfo")}>{@render note()}</Hint>{/if}
  </div>
  {#if visible && short}<p {id} class="note">{short} <Hint tip="" name={t("common.moreInfo")}>{@render note()}</Hint></p>{:else if visible}<p {id} class="note">{@render note()}</p>{/if}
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
