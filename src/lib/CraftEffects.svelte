<script lang="ts">
  import Chip from "./ui/Chip.svelte";
  import InfoTip from "./InfoTip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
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
        {#if onremove}<button class="x" onclick={() => onremove(i)} aria-label={t("craft.effect.remove", { effect: t(m.key, m.values) })}><LucideIcon name="x" size={16} /></button>{/if}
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
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
  }
  .x {
    display: inline-grid;
    place-items: center;
    min-width: 24px;
    min-height: 24px;
    margin: 0 -6px 0 2px;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
</style>
