<script lang="ts">
  import { formatNumber, t, type MessageKey } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { slotName } from "./i18n/names";
  import { textOf, textsOf } from "./i18n/text";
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
  import { fmtIn, money as units, moneyIn, short as shortUnit, unitOf } from "./money.svelte";
  import Money from "./Money.svelte";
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
    if (base === null || base === undefined) return t("upgrades.noPrice");
    if (units.rates) return fmtIn(base, unitOf("upgrades"), unit);
    if (divine && divine > 0) {
      const d = base / divine;
      const digits = d >= 10 ? 0 : 2;
      return `${formatNumber(d, { minimumFractionDigits: digits, maximumFractionDigits: digits })} div`;
    }
    return `${formatNumber(base, { maximumFractionDigits: 0 })} ${unit}`;
  }

  function divinePrice(): number | null {
    return report?.expected?.divine_price ?? report?.conservative?.divine_price ?? null;
  }

  function unit(): string {
    return report?.expected?.base_unit ?? report?.conservative?.base_unit ?? "";
  }

  /** " · 7.30/div" (leading space kept: Svelte trims it inside {#if}). */
  function perDivine(s: UpgradeSuggestion): string {
    return s.gain_per_divine !== null ? ` · ${formatNumber(s.gain_per_divine, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}/div` : "";
  }

  function sourceLabel(s: UpgradeSuggestion): string {
    switch (s.source.kind) {
      case "buy":
        return s.source.tier === "unique" ? t("upgrades.buyUnique") : t("upgrades.buy", { tier: tierName(s.source.tier) });
      case "craft":
        return t("upgrades.craft", { method: textOf(s.source.plan.method_text, s.source.plan.method) });
      case "checked":
        return t("upgrades.checked");
    }
  }

  function origin(s: UpgradeSuggestion): string {
    switch (s.source.kind) {
      case "buy":
        return s.source.price.origin === "poe2scout" ? "poe2scout" : "trade";
      case "craft":
        return t("upgrades.craftEstimate");
      case "checked":
        return s.source.price ? (s.source.price.origin === "poe2scout" ? "poe2scout" : "trade") : t("upgrades.noPrice");
    }
  }

  /** Why: the stats that move most, as "life 0 → 61 (wants 68)". */
  function reason(s: UpgradeSuggestion): string {
    const moved = s.comparison.deltas
      .map((d) => ({ d, change: (d.candidate ?? 0) - (d.current ?? 0) }))
      .filter((x) => x.change !== 0)
      .sort((a, b) => Math.abs(b.change) - Math.abs(a.change))
      .slice(0, 3)
      .map(
        ({ d }) =>
          `${short(d.template)} ${fmt(d.current ?? 0)} → ${fmt(d.candidate ?? 0)}${d.target !== null ? ` (${t("upgrades.wants", { value: fmt(d.target) })})` : ""}`,
      );
    return moved.join(" · ") || t("upgrades.noChange");
  }

  function short(template: string): string {
    return template.replace(/^\+?#%? (total )?(to )?/, "").replace(/maximum /, "");
  }

  function fmt(v: number): string {
    return formatNumber(v, { maximumFractionDigits: Number.isInteger(v) ? 0 : 1 });
  }

  const SOLVER: Record<InvestmentPlan["solver"], MessageKey> = {
    unbounded: "upgrades.solver.unbounded",
    exact_dp: "upgrades.solver.exact",
    dp_tabu: "upgrades.solver.tabu",
  };

  const TIERS: Record<string, MessageKey> = {
    budget: "cost.tier.budget",
    recommended: "cost.tier.recommended",
    ideal: "cost.tier.ideal",
  };
  const tierName = (tier: string) => (TIERS[tier] ? t(TIERS[tier]) : tier);
</script>

<section class="upgrades" aria-labelledby="upgrades-title">
  <h2 id="upgrades-title">{t("upgrades.title")}</h2>
  <p class="actions"><button onclick={() => navigate({ view: "filter" })}>{t("filter.open")}</button></p>

  {#if !context}
    <p class="muted">{t("common.loading")}</p>
  {:else if !context.has_build}
    <p class="muted">{t("upgrades.noBuild")}</p>
    <div class="actions"><button onclick={onopenbuild}>{t("upgrades.openBuild")}</button></div>
  {:else}
    {#if context.checked && context.checked.slots.length && (compare?.kind === "last_checked" || !slot)}
      <SlotCompare slots={context.checked.slots} initial={slot} />
    {:else if compare?.kind === "last_checked"}
      <p class="muted">
        {context.checked ? t("upgrades.noSlot", { name: context.checked.name }) : t("upgrades.checkFirst")}
      </p>
    {/if}

    {#if !context.has_cost}
      <p class="notice">
        <Rich text={t("upgrades.noCost")}>{#snippet button()}<strong>{t("cost.priceBuild")}</strong>{/snippet}</Rich>
      </p>
      <div class="actions"><button onclick={onopenbuild}>{t("upgrades.openBuild")}</button></div>
    {/if}

    <form
      class="controls"
      onsubmit={(e) => {
        e.preventDefault();
        refresh();
      }}
    >
      <label>
        {t("upgrades.budget")}
        <input type="text" inputmode="decimal" placeholder={t("upgrades.noLimit")} bind:value={budgetText} size="6" aria-invalid={Number.isNaN(budget)} />
      </label>
      <UnitSelect view="upgrades" label="" />
      <label>
        {t("cost.slot")}
        <select bind:value={slotFilter}>
          <option value="">{t("upgrades.all")}</option>
          {#each context.slots as s}<option value={s}>{slotName(s)}</option>{/each}
        </select>
      </label>
      <button class="primary" type="submit" disabled={loading || Number.isNaN(budget)}>{loading ? "…" : t("upgrades.update")}</button>
    </form>
    {#if Number.isNaN(budget)}<p class="error">{t("upgrades.budgetError", { unit: shortUnit(unitOf("upgrades")) })}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if report}
      {#each report.notes as note}<p class="muted">{note}</p>{/each}

      {#if plan}
        <h3>{t("upgrades.investFirst")}</h3>
        <div class="views" role="radiogroup" aria-label={t("upgrades.costView")}>
          <button role="radio" aria-checked={view === "expected"} class:active={view === "expected"} onclick={() => (view = "expected")}
            >{t("upgrades.expected")}</button
          >
          <button
            role="radio"
            aria-checked={view === "conservative"}
            class:active={view === "conservative"}
            onclick={() => (view = "conservative")}>{t("upgrades.conservative")}</button
          >
        </div>
        <p class="summary">
          {#if units.rates && plan.total_cost != null}<Money {...moneyIn(plan.total_cost, unitOf("upgrades"), plan.base_unit)} />{:else}{money(plan.total_cost, plan.divine_price, plan.base_unit)}{/if}{plan.budget !== null
            ? ` ${t("upgrades.ofBudget", { budget: money(plan.budget, plan.divine_price, plan.base_unit) })}`
            : ""} · {t("upgrades.gain", { gain: formatNumber(plan.total_gain, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) })}
          {#if plan.fit_chance !== null}· {t("upgrades.fitChance", { percent: Math.round(plan.fit_chance * 100) })}{/if}
        </p>
        <p class="muted">{t(view === "conservative" ? "upgrades.solverP90" : "upgrades.solverMean", { solver: t(SOLVER[plan.solver]) })}</p>
        {#if plan.steps.length === 0}
          <p class="muted">{t("upgrades.nothing")}</p>
        {:else}
          <ol class="steps">
            {#each plan.steps as step}
              {@const s = step.suggestion}
              <li>
                <div class="row">
                  <span class="slot">{slotName(s.comparison.slot)}</span>
                  <span class="what">{sourceLabel(s)}</span>
                  <span class="cost">{#if units.rates && s.cost != null}<Money {...moneyIn(s.cost, unitOf("upgrades"), plan.base_unit)} />{:else}{money(s.cost, plan.divine_price, plan.base_unit)}{/if} <span class="origin">{origin(s)}</span></span>
                </div>
                <div class="row sub">
                  <span>+{formatNumber(step.marginal_gain, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}{perDivine(s)}</span>
                  <span>{t("upgrades.total", { cost: money(step.cumulative_cost, plan.divine_price, plan.base_unit) })}</span>
                </div>
                <details>
                  <summary>{t("upgrades.how")}</summary>
                  <ul class="guide">
                    {#each textsOf(step.guide_texts, step.guide) as line}<li>{line}</li>{/each}
                  </ul>
                  {#if s.source.kind === "craft"}
                    <button onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: s.comparison.slot } })}>{t("upgrades.openPlan")}</button>
                  {/if}
                </details>
              </li>
            {/each}
          </ol>
        {/if}
        {#if plan.unpriced.length}<p class="muted">{t("upgrades.unpriced", { slots: plan.unpriced.map(slotName).join(", ") })}</p>{/if}
      {/if}

      <h3>{t("upgrades.bySlot")}</h3>
      {#if report.suggestions.length === 0}
        <p class="muted">{budget !== null ? t("upgrades.noneInBudget") : t("upgrades.none")}</p>
      {:else}
        <ul class="list">
          {#each report.suggestions as s}
            <li class:negative={s.comparison.score <= 0}>
              <div class="row">
                <span class="slot">{slotName(s.comparison.slot)}</span>
                <span class="what">{sourceLabel(s)}</span>
                <span class="cost">{#if units.rates && s.cost != null}<Money {...moneyIn(s.cost, unitOf("upgrades"), unit())} />{:else}{money(s.cost, divinePrice(), unit())}{/if} <span class="origin">{origin(s)}</span></span>
              </div>
              <div class="row sub">
                <span>{s.comparison.score >= 0 ? "+" : ""}{formatNumber(s.comparison.score, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}{perDivine(s)}</span>
              </div>
              <p class="reason">{reason(s)}</p>
            </li>
          {/each}
        </ul>
      {/if}
      <p class="muted">{t("upgrades.gainNote")}</p>
    {/if}

    <VendorSearch />
  {/if}
</section>

<style>
  .upgrades {
    margin-bottom: 8px;
  }
  .notice {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--accent-2);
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
    text-align: end;
  }
  .origin {
    display: inline-block;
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
  .guide {
    padding-left: 14px;
    color: var(--text-2);
  }
</style>
