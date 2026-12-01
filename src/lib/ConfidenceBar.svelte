<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import InfoTip from "./InfoTip.svelte";
  // How much to trust the price: ten cells, one per listing the median is based on.
  let { count }: { count: number } = $props();

  const level = $derived(count >= 8 ? "high" : count >= 4 ? "medium" : "low");
  const word = $derived(t(`hub.confidence.${level}`));
</script>

<div class="conf">
  <span class="lbl" id="hub-confidence">{t("hub.confidence")}</span>
  <div class="meter" role="meter" aria-labelledby="hub-confidence" aria-valuemin="0" aria-valuemax="10" aria-valuenow={Math.min(count, 10)} aria-valuetext="{word}, {Math.min(count, 10)}/10">
    {#each Array(10) as _, i (i)}<span class:on={i < count}></span>{/each}
  </div>
  <span class="val {level}">{word}</span>
  <InfoTip label={t("hub.confidence.why")}><p>{t("hub.confidence.explain")}</p></InfoTip>
</div>

<style>
  .conf {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .meter {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 3px;
  }
  .meter span {
    height: 8px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
  }
  .meter span.on {
    background: var(--success);
    border-color: var(--success);
  }
  .val {
    min-width: 2.4em;
    font-weight: 700;
    color: var(--success);
  }
  .val.medium {
    color: var(--caution);
  }
  .val.low {
    color: var(--warn);
  }
</style>
