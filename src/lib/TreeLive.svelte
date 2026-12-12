<script lang="ts">
  import Hint from "./Hint.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import Chip from "./ui/Chip.svelte";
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
          <li>
            <Chip
              tone={change.allocate ? "ok" : "warn"}
              glyph={change.allocate ? "+" : "−"}
              label={change.allocate ? t("build.tree.added") : t("build.tree.removed")}>{change.name}</Chip
            >
          </li>
        {/each}
      </ul>
    {/if}
    {#if info.diverged}
      <p class="warn" role="status">{t("build.tree.diverged")}</p>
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
    margin: var(--space-2) 0;
    font-size: var(--fs-sm);
  }
  .summary {
    color: var(--heading-fg);
  }
  .recent {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: var(--ui-stack) 0 0;
    padding: 0;
    list-style: none;
  }
  .recent li {
    margin: 0;
  }
  .warn {
    margin: var(--space-2) 0 0;
    padding: 2px 6px;
    color: var(--warn);
    background: var(--warn-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--ui-radius);
  }
  p.muted {
    margin: var(--space-1) 0 0;
  }
</style>
