<script lang="ts">
  import Chip from "./ui/Chip.svelte";
  import InfoTip from "./InfoTip.svelte";
  import { t } from "./i18n/index.svelte";
  import { effectMessage } from "./craftEffects";
  import type { ItemEffect } from "./domain";
  // The effects of the item's runes, soul cores and implicits as chips on the base: they are
  // fixed on the item, so crafting keeps them and no currency removes them. `onremove` (the
  // custom item builder) adds a remove button to each chip.
  let { effects, onremove }: { effects: ItemEffect[]; onremove?: (i: number) => void } = $props();
</script>

{#if effects.length}
  <div class="effects" role="group" aria-label={t("craft.effect.label")}>
    {#each effects as e, i}
      {@const m = effectMessage(e)}
      <Chip tone="info" glyph="◈" caps={false}>
        {t(m.key, m.values)}
        {#if onremove}<button class="x" onclick={() => onremove(i)} aria-label={t("craft.effect.remove", { effect: t(m.key, m.values) })}>×</button>{/if}
      </Chip>
    {/each}
    <InfoTip label={t("craft.effect.label")}><p>{t("craft.effect.note")}</p></InfoTip>
  </div>
{/if}

<style>
  .effects {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    margin: 2px 0 6px;
  }
  .x {
    margin-left: 4px;
    padding: 0 4px;
    border: 0;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
</style>
