<script lang="ts">
  // The local edits of the active build, each undoable: wanted items set over the PoB ones and
  // gems added by hand. Short labels; the detail is in the tooltip.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import type { BuildEdits } from "./types";
  import IconAction from "./ui/IconAction.svelte";

  let { clickThrough }: { clickThrough: boolean } = $props();
  let edits = $state<BuildEdits>({ targets: [], gems: [] });

  $effect(() => {
    invoke<BuildEdits>("get_build_edits").then((e) => (edits = e)).catch(() => {});
    const un = listen<BuildEdits>("build-targets-changed", (e) => (edits = e.payload));
    return () => void un.then((f) => f());
  });
</script>

{#if edits.targets.length || edits.gems.length}
  <ul class="edits" aria-label={t("edits.title")}>
    {#each edits.targets as e (e.slot)}
      <li title={t("edits.targetTip", { slot: slotName(e.slot), name: e.name })}>
        <span>{slotName(e.slot)}: {e.name}</span>
        <IconAction icon="undo" size={14} disabled={clickThrough} label={t("edits.restore")} onclick={() => invoke("restore_build_target", { slot: e.slot })} />
      </li>
    {/each}
    {#each edits.gems as g (g.name)}
      <li title={t("edits.gemTip", { name: g.name })}>
        <span>+ {g.name}</span>
        <IconAction icon="close" size={14} tone="danger" disabled={clickThrough} label={t("edits.remove")} onclick={() => invoke("remove_local_gem", { name: g.name })} />
      </li>
    {/each}
  </ul>
{/if}

<style>
  .edits {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: var(--space-2) 0;
    padding: 0;
    list-style: none;
  }
  li {
    --ui-action: 20px;
    display: inline-flex;
    gap: 4px;
    align-items: center;
    min-height: 22px;
    padding: 0 2px 0 var(--ui-pad-x);
    font-size: var(--ui-detail-fs);
    color: var(--text-2);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius-pill);
  }
</style>
