<script lang="ts">
  import { t } from "./i18n/index.svelte";
  // Currency unit picker of one view: money there is shown in this unit and budgets are
  // typed in it. The choice is remembered per view (settings.json); Settings has the
  // default. Changing it sends nothing to the game and starts no trade search.
  import { iconOf, loadMoney, money, setUnit, short, unitNames, unitOf } from "./moneyStore.svelte";
  import GameIcon from "./GameIcon.svelte";
  import type { UnitView } from "./types";

  let { view, disabled = false, label }: { view: UnitView; disabled?: boolean; label?: string } = $props();

  $effect(() => {
    loadMoney();
  });

  const names = $derived.by(() => {
    const list = unitNames();
    const current = unitOf(view);
    return list.includes(current) ? list : [current, ...list];
  });
</script>

<label class="unit">
  {label}
  <select value={unitOf(view)} {disabled} onchange={(e) => setUnit(view, e.currentTarget.value)} aria-label={t("unit.label", { label: label ?? t("unit.default") })}>
    {#each names as name (name)}<option value={name}>{short(name) === name ? name : `${name} (${short(name)})`}</option>{/each}
  </select>
  <GameIcon url={iconOf(unitOf(view))} alt="" size="20px" />
  {#if money.unitError}<span class="error" role="alert">{money.unitError}</span>{/if}
</label>

<style>
  .unit {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: var(--fs-body);
    color: var(--text-muted);
  }
  .unit select {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
</style>
