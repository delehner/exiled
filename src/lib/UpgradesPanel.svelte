<script lang="ts">
  import LucideIcon from "./ui/LucideIcon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import { slotIcon } from "./character/slots";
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
  import { READ_TIMEOUT_MS, UPGRADES_TIMEOUT_MS, settleWithin } from "./bounded";
  import type { InvestmentPlan, RiskView, UpgradeReport, UpgradeSuggestion } from "./domain";
  import { navigate, type ItemSource } from "./nav.svelte";
  import SlotCompare from "./SlotCompare.svelte";
  import VendorSearch from "./VendorSearch.svelte";
  import { fmtIn, money as units, moneyIn, short as shortUnit, unitOf } from "./moneyStore.svelte";
  import Money from "./Money.svelte";
  import UnitSelect from "./UnitSelect.svelte";
  import type { LucideName } from "./ui/lucide";
  import InfoTip from "./InfoTip.svelte";
  import Hint from "./Hint.svelte";
  import StackedBar, { type BarPart } from "./StackedBar.svelte";
  import StatBullet from "./StatBullet.svelte";
  import NumberField from "./ui/NumberField.svelte";

  /** The largest budget the planner takes (upgrades.rs, crafting.rs refuse more). */
  const BUDGET_MAX = 10_000_000;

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
  /** The upgrades context did not answer in time ("timeout") or failed ("error"): the panel offers to try again. */
  let contextFailed = $state<"timeout" | "error" | null>(null);
  /** Bumped by "Try again" on the context. */
  let attempt = $state(0);
  let budget = $state<number | null>(null);
  let view = $state<RiskView>("expected");
  // svelte-ignore state_referenced_locally
  let slotFilter = $state(slot ?? "");

  const plan = $derived<InvestmentPlan | null>(report ? (view === "expected" ? report.expected : report.conservative) : null);

  // Every wait is bounded (bounded.ts): the context with READ_TIMEOUT_MS, the report with
  // UPGRADES_TIMEOUT_MS. Past either the panel says so and offers to try again.
  $effect(() => {
    void attempt;
    let stale = false;
    contextFailed = null;
    void settleWithin(invoke<UpgradeContext>("get_upgrade_context"), READ_TIMEOUT_MS).then((r) => {
      if (stale) return;
      if (!r.ok) {
        console.warn("could not read the upgrades context", r.reason, r.error);
        contextFailed = r.reason;
        return;
      }
      context = r.value;
      if (r.value.has_build) refresh();
    });
    return () => (stale = true);
  });

  async function refresh() {
    // One report at a time: a timed-out one frees the button (its late answer is dropped).
    if (loading) return;
    loading = true;
    error = null;
    // The budget goes with its unit; the backend converts it once to divines (the
    // planner's unit) at the current poe2scout rates.
    const r = await settleWithin(
      invoke<UpgradeReport>("suggest_upgrades", {
        budgetDivines: null,
        budget,
        budgetUnit: budget === null ? null : unitOf("upgrades"),
        slot: slotFilter || null,
      }),
      UPGRADES_TIMEOUT_MS,
    );
    loading = false;
    if (r.ok) report = r.value;
    else if (r.reason === "timeout") error = t("upgrades.timedOut");
    else error = String(r.error);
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
  const maxGain = $derived(Math.max(0.0001, ...(report?.suggestions ?? []).map((x) => Math.abs(x.comparison.score))));
  const maxEff = $derived(Math.max(0.0001, ...(report?.suggestions ?? []).map((x) => x.gain_per_divine ?? 0)));
  const shortSource = (s: UpgradeSuggestion) => (s.source.kind === "craft" ? t("craft.vs.craft") : sourceLabel(s));
  const sourceIcon = (s: UpgradeSuggestion): LucideName => (s.source.kind === "craft" ? "hammer" : s.source.kind === "buy" ? "shopping-cart" : "check");

  /** The stats a suggestion moves most, for the bullet bars. */
  function moved(s: UpgradeSuggestion) {
    return s.comparison.deltas
      .map((d) => ({ d, change: (d.candidate ?? 0) - (d.current ?? 0) }))
      .filter((x) => x.change !== 0)
      .sort((a, b) => Math.abs(b.change) - Math.abs(a.change))
      .slice(0, 3)
      .map((x) => x.d);
  }

  const gaugeParts = $derived.by<BarPart[]>(() => {
    const p = plan;
    if (!p) return [];
    const parts: BarPart[] = p.steps
      .filter((st) => st.suggestion.cost !== null && st.suggestion.cost > 0)
      .map((st, i) => ({
        id: `${i}-${st.suggestion.comparison.slot}`,
        value: st.suggestion.cost ?? 0,
        tone: st.suggestion.source.kind === "craft" ? "info" : "good",
        label: `${slotName(st.suggestion.comparison.slot)}: ${money(st.suggestion.cost, p.divine_price, p.base_unit)}`,
      }));
    if (p.budget !== null && p.budget > p.total_cost) {
      parts.push({ id: "left", value: p.budget - p.total_cost, tone: "neutral", label: t("upgrades.budgetLeft") });
    }
    return parts;
  });

  const tierName = (tier: string) => (TIERS[tier] ? t(TIERS[tier]) : tier);
  /** The plan's first craft: the primary button "Craftar o <slot>". */
  const firstCraft = $derived(plan?.steps.find((st) => st.suggestion.source.kind === "craft")?.suggestion.comparison.slot ?? null);
  let vendorOpen = $state(false);
</script>

<section class="upgrades" aria-labelledby="upgrades-title">
  <h2 id="upgrades-title" class="sr-only">{t("upgrades.title")}</h2>

  {#if contextFailed}
    <div class="x-card none" role="alert">
      <span>{t(contextFailed === "timeout" ? "upgrades.loadFailed" : "upgrades.loadError")}</span>
      <IconAction icon="refresh-cw" label={t("common.retry")} onclick={() => attempt++} data-testid="upgrades-retry" />
    </div>
  {:else if !context}
    <p class="x-sec">{t("common.loading")}</p>
  {:else if !context.has_build}
    <div class="x-card none">
      <span>{t("upgrades.noBuildShort")}</span>
      <button type="button" class="x-chip" onclick={onopenbuild}><LucideIcon name="file-text" size={18} />{t("upgrades.openBuild")}</button>
    </div>
  {:else}
    {#if context.checked && context.checked.slots.length && (compare?.kind === "last_checked" || !slot)}
      <SlotCompare slots={context.checked.slots} initial={slot} />
    {:else if compare?.kind === "last_checked"}
      <p class="x-sec">
        {context.checked ? t("upgrades.noSlot", { name: context.checked.name }) : t("upgrades.checkFirst")}
      </p>
    {/if}

    {#if !context.has_cost}
      <div class="x-card none">
        <span>{t("upgrades.noCostShort")} <Hint><p><Rich text={t("upgrades.noCost")}>{#snippet button()}<strong>{t("cost.priceBuild")}</strong>{/snippet}</Rich></p></Hint></span>
        <button type="button" class="x-chip" onclick={() => navigate({ view: "character", tab: "gear" })}><LucideIcon name="coins" size={18} />{t("cost.priceBuild")}</button>
      </div>
    {/if}

    <form
      class="controls"
      onsubmit={(e) => {
        e.preventDefault();
        refresh();
      }}
    >
      <label class="budget" title={t("upgrades.budget")}>
        <LucideIcon name="wallet" size={20} />
        <span class="sr-only">{t("upgrades.budget")}</span>
        <NumberField min={0} max={BUDGET_MAX} decimals={2} placeholder={t("upgrades.noLimit")} bind:value={budget} size={6} />
      </label>
      <UnitSelect view="upgrades" label="" />
      <label class="slotsel">
        <span class="sr-only">{t("cost.slot")}</span>
        <select bind:value={slotFilter} aria-label={t("cost.slot")}>
          <option value="">{t("upgrades.all")}</option>
          {#each context.slots as s}<option value={s}>{slotName(s)}</option>{/each}
        </select>
      </label>
      <button class="x-chip" type="submit" disabled={loading || Number.isNaN(budget)} aria-label={t("upgrades.update")} title={t("upgrades.update")}
        ><LucideIcon name="refresh-cw" size={18} />{loading ? "…" : ""}</button
      >
      {#if plan && plan.fit_chance !== null}
        <span class="x-badge fit {plan.fit_chance >= 0.75 ? 'good' : plan.fit_chance >= 0.5 ? 'amber' : 'red'}"
          ><LucideIcon name={plan.fit_chance >= 0.5 ? "check" : "triangle-alert"} size={16} />{t("char.fits", { percent: Math.round(plan.fit_chance * 100) })}</span
        >
      {/if}
    </form>
    {#if Number.isNaN(budget)}<p class="error">{t("upgrades.budgetError", { unit: shortUnit(unitOf("upgrades")) })}</p>{/if}
    {#if loading && !report}<p class="x-sec" role="status">{t("upgrades.planning")}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if report}
      {#each report.notes as note}<p class="x-sec">{note}</p>{/each}

      {#if plan}
        <div class="x-between views-row">
          <div class="x-seg views" role="group" aria-label={t("upgrades.costView")}>
            <button type="button" aria-pressed={view === "expected"} onclick={() => (view = "expected")}>{t("upgrades.expected")}</button>
            <button type="button" aria-pressed={view === "conservative"} onclick={() => (view = "conservative")}>{t("upgrades.conservative")}</button>
          </div>
          <InfoTip label={t("common.moreInfo")}>
            <p>{t(view === "conservative" ? "upgrades.solverP90" : "upgrades.solverMean", { solver: t(SOLVER[plan.solver]) })}</p>
            <p>{t("upgrades.gainNote")}</p>
          </InfoTip>
        </div>
        {#if plan.steps.length === 0}
          <p class="x-sec">{t("upgrades.nothing")}</p>
        {:else}
          <ol class="steps" aria-label={t("upgrades.investFirst")}>
            {#each plan.steps as step, i}
              {@const s = step.suggestion}
              <li class="x-card step" class:hot={i === 0}>
                <div class="x-row">
                  <span class="box" aria-hidden="true"><LucideIcon name={slotIcon(s.comparison.slot)} size={30} stroke={1.6} /></span>
                  <div class="what">
                    <p class="sn"><span class="sr-only">{i + 1}. </span>{slotName(s.comparison.slot)}</p>
                    {#if s.source.kind === "craft"}
                      <span class="x-badge" title={textOf(s.source.plan.method_text, s.source.plan.method)}><LucideIcon name="hammer" size={16} />{t("char.kind.craft")}</span>
                    {:else}
                      <span class="x-badge" title={sourceLabel(s)}><LucideIcon name="shopping-cart" size={16} />{t("char.kind.buy")}</span>
                    {/if}
                  </div>
                  <div class="nums">
                    <p class="gain x-good" title={t("char.gain")}>+{formatNumber(step.marginal_gain, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}</p>
                    <p class="cost" title={origin(s)}>{#if units.rates && s.cost != null}<Money {...moneyIn(s.cost, unitOf("upgrades"), plan.base_unit)} />{:else}{money(s.cost, plan.divine_price, plan.base_unit)}{/if}</p>
                  </div>
                </div>
                <!-- "Como": a chip that opens the steps, and the step's action as a chip (no text link). -->
                <details class="how">
                  <summary class="x-chip"><LucideIcon name="list-checks" size={18} />{t("upgrades.how")}<LucideIcon name="chevron-down" size={16} /></summary>
                  <ul class="guide">
                    {#each textsOf(step.guide_texts, step.guide) as line}<li>{line}</li>{/each}
                  </ul>
                  {#if s.source.kind === "craft"}
                    <button type="button" class="x-chip" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: s.comparison.slot } })}
                      ><LucideIcon name="hammer" size={18} />{t("upgrades.how.craft")}</button
                    >
                  {:else}
                    <button type="button" class="x-chip" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: s.comparison.slot } })}
                      ><LucideIcon name="shopping-cart" size={18} />{t("char.seeListings")}</button
                    >
                  {/if}
                </details>
              </li>
            {/each}
          </ol>
          {#if gaugeParts.length}
            <StackedBar parts={gaugeParts} summary={t("upgrades.gauge", { spent: money(plan.total_cost, plan.divine_price, plan.base_unit), budget: plan.budget !== null ? money(plan.budget, plan.divine_price, plan.base_unit) : t("upgrades.noLimit") })} total={money(plan.budget ?? plan.total_cost, plan.divine_price, plan.base_unit)} />
          {/if}
          <p class="x-between totals">
            <span>{plan.budget !== null ? t("char.spentOf", { spent: money(plan.total_cost, plan.divine_price, plan.base_unit), budget: money(plan.budget, plan.divine_price, plan.base_unit) }) : money(plan.total_cost, plan.divine_price, plan.base_unit)}</span>
            <span class="x-good">+{formatNumber(plan.total_gain, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}</span>
          </p>
        {/if}
        {#if plan.unpriced.length}<p class="x-sec">{t("upgrades.unpriced", { slots: plan.unpriced.map(slotName).join(", ") })}</p>{/if}
        {#if firstCraft}
          <button type="button" class="x-btn" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: firstCraft } })} data-testid="craft-first"
            ><LucideIcon name="hammer" size={20} />{t("char.craftSlot", { slot: slotName(firstCraft) })}</button
          >
        {/if}
      {/if}
    {/if}

    <p class="more">
      <button type="button" class="x-chip" aria-expanded={vendorOpen} onclick={() => (vendorOpen = !vendorOpen)}
        ><LucideIcon name="store" size={18} />{t("vendor.title")}</button
      >
      <button type="button" class="x-chip" onclick={() => navigate({ view: "filter" })}><LucideIcon name="funnel" size={18} />{t("filter.open")}</button>
    </p>
    {#if vendorOpen}<VendorSearch />{/if}

    {#if report}
      <details class="byslot">
        <summary>{t("upgrades.bySlot")} <Hint tip={t("upgrades.bySlotSort")} /></summary>
        {#if report.suggestions.length === 0}
          <p class="x-sec">{budget !== null ? t("upgrades.noneInBudget") : t("upgrades.none")}</p>
        {:else}
          <ul class="list">
            {#each report.suggestions as s}
              <li class:negative={s.comparison.score <= 0}>
                <div class="row">
                  <span class="slot">{slotName(s.comparison.slot)}</span>
                  <span class="what"><span class="x-badge"><LucideIcon name={sourceIcon(s)} size={16} />{shortSource(s)}</span></span>
                  <span class="cost2">{#if units.rates && s.cost != null}<Money {...moneyIn(s.cost, unitOf("upgrades"), unit())} />{:else}{money(s.cost, divinePrice(), unit())}{/if} <span class="origin">{origin(s)}</span></span>
                </div>
                <div class="row sub">
                  <span class="gain2" class:down={s.comparison.score <= 0}><LucideIcon name={s.comparison.score > 0 ? "trending-up" : "trending-down"} size={16} />{s.comparison.score >= 0 ? "+" : ""}{formatNumber(s.comparison.score, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}</span>
                  {#if s.gain_per_divine !== null}
                    <span class="eff" title={t("upgrades.perDivine")}
                      ><span class="meter small" aria-hidden="true"><span style:width="{Math.min(100, Math.max(6, (s.gain_per_divine / maxEff) * 100))}%"></span></span>{formatNumber(s.gain_per_divine, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}/div</span
                    >
                  {/if}
                </div>
                <span class="meter" class:down={s.comparison.score <= 0} aria-hidden="true"><span style:width="{Math.min(100, Math.max(6, (Math.abs(s.comparison.score) / maxGain) * 100))}%"></span></span>
                {#each moved(s) as d}
                  <StatBullet label={short(d.template)} current={d.current ?? 0} candidate={d.candidate ?? 0} target={d.target} />
                {:else}
                  <p class="reason">{t("upgrades.noChange")}</p>
                {/each}
              </li>
            {/each}
          </ul>
        {/if}
      </details>
    {/if}
  {/if}
</section>

<style>
  .upgrades {
    margin-bottom: 8px;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .none {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2);
  }
  .none .x-chip,
  .more .x-chip,
  details .x-chip {
    min-height: var(--tap);
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
  }
  /* v2 budget row: body text and full tap targets (overlay-shell, Escala tipográfica e controles). */
  .budget {
    display: inline-flex;
    align-items: center;
    gap: var(--gap-2);
    color: var(--primary-strong);
  }
  .controls select,
  .controls :global(input),
  .controls :global(select) {
    min-height: var(--tap);
    padding: 0 var(--gap-3);
    font-size: var(--fs-body);
    border-radius: var(--card-radius);
  }
  .budget :global(input) {
    width: 7.5em;
  }
  .budget :global(input::placeholder) {
    color: var(--text-muted);
  }
  .controls .x-chip {
    justify-content: center;
    min-width: var(--tap);
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .fit {
    margin-left: auto;
  }
  .views-row {
    margin: 0 0 var(--gap-3);
  }
  .views {
    flex: 1;
    margin: 0;
  }
  .steps {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .step {
    padding: var(--gap-3);
  }
  .box {
    flex: none;
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    color: var(--primary-strong);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  .what {
    flex: 1;
    min-width: 0;
    display: grid;
    justify-items: start;
    gap: 4px;
  }
  .sn {
    max-width: 100%;
    margin: 0;
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--text);
  }
  .nums {
    flex: none;
    display: grid;
    justify-items: end;
    gap: 4px;
  }
  .gain {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-num);
    font-weight: 700;
    line-height: 1;
  }
  .cost {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-label);
    font-weight: 700;
    color: var(--primary-strong);
  }
  details {
    margin-top: var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  summary {
    min-height: var(--tap);
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }
  .how summary {
    display: inline-flex;
    list-style: none;
  }
  .how summary::-webkit-details-marker {
    display: none;
  }
  .how summary > :global(svg:last-child) {
    color: var(--text-muted);
    transition: transform var(--dur) ease;
  }
  .how[open] summary > :global(svg:last-child) {
    transform: rotate(180deg);
  }
  .guide {
    margin: var(--gap-2) 0;
    padding-left: 18px;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .gain2 {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .totals {
    margin: var(--gap-2) 0 var(--gap-3);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .more {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
    margin: var(--gap-3) 0;
  }
  .byslot {
    margin: var(--gap-3) 0;
  }
  .list {
    display: grid;
    gap: var(--gap-2);
    margin: var(--gap-2) 0;
    padding: 0;
    list-style: none;
  }
  .list > li {
    display: grid;
    gap: 3px;
    padding: var(--gap-2) var(--gap-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--card-radius);
  }
  li.negative {
    opacity: 0.6;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 6px;
    align-items: center;
  }
  .row.sub {
    color: var(--text-2);
    justify-content: space-between;
  }
  .slot {
    color: var(--primary-strong);
    min-width: 64px;
  }
  .cost2 {
    text-align: end;
  }
  .origin {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .gain2 {
    color: var(--good);
  }
  .gain2.down {
    color: var(--red);
  }
  .meter {
    display: block;
    height: 5px;
    background: var(--surface-sunken);
    border-radius: 3px;
  }
  .meter > span {
    display: block;
    height: 100%;
    background: var(--good);
    border-radius: 3px;
  }
  .meter.down > span {
    background: var(--red);
  }
  .meter.small {
    display: inline-block;
    width: 36px;
    margin-right: 6px;
    vertical-align: middle;
  }
  .meter.small > span {
    background: var(--primary-strong);
  }
  .reason {
    margin: 0;
    color: var(--text-muted);
  }
</style>
