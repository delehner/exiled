<script lang="ts">
  // Currency unit picker of one view: money there is shown in this unit and budgets are
  // typed in it. The choice is remembered per view (settings.json); Settings has the
  // default. Changing it sends nothing to the game and starts no trade search.
  import { loadMoney, setUnit, short, unitNames, unitOf } from "./money.svelte";
  import type { UnitView } from "./types";

  let { view, disabled = false, label = "Unit" }: { view: UnitView; disabled?: boolean; label?: string } = $props();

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
  <select value={unitOf(view)} {disabled} onchange={(e) => setUnit(view, e.currentTarget.value)} aria-label="{label} ({view})">
    {#each names as name (name)}<option value={name}>{short(name) === name ? name : `${name} (${short(name)})`}</option>{/each}
  </select>
</label>

<style>
  .unit {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  select {
    font: inherit;
    font-size: var(--fs-xs);
    color: var(--text);
    background: var(--surface-active);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
</style>
