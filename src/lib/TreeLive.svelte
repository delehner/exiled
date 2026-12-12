<script lang="ts">
  import Hint from "./Hint.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Row from "./ui/Row.svelte";
  import type { LiveTreeInfo } from "./types";

  // The passive tree of the build: what Path of Building exported plus the allocations and refunds the
  // game log shows (only with "Read game log" on). Nothing here acts in the game; "Re-import from PoB"
  // opens the import box, and a new import is the clean start.
  let { refreshKey, clickThrough, onreimport }: { refreshKey: string; clickThrough: boolean; onreimport: () => void } =
    $props();

  let info = $state<LiveTreeInfo | null>(null);

  $effect(() => {
    void refreshKey;
    invoke<LiveTreeInfo>("get_live_tree")
      .then((i) => (info = i))
      .catch((e: unknown) => console.warn("could not read the live tree", e));
  });

  $effect(() => {
    const stop = listen<LiveTreeInfo>("live-tree", (e) => (info = e.payload));
    return () => {
      void stop.then((off) => off());
    };
  });
</script>

{#if info?.has_tree}
  <section class="tree" aria-labelledby="tree-summary">
    <Row icon="tree">
      {#snippet title()}<span id="tree-summary" class="summary">{info?.changes ? t("build.tree.summary", { count: info.changes }) : t("build.tree.imported")}</span>{/snippet}
      {#snippet actions()}
        {#if info?.recent.length}<Hint tip={t("build.tree.recent")} />{/if}
        <IconAction icon="refresh" label={t("build.tree.reimport")} onclick={onreimport} disabled={clickThrough} />
      {/snippet}
    </Row>
    {#if info.recent.length > 0}
      <ul class="recent">
        {#each info.recent as change}
          <li class="x-badge {change.allocate ? 'good' : 'amber'}">
            <LucideIcon name={change.allocate ? "plus" : "minus"} size={16} /><span class="sr">{change.allocate ? t("build.tree.added") : t("build.tree.removed")}: </span>{change.name}
          </li>
        {/each}
      </ul>
    {/if}
    {#if info.diverged}
      <p class="warn" role="status"><LucideIcon name="triangle-alert" size={18} /><span>{t("build.tree.diverged")}</span></p>
    {/if}
    {#if info.dropped > 0}
      <p class="muted" role="status">{t("build.tree.dropped", { count: info.dropped })}</p>
    {/if}
    {#if info.pending > 0}
      <p class="muted" role="status">{t("build.tree.pending", { count: info.pending })}</p>
    {/if}
  </section>
{/if}

<style>
  .tree {
    margin: var(--gap-2) 0;
    font-size: var(--fs-body);
  }
  .summary {
    color: var(--heading-fg);
  }
  .recent {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-1);
    margin: var(--gap-2) 0 0;
    padding: 0;
    list-style: none;
  }
  .recent li {
    margin: 0;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .warn {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    margin: var(--gap-2) 0 0;
    padding: var(--gap-2) var(--gap-3);
    color: var(--amber);
    background: var(--amber-bg);
    border: 1px solid var(--amber);
    border-radius: var(--card-radius);
  }
  .warn :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  p.muted {
    margin: var(--gap-1) 0 0;
    font-size: var(--fs-secondary);
  }
</style>
