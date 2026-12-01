<script lang="ts">
  // The local edits of the active build, each undoable: wanted items set over the PoB ones and
  // gems added by hand. Short labels; the detail is in the tooltip.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import type { BuildEdits } from "./types";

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
        <button class="link" disabled={clickThrough} aria-label={t("edits.restore")} onclick={() => invoke("restore_build_target", { slot: e.slot })}>↺</button>
      </li>
    {/each}
    {#each edits.gems as g (g.name)}
      <li title={t("edits.gemTip", { name: g.name })}>
        <span>+ {g.name}</span>
        <button class="link" disabled={clickThrough} aria-label={t("edits.remove")} onclick={() => invoke("remove_local_gem", { name: g.name })}>×</button>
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
    display: inline-flex;
    gap: 4px;
    align-items: center;
    padding: 0 6px;
    font-size: var(--fs-xs);
    color: var(--text-2);
    background: var(--chip-bg);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
</style>
