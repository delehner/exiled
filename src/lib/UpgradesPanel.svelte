<script lang="ts">
  // Upgrade suggestions (issue #65): the ways to improve each slot ranked by gain per
  // divine, and the build-wide plan for a budget ("invest here first"), in the expected
  // and the conservative (p90 crafts) view.
  //
  // Policy (ADR 0006, docs/architecture.md, "Policy matrix"): everything comes from memory
  // (the build, the last "Price this build" result, the last checked item) and the
  // poe2scout rates. Nothing here starts a trade search or reads the clipboard; without a
  // build price the view sends the player to the Build view to click "Price this build".
  import { invoke } from "@tauri-apps/api/core";
  import type { InvestmentPlan, RiskView, UpgradeReport, UpgradeSuggestion } from "./domain";
  import { navigate, type ItemSource } from "./nav.svelte";
  import SlotCompare from "./SlotCompare.svelte";
  import VendorSearch from "./VendorSearch.svelte";
  import { fmtIn, money as units, short as shortUnit, unitOf } from "./money.svelte";
  import UnitSelect from "./UnitSelect.svelte";

  interface UpgradeContext {
    has_build: boolean;
    has_cost: boolean;
    slots: string[];
    checked: { name: string; slots: string[] } | null;
  }

  let {
    slot,
    compare,
    onopenbuild,
  }: { slot?: string; compare?: ItemSource; onopenbuild: () => void } = $props();

  let context = $state<UpgradeContext | null>(null);
  let report = $state<UpgradeReport | null>(null);
  let error = $state<string | null>(null);
  let loading = $state(false);
  let budgetText = $state("");
  let view = $state<RiskView>("expected");
  // svelte-ignore state_referenced_locally
  let slotFilter = $state(slot ?? "");

  const budget = $derived.by(() => {
    const t = budgetText.trim().replace(",", ".");
    if (!t) return null;
    const n = Number(t);
    return Number.isFinite(n) && n >= 0 ? n : NaN;
  });
  const plan = $derived<InvestmentPlan | null>(report ? (view === "expected" ? report.expected : report.conservative) : null);

  $effect(() => {
    invoke<UpgradeContext>("get_upgrade_context")
      .then((c) => {
        context = c;
        if (c.has_build) refresh();
      })
      .catch((e) => (error = String(e)));
  });

  async function refresh() {
    if (loading || Number.isNaN(budget)) return;
    loading = true;
    error = null;
    try {
      // The budget goes with its unit; the backend converts it once to divines (the
      // planner's unit) at the current poe2scout rates.
      report = await invoke<UpgradeReport>("suggest_upgrades", {
        budgetDivines: null,
        budget,
        budgetUnit: budget === null ? null : unitOf("upgrades"),
        slot: slotFilter || null,
      });
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function money(base: number | null | undefined, divine: number | null, unit: string): string {
    if (base === null || base === undefined) return "no price";
    if (units.rates) return fmtIn(base, unitOf("upgrades"), unit);
    if (divine && divine > 0) {
      const d = base / divine;
      return `${d >= 10 ? d.toFixed(0) : d.toFixed(2)} div`;
    }
    return `${base.toFixed(0)} ${unit}`;
  }

  function divinePrice(): number | null {
    return report?.expected?.divine_price ?? report?.conservative?.divine_price ?? null;
  }

  function unit(): string {
    return report?.expected?.base_unit ?? report?.conservative?.base_unit ?? "";
  }

  function sourceLabel(s: UpgradeSuggestion): string {
    switch (s.source.kind) {
      case "buy":
        return s.source.tier === "unique" ? "Buy the unique" : `Buy (${s.source.tier})`;
      case "craft":
        return `Craft: ${s.source.plan.method}`;
      case "checked":
        return "The checked item";
    }
  }

  function origin(s: UpgradeSuggestion): string {
    switch (s.source.kind) {
      case "buy":
        return s.source.price.origin === "poe2scout" ? "poe2scout" : "trade";
      case "craft":
        return "craft estimate";
      case "checked":
        return s.source.price ? (s.source.price.origin === "poe2scout" ? "poe2scout" : "trade") : "no price";
    }
  }

  /** Why: the stats that move most, as "life 0 → 61 (wants 68)". */
  function reason(s: UpgradeSuggestion): string {
    const moved = s.comparison.deltas
      .map((d) => ({ d, change: (d.candidate ?? 0) - (d.current ?? 0) }))
      .filter((x) => x.change !== 0)
      .sort((a, b) => Math.abs(b.change) - Math.abs(a.change))
      .slice(0, 3)
      .map(({ d }) => `${short(d.template)} ${fmt(d.current ?? 0)} → ${fmt(d.candidate ?? 0)}${d.target !== null ? ` (wants ${fmt(d.target)})` : ""}`);
    return moved.join(" · ") || "no stat change";
  }

  function short(template: string): string {
    return template.replace(/^\+?#%? (total )?(to )?/, "").replace(/maximum /, "");
  }

  function fmt(v: number): string {
    return Number.isInteger(v) ? String(v) : v.toFixed(1);
  }

  const SOLVER: Record<InvestmentPlan["solver"], string> = {
    unbounded: "no budget: the best option of every slot",
    exact_dp: "optimal for this budget",
    dp_tabu: "best found (resistance and attribute needs overlap)",
  };
</script>

<section class="upgrades" aria-labelledby="upgrades-title">
  <h2 id="upgrades-title">Upgrades</h2>

  {#if !context}
    <p class="muted">Loading…</p>
  {:else if !context.has_build}
    <p class="muted">Import a Path of Building build to see upgrades for it.</p>
    <div class="actions"><button onclick={onopenbuild}>Open Build</button></div>
  {:else}
    {#if context.checked && context.checked.slots.length && (compare?.kind === "last_checked" || !slot)}
      <SlotCompare slots={context.checked.slots} initial={slot} />
    {:else if compare?.kind === "last_checked"}
      <p class="muted">
        {context.checked ? `${context.checked.name} has no slot in this build.` : "Price-check an item first to compare it."}
      </p>
    {/if}

    {#if !context.has_cost}
      <p class="notice">
        No build price yet. Buy options need one: open the Build view and click <strong>Price this build</strong> (trade
        searches only on that click).
      </p>
      <div class="actions"><button onclick={onopenbuild}>Open Build</button></div>
    {/if}

    <form
      class="controls"
      onsubmit={(e) => {
        e.preventDefault();
        refresh();
      }}
    >
      <label>
        Budget
        <input type="text" inputmode="decimal" placeholder="no limit" bind:value={budgetText} size="6" aria-invalid={Number.isNaN(budget)} />
      </label>
      <UnitSelect view="upgrades" label="" />
      <label>
        Slot
        <select bind:value={slotFilter}>
          <option value="">All</option>
          {#each context.slots as s}<option value={s}>{s}</option>{/each}
        </select>
      </label>
      <button class="primary" type="submit" disabled={loading || Number.isNaN(budget)}>{loading ? "…" : "Update"}</button>
    </form>
    {#if Number.isNaN(budget)}<p class="error">The budget is a number of {shortUnit(unitOf("upgrades"))} (0 or more).</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if report}
      {#each report.notes as note}<p class="muted">{note}</p>{/each}

      {#if plan}
        <h3>Invest here first</h3>
        <div class="views" role="radiogroup" aria-label="Craft cost view">
          <button role="radio" aria-checked={view === "expected"} class:active={view === "expected"} onclick={() => (view = "expected")}
            >Expected</button
          >
          <button
            role="radio"
            aria-checked={view === "conservative"}
            class:active={view === "conservative"}
            onclick={() => (view = "conservative")}>Conservative (p90)</button
          >
        </div>
        <p class="summary">
          {money(plan.total_cost, plan.divine_price, plan.base_unit)}{#if plan.budget !== null}
            of {money(plan.budget, plan.divine_price, plan.base_unit)}{/if} · gain +{plan.total_gain.toFixed(2)}
          {#if plan.fit_chance !== null}· {Math.round(plan.fit_chance * 100)}% chance it fits the budget{/if}
        </p>
        <p class="muted">{SOLVER[plan.solver]}{view === "conservative" ? "; crafts counted at their p90 cost" : "; crafts counted at their mean cost"}.</p>
        {#if plan.steps.length === 0}
          <p class="muted">Nothing worth buying within this budget.</p>
        {:else}
          <ol class="steps">
            {#each plan.steps as step}
              {@const s = step.suggestion}
              <li>
                <div class="row">
                  <span class="slot">{s.comparison.slot}</span>
                  <span class="what">{sourceLabel(s)}</span>
                  <span class="cost">{money(s.cost, plan.divine_price, plan.base_unit)} <span class="origin">{origin(s)}</span></span>
                </div>
                <div class="row sub">
                  <span>+{step.marginal_gain.toFixed(2)}{#if s.gain_per_divine !== null} · {s.gain_per_divine.toFixed(2)}/div{/if}</span>
                  <span>total {money(step.cumulative_cost, plan.divine_price, plan.base_unit)}</span>
                </div>
                <details>
                  <summary>How</summary>
                  <ul class="guide">
                    {#each step.guide as line}<li>{line}</li>{/each}
                  </ul>
                  {#if s.source.kind === "craft"}
                    <button onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: s.comparison.slot } })}>Open plan</button>
                  {/if}
                </details>
              </li>
            {/each}
          </ol>
        {/if}
        {#if plan.unpriced.length}<p class="muted">Left out (no price): {plan.unpriced.join(", ")}.</p>{/if}
      {/if}

      <h3>By slot, ranked by gain per divine</h3>
      {#if report.suggestions.length === 0}
        <p class="muted">No suggestions{budget !== null ? " within this budget" : ""}.</p>
      {:else}
        <ul class="list">
          {#each report.suggestions as s}
            <li class:negative={s.comparison.score <= 0}>
              <div class="row">
                <span class="slot">{s.comparison.slot}</span>
                <span class="what">{sourceLabel(s)}</span>
                <span class="cost">{money(s.cost, divinePrice(), unit())} <span class="origin">{origin(s)}</span></span>
              </div>
              <div class="row sub">
                <span>{s.comparison.score >= 0 ? "+" : ""}{s.comparison.score.toFixed(2)}{#if s.gain_per_divine !== null} · {s.gain_per_divine.toFixed(2)}/div{/if}</span>
              </div>
              <p class="reason">{reason(s)}</p>
            </li>
          {/each}
        </ul>
      {/if}
      <p class="muted">Gain is a weighted stat score against what the build wants (estimate; never simulated damage). Craft costs are estimates from our data.</p>
    {/if}

    <VendorSearch />
  {/if}
</section>

<style>
  .upgrades {
    margin-bottom: 8px;
  }
  h2 {
    margin: 0 0 6px;
    font-size: var(--fs-md);
    color: var(--accent);
  }
  h3 {
    margin: 10px 0 4px;
    font-size: var(--fs-sm);
    color: var(--accent);
  }
  .muted {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .notice {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--accent-2);
  }
  .error {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--danger);
  }
  .actions,
  .views,
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 6px 0;
    font-size: var(--fs-sm);
  }
  input,
  select {
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    padding: 1px 4px;
  }
  input[aria-invalid="true"] {
    border-color: var(--danger);
  }
  button {
    padding: 2px 8px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text);
    background: var(--surface-active);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  button.primary,
  button.active {
    color: var(--accent);
    background: var(--chip-bg);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:focus-visible,
  input:focus-visible,
  select:focus-visible,
  summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .summary {
    margin: 4px 0;
    font-size: var(--fs-sm);
  }
  ol,
  ul {
    margin: 4px 0;
    padding-left: 16px;
    font-size: var(--fs-sm);
  }
  .list {
    list-style: none;
    padding: 0;
  }
  li {
    margin: 4px 0;
  }
  li.negative {
    opacity: 0.6;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: baseline;
  }
  .row.sub {
    font-size: var(--fs-xs);
    color: var(--text-2);
    justify-content: space-between;
  }
  .slot {
    color: var(--accent);
    min-width: 64px;
  }
  .what {
    flex: 1;
  }
  .cost {
    white-space: nowrap;
  }
  .origin {
    font-size: var(--fs-2xs);
    color: var(--text-muted);
  }
  .reason {
    margin: 1px 0 0;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
  }
  details {
    font-size: var(--fs-xs);
  }
  summary {
    cursor: pointer;
    color: var(--text-muted);
  }
  .guide {
    padding-left: 14px;
    color: var(--text-2);
  }
</style>
