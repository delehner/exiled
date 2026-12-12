<script lang="ts">
  // "Suas mudanças na build" (change overlay-ia-personagem-hub): the local edits of the active
  // build, one line each with its own undo: wanted items set over the PoB ones and gems added by
  // hand. Taking one back hides it with "Desfazer"; the command (`restore_build_target`,
  // `remove_local_gem`, which cannot be set again without a new F2) runs when the toast closes.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import type { BuildEdits } from "./types";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { slotIcon } from "./character/slots";
  import { isPending, removeLater } from "./character/pending.svelte";

  let { clickThrough }: { clickThrough: boolean } = $props();
  let edits = $state<BuildEdits>({ targets: [], gems: [] });

  $effect(() => {
    invoke<BuildEdits>("get_build_edits").then((e) => (edits = e)).catch(() => {});
    const un = listen<BuildEdits>("build-targets-changed", (e) => (edits = e.payload));
    return () => void un.then((f) => f());
  });

  const targets = $derived(edits.targets.filter((e) => !isPending("target", e.slot)));
  const gems = $derived(edits.gems.filter((g) => !isPending("gem", g.name)));
</script>

{#if targets.length || gems.length}
  <section class="edits" aria-labelledby="edits-title">
    <h3 id="edits-title" class="x-cap">{t("char.edits")}</h3>
    <ul>
      {#each targets as e (e.slot)}
        <li title={t("edits.targetTip", { slot: slotName(e.slot), name: e.name })}>
          <LucideIcon name={slotIcon(e.slot)} size={20} />
          <span class="txt">{slotName(e.slot)}: {e.name}</span>
          <button
            type="button"
            class="act"
            disabled={clickThrough}
            aria-label={t("edits.restore")}
            title={t("edits.restore")}
            onclick={() => removeLater("target", e.slot, t("char.targetRestored", { slot: slotName(e.slot) }), "restore_build_target", { slot: e.slot }, "undo-2")}
            ><LucideIcon name="undo-2" size={20} /></button
          >
        </li>
      {/each}
      {#each gems as g (g.name)}
        <li title={t("edits.gemTip", { name: g.name })}>
          <LucideIcon name="gem" size={20} />
          <span class="txt">+ {g.name}</span>
          <button
            type="button"
            class="act"
            disabled={clickThrough}
            aria-label={t("edits.remove")}
            title={t("edits.remove")}
            onclick={() => removeLater("gem", g.name, t("char.itemRemoved", { name: g.name }), "remove_local_gem", { name: g.name })}
            ><LucideIcon name="trash-2" size={20} /></button
          >
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .edits {
    margin: var(--gap-3) 0;
  }
  /* The v2 caption: no gold rule under it (the global h3 draws one). */
  h3.x-cap {
    margin: 0 0 var(--gap-2);
    padding: 0;
    font-weight: 400;
    background: none;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: var(--tap);
    padding: 0 0 0 var(--gap-3);
    font-size: var(--fs-body);
    color: var(--primary-strong);
    border-bottom: 1px solid var(--line);
  }
  .txt {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--text);
  }
  .act {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
    box-shadow: none;
  }
  .act:hover:not(:disabled) {
    color: var(--primary-strong);
    border-color: var(--line-strong);
  }
</style>
