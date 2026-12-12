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
  import InfoTip from "../InfoTip.svelte";
  import Money from "../Money.svelte";
  import SlotGrid, { type Need, type SlotCell } from "../SlotGrid.svelte";
  import { gear } from "../gear.svelte";
  import { buildForActive } from "../buildLink";
  import { navigate } from "../nav.svelte";
  import { moneyIn, unitOf } from "../moneyStore.svelte";
  import { CORE_SLOTS, nextUpgrade, slotIcon, upgradeKind } from "./slots";
  import { isPending } from "./pending.svelte";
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

  const active = $derived(gear.info?.active ?? null);
  const build = $derived(buildForActive(received, active));
  // The gear in use: a capture or another character reloads everything.
  const gearKey = $derived.by(() => {
    const info = gear.info;
    const a = info?.characters.find((c) => c.name === info.active);
    return `${info?.active ?? ""}:${a?.updated_at ?? 0}`;
  });

  // Another character (or new gear) starts over: nothing of the previous one stays on screen, and a
  // late reply of an older run is dropped.
  let gen = 0;
  $effect(() => {
    void gearKey;
    const run = ++gen;
    const mine = () => run === gen;
    received = null;
    cost = null;
    context = null;
    report = null;
    needs = {};
    loaded = false;
    Promise.all([
      invoke<BuildSummary | null>("get_build").then((b) => mine() && (received = b)),
      invoke<BuildCost | null>("get_build_cost", { set: "build" }).then((c) => mine() && (cost = c)),
      invoke<{ slot: string; score: number }[] | null>("get_upgrade_needs").then((r) => {
        if (!mine()) return;
        const best = new Map((r ?? []).map((x) => [x.slot, x.score]));
        const top = Math.max(0, ...best.values());
        const out: Record<string, Need> = {};
        for (const [slot, v] of best) out[slot] = top > 0 && v >= top * 0.6 ? "high" : v > 0 ? "mid" : "ok";
        needs = out;
      }),
      invoke<UpgradeContext>("get_upgrade_context").then(async (c) => {
        if (!mine()) return;
        context = c;
        const r = c.has_build ? await invoke<UpgradeReport>("suggest_upgrades", { budgetDivines: null, budget: null, budgetUnit: null, slot: null }) : null;
        if (mine()) report = r;
      }),
    ])
      .catch((e) => console.warn("could not read the character summary", e))
      .finally(() => {
        if (mine()) loaded = true;
      });
  });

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

{#if !loaded}
  <p class="x-sec">{t("common.loading")}</p>
{:else}
  {#if next && plan}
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
