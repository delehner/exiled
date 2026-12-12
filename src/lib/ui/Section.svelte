<script lang="ts">
  import type { Snippet } from "svelte";
  import Hint from "../Hint.svelte";
  import { t } from "../i18n/index.svelte";

  // A section header: the title (h2 or h3, `id` for aria-labelledby and in-page links), an
  // optional (i) with `tip` or a custom `info` snippet (an InfoTip), and icon actions on the right.
  // v2 look (change overlay-ia-personagem-hub): an h3 is the `.x-cap` caption, an h2 the `.x-title`;
  // no gold rule.
  let {
    title,
    id,
    level = 3,
    tip,
    info,
    actions,
    tabindex,
  }: { title: string; id?: string; level?: 2 | 3; tip?: string; info?: Snippet; actions?: Snippet; tabindex?: number } = $props();
</script>

<div class="section-head">
  <svelte:element this={level === 2 ? "h2" : "h3"} class={level === 2 ? "x-title" : "x-cap"} {id} {tabindex}>{title}</svelte:element>
  {#if info}{@render info()}{:else if tip}<Hint {tip} name={t("common.moreInfo")} />{/if}
  {#if actions}<span class="acts">{@render actions()}</span>{/if}
</div>

<style>
  .section-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--ui-gap);
    margin: var(--gap-4) 0 var(--gap-2);
  }
  .section-head > :global(h2),
  .section-head > :global(h3) {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 0;
    background: none;
    border: 0;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
  }
</style>
