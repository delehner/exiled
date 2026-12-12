<script lang="ts">
  import type { Snippet } from "svelte";
  import Hint from "../Hint.svelte";
  import { t } from "../i18n/index.svelte";

  // A section header: the title (h2 or h3, `id` for aria-labelledby and in-page links), an
  // optional (i) with `tip` or a custom `info` snippet (an InfoTip), and icon actions on the right.
  // It wears the site's section look: Cinzel gold title over a gold rule that starts at a diamond.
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
  <svelte:element this={level === 2 ? "h2" : "h3"} {id} {tabindex}>{title}</svelte:element>
  {#if info}{@render info()}{:else if tip}<Hint {tip} name={t("common.moreInfo")} />{/if}
  {#if actions}<span class="acts">{@render actions()}</span>{/if}
</div>

<style>
  .section-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--ui-gap);
    margin: var(--space-3) 0 var(--space-2);
    padding-bottom: var(--ui-rule-pad);
    /* The site's section divider: a gold rule with a diamond (--ui-rule in theme.css). */
    background: var(--ui-rule);
  }
  .section-head > :global(h2),
  .section-head > :global(h3) {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 0;
    background: none;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
  }
</style>
