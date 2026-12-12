<script lang="ts">
  import { tick } from "svelte";
  import { t } from "./i18n/index.svelte";
  import CraftCompare from "./CraftCompare.svelte";
  import CraftCostChart from "./CraftCostChart.svelte";
  import CraftFlow from "./CraftFlow.svelte";
  import type { Snippet } from "svelte";
  import type { CraftPlanSummary, CraftTarget } from "./domain";
  // The interactive view of one plan: the diagram with its detail cards, the mods the plan
  // adds, and how the total cost spreads. The best policy has no fixed sequence: its diagram
  // is the route its simulated attempts take most often, with the branches at each step.
  let {
    plan,
    target,
    baseName,
    money,
    amount,
    pct,
  }: {
    plan: CraftPlanSummary;
    target: CraftTarget;
    baseName: string;
    money: (v: number | null | undefined) => string;
    /** An amount with its unit icon (CraftPanel). */
    amount: Snippet<[number | null | undefined]>;
    pct: (p: number | null | undefined) => string;
  } = $props();

  const flow = $derived(plan.flow ?? []);
  let selected = $state<number | null>(null);

  async function show(id: number) {
    selected = id;
    await tick();
    document.getElementById(`flow-detail-${id}`)?.scrollIntoView({ block: "nearest" });
  }
  // v2 (G.1): every step starts folded; a click opens its detail.
  $effect(() => {
    void flow;
    selected = null;
  });
</script>

<div class="view">
  {#if flow.length}
    <CraftFlow {plan} {target} {baseName} {money} {pct} bind:selected />
    <CraftCompare {plan} stats={target.stats} onselect={show} />
  {:else}
    <p class="note">{t("craft.flow.none")}</p>
  {/if}
  <CraftCostChart
    quantiles={plan.cost_quantiles ?? []}
    p10={plan.p10}
    p50={plan.p50}
    p90={plan.p90}
    mean={plan.expected_cost}
    {money}
    {amount}
  />
</div>

<style>
  .view {
    display: grid;
    gap: var(--gap-3);
  }
  .note {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-muted);
  }
</style>
