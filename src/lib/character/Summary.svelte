<script lang="ts">
  // Personagem › Resumo (change overlay-ia-personagem-hub, mockup 03): the next upgrade first, with
  // "Ver anúncios" (the slot's buy-or-craft view, where listings are one click away), then the
  // equipment as the inventory's paper doll with each slot's price and need.
  //
  // Memory only (ADR 0006): the build, its last saved price, the last upgrades report. Nothing here
  // starts a trade search; pricing the build stays a click in Equip.
  import { invoke } from "@tauri-apps/api/core";
  import { formatNumber, t } from "../i18n/index.svelte";
  import { slotName } from "../i18n/names";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import IconAction from "../ui/IconAction.svelte";
  import InfoTip from "../InfoTip.svelte";
  import Money from "../Money.svelte";
  import SlotGrid, { type Need, type SlotCell } from "../SlotGrid.svelte";
  import { gear } from "../gear.svelte";
  import { buildForActive } from "../buildLink";
  import { navigate } from "../nav.svelte";
  import { moneyIn, unitOf } from "../moneyStore.svelte";
  import { CORE_SLOTS, nextUpgrade, slotIcon, upgradeKind } from "./slots";
  import { isPending } from "./pending.svelte";
  import { READ_TIMEOUT_MS, UPGRADES_TIMEOUT_MS, settleWithin } from "../bounded";
  import type { BuildCost, BuildSummary } from "../types";
  import type { UpgradeReport } from "../domain";

  interface UpgradeContext {
    has_build: boolean;
    has_cost: boolean;
  }

  let received = $state<BuildSummary | null>(null);
  let cost = $state<BuildCost | null>(null);
  let context = $state<UpgradeContext | null>(null);
  let report = $state<UpgradeReport | null>(null);
  let needs = $state<Record<string, Need>>({});
  let loaded = $state(false);
  /** A memory read did not answer in time: the screen offers to try again instead of "Loading…". */
  let failed = $state(false);
  /** The upgrades report behind the next-upgrade card is running (it plans crafts: it can take a while). */
  let planning = $state(false);
  /** That report did not answer in time ("timeout") or failed ("error"); null when neither. */
  let planFailed = $state<"timeout" | "error" | null>(null);
  /** Bumped by "Try again" to load everything once more. */
  let attempt = $state(0);

  const active = $derived(gear.info?.active ?? null);
  const build = $derived(buildForActive(received, active, gear.info?.league ?? null));
  // The gear in use: a capture or another character reloads everything.
  const gearKey = $derived.by(() => {
    const info = gear.info;
    const a = info?.characters.find((c) => c.name === info.active);
    return `${info?.active ?? ""}:${a?.updated_at ?? 0}`;
  });

  function toNeeds(r: { slot: string; score: number }[] | null): Record<string, Need> {
    const best = new Map((r ?? []).map((x) => [x.slot, x.score]));
    const top = Math.max(0, ...best.values());
    const out: Record<string, Need> = {};
    for (const [slot, v] of best) out[slot] = top > 0 && v >= top * 0.6 ? "high" : v > 0 ? "mid" : "ok";
    return out;
  }

  // Another character (or new gear) starts over: nothing of the previous one stays on screen, and a
  // late reply of an older run is dropped. Every call has a time limit (bounded.ts): the memory
  // reads decide whether the screen shows, the upgrades report only fills the next-upgrade card.
  let gen = 0;
  $effect(() => {
    void gearKey;
    void attempt;
    const run = ++gen;
    const mine = () => run === gen;
    received = null;
    cost = null;
    context = null;
    report = null;
    needs = {};
    loaded = false;
    failed = false;
    planning = false;
    planFailed = null;
    const within = <T,>(p: Promise<T>) => settleWithin(p, READ_TIMEOUT_MS);
    void Promise.all([
      within(invoke<BuildSummary | null>("get_build")),
      within(invoke<BuildCost | null>("get_build_cost", { set: "build" })),
      within(invoke<{ slot: string; score: number }[] | null>("get_upgrade_needs")),
      within(invoke<UpgradeContext>("get_upgrade_context")),
    ]).then(([b, c, n, ctx]) => {
      if (!mine()) return;
      const all = [b, c, n, ctx];
      for (const r of all) if (!r.ok) console.warn("could not read the character summary", r.reason, r.error);
      // A read that never answered: say so and offer to try again (an error still shows the rest).
      if (all.some((r) => !r.ok && r.reason === "timeout")) {
        failed = true;
        return;
      }
      if (b.ok) received = b.value;
      if (c.ok) cost = c.value;
      if (n.ok) needs = toNeeds(n.value);
      if (ctx.ok) context = ctx.value;
      loaded = true;
      // Without the context the next upgrade is unknown: say so, with a retry, never a blank.
      if (!ctx.ok) planFailed = "error";
      else if (ctx.value.has_build) planNext(mine);
    });
  });

  /** The next upgrade: the build-wide report, in its own card, with its own time limit. */
  function planNext(mine: () => boolean) {
    planning = true;
    planFailed = null;
    void settleWithin(
      invoke<UpgradeReport>("suggest_upgrades", { budgetDivines: null, budget: null, budgetUnit: null, slot: null }),
      UPGRADES_TIMEOUT_MS,
    ).then((r) => {
      if (!mine()) return;
      planning = false;
      if (r.ok) report = r.value;
      else {
        console.warn("could not plan the next upgrade", r.reason, r.error);
        planFailed = r.reason;
      }
    });
  }

  /** "Try again" on the next-upgrade card: the whole summary when the context failed, else the report. */
  function retryPlan() {
    if (!context) {
      attempt++;
      return;
    }
    const run = gen;
    planNext(() => run === gen);
  }

  const next = $derived(nextUpgrade(report));
  const plan = $derived(report?.expected ?? report?.conservative ?? null);
  const equipment = $derived((build?.equipment ?? []).filter((e) => !isPending("slot", e.slots[0])));
  const costOf = (slot: string) => cost?.slots.find((s) => s.slots.includes(slot)) ?? null;
  const priceOf = (slot: string) => costOf(slot)?.price.recommended ?? null;
  const cells = $derived<SlotCell[]>(
    equipment.map((eq) => ({ slot: eq.slots[0], item: eq.name, icon: null, rarity: eq.item?.rarity ?? null, need: needs[eq.slots[0]] ?? "unknown" })),
  );
  const filled = $derived(CORE_SLOTS.filter((s) => equipment.some((e) => e.slots[0] === s)).length);
  const total = $derived(cost ? cost.totals.recommended : null);
  const unit = $derived(unitOf("build_cost"));
  const sign = (v: number) => `${v >= 0 ? "+" : ""}${formatNumber(v, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  function cellText(c: SlotCell): string {
    const v = priceOf(c.slot);
    const m = v !== null && cost ? moneyIn(v, unit, cost.unit) : null;
    return m?.amount != null ? `${formatNumber(m.amount, { maximumFractionDigits: 2 })} ${m.unit}` : "";
  }
</script>

{#if failed}
  <section class="x-card empty" role="alert" data-testid="summary-failed">
    <p>{t("char.loadFailed")}</p>
    <IconAction icon="refresh-cw" label={t("common.retry")} onclick={() => attempt++} data-testid="summary-retry" />
  </section>
{:else if !loaded}
  <p class="x-sec">{t("common.loading")}</p>
{:else}
  {#if planning}
    <p class="x-sec" role="status" data-testid="next-upgrade-planning">{t("char.planning")}</p>
  {:else if planFailed}
    <section class="x-card empty" role="alert" data-testid="next-upgrade-failed">
      <p>{t(planFailed === "timeout" ? "char.planFailed" : "char.planError")}</p>
      <IconAction icon="refresh-cw" label={t("common.retry")} onclick={retryPlan} data-testid="next-upgrade-retry" />
    </section>
  {:else if next && plan}
    {@const s = next.suggestion}
    {@const slot = s.comparison.slot}
    <section class="x-card hot next" aria-labelledby="next-title" data-testid="next-upgrade">
      <div class="x-between">
        <h2 id="next-title" class="x-cap">{t("char.nextUpgrade")}</h2>
        <InfoTip label={t("common.moreInfo")}><p>{t("upgrades.gainNote")}</p></InfoTip>
      </div>
      <div class="x-row body">
        <span class="box" aria-hidden="true"><LucideIcon name={slotIcon(slot)} size={30} stroke={1.6} /></span>
        <div class="what">
          <p class="sn">{slotName(slot)}</p>
          {#if upgradeKind(s) === "craft"}
            <span class="x-badge"><LucideIcon name="hammer" size={16} />{t("char.kind.craft")}</span>
          {:else}
            <span class="x-badge"><LucideIcon name="shopping-cart" size={16} />{t("char.kind.buy")}</span>
          {/if}
        </div>
        <div class="nums">
          <p class="gain x-good" title={t("char.gain")}>{sign(next.gain)}</p>
          {#if s.cost !== null}<p class="cost"><Money {...moneyIn(s.cost, unit, plan.base_unit)} /></p>{/if}
        </div>
      </div>
      <button type="button" class="x-btn" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot } })} data-testid="see-listings"
        ><LucideIcon name="list" size={20} />{t("char.seeListings")}</button
      >
    </section>
  {:else if context && !context.has_build}
    <section class="x-card empty">
      <p>{t("upgrades.noBuildShort")}</p>
      <button type="button" class="x-chip" onclick={() => navigate({ view: "character", tab: "build" })}><LucideIcon name="file-text" size={18} />{t("upgrades.openBuild")}</button>
    </section>
  {:else if context && !context.has_cost}
    <section class="x-card empty">
      <p>{t("upgrades.noCostShort")}</p>
      <button type="button" class="x-chip" onclick={() => navigate({ view: "character", tab: "gear" })}><LucideIcon name="coins" size={18} />{t("cost.priceBuild")}</button>
    </section>
  {:else if report}
    <p class="x-sec">{t("upgrades.none")}</p>
  {/if}

  <section aria-labelledby="gear-title" data-testid="summary-gear">
    <div class="x-between ghead">
      <h2 id="gear-title" class="x-cap">{t("char.gear")}</h2>
      <span class="x-row tot">
        <span class="x-badge" title={t("char.filled", { count: filled })}>{filled}/10</span>
        {#if total && cost?.unit}<span class="sum">{#if total.missing > 0}≥ {/if}<Money {...moneyIn(total.value, unit, cost.unit)} /></span>{/if}
      </span>
    </div>
    <SlotGrid {cells} onselect={(slot) => navigate({ view: "character", tab: "gear", slot })} priceText={cellText}>
      {#snippet price(c)}
        {@const v = priceOf(c.slot)}
        {#if v !== null && cost}<Money {...moneyIn(v, unit, cost.unit)} />{/if}
      {/snippet}
    </SlotGrid>
  </section>
{/if}

<style>
  .next {
    display: grid;
    gap: var(--gap-3);
  }
  h2.x-cap {
    margin: 0;
    font-weight: 400;
  }
  .body {
    align-items: center;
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
  .cost,
  .sum {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-label);
    font-weight: 700;
    color: var(--primary-strong);
  }
  .empty {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2);
  }
  .empty p {
    margin: 0;
  }
  .empty .x-chip {
    min-height: var(--tap);
  }
  .ghead {
    margin: var(--gap-4) 0 var(--gap-2);
  }
  .tot {
    gap: var(--gap-2);
  }
</style>
