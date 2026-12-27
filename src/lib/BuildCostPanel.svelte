<script lang="ts">
  import Hint from "./Hint.svelte";
  import { textOf } from "./i18n/text";
  import { reasonText } from "./i18n/errors";
  import { withoutFinalStop } from "./sentence";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { slotName } from "./i18n/names";
  import { currentHotkeys } from "./hotkeys.svelte";
  // Price of the imported build: per slot and in total, in three tiers.
  //
  // Policy (ADR 0006): searches happen only when the player clicks "Price this build",
  // one at a time through the backend's rate limiter. Progress and rate-limit waits come
  // as `build-price` events; Cancel stops before the next search. Nothing is priced
  // automatically, on input or on a timer. The run lives in the backend: a view opened
  // during it reads its state (`get_build_price_state`) and gets the result from
  // `build-price-done`, so switching views never loses Cancel or the progress.
  //
  // The last result is saved per build and league (build-price.json) and shown again with
  // its age; past 30 minutes it is marked stale but stays. A run stopped early (rate limit,
  // Cancel) can be resumed with "Price missing only", which searches only the tiers left
  // pending; "Re-price all" prices everything again (still one click, one search at a time).
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { tick } from "svelte";
  import { navigate } from "./nav.svelte";
  import { fmtIn, fmtNum, money, moneyIn, short, unitOf } from "./moneyStore.svelte";
  import Money from "./Money.svelte";
  import UnitSelect from "./UnitSelect.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import { isPending, removeLater } from "./character/pending.svelte";
  import Section from "./ui/Section.svelte";
  import InfoTip from "./InfoTip.svelte";
  import SlotGrid, { type Need, type SlotCell } from "./SlotGrid.svelte";
  import { gear, activeCharacter, ageDays } from "./gear.svelte";
  import StackedBar, { type BarPart } from "./StackedBar.svelte";
  import {
    TIERS,
    type BuildCost,
    type BuildPriceState,
    type BuildProgress,
    type BuildProgressEvent,
    type EquippedItem,
    type PriceMode,
    type SlotCost,
    type Tier,
    type TierOutcome,
  } from "./types";

  let {
    equipment,
    clickThrough,
    tradeEnabled,
    onopensettings,
    set = "build",
    initialSlot = null,
  }: {
    equipment: EquippedItem[];
    clickThrough: boolean;
    tradeEnabled: boolean;
    onopensettings: () => void;
    set?: "build" | "gear";
    /** The slot to open (a click on Personagem › Resumo's doll). */
    initialSlot?: string | null;
  } = $props();

  /** With the gear set: the build's own price, for the gap ("X missing for the build"). */
  let buildCost = $state<BuildCost | null>(null);
  /** This panel's set is the one a running price run is for (the other set's events are not ours). */
  let mine = false;

  let cost = $state<BuildCost | null>(null);
  let busy = $state(false);
  let cancelling = $state(false);
  let progress = $state<BuildProgress | null>(null);
  let error = $state<string | null>(null);
  /** Cancelled before any search (while the build was loading): not an error. */
  let cancelledEarly = $state(false);

  const TIER_LABEL: Record<Tier, MessageKey> = { budget: "cost.tier.budget", recommended: "cost.tier.recommended", ideal: "cost.tier.ideal" };
  /** Same rule as the backend's search cache (ADR 0006). */
  const STALE_SECS = 30 * 60;

  let now = $state(Math.floor(Date.now() / 1000));
  $effect(() => {
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 30_000);
    return () => clearInterval(t);
  });

  /** Tiers "Price missing only" would price: not reached, skipped while trade was off, or
   * failed for a reason that can go away (outage, rates). Same rule as the backend. */
  const missing = $derived(
    cost
      ? cost.slots.reduce(
          (n, s) =>
            n +
            TIERS.filter((t) => {
              const o = s.tiers[t];
              return (
                o.status === "pending" ||
                (tradeEnabled && o.status === "trade_disabled") ||
                (o.status === "failed" && o.transient === true)
              );
            }).length,
          0,
        )
      : 0,
  );

  /** Oldest price of the result (Unix seconds), else when the run ended. */
  const oldest = $derived.by(() => {
    if (!cost) return null;
    let min: number | null = null;
    for (const s of cost.slots)
      for (const t of TIERS) {
        const o = s.tiers[t];
        if (o.status === "priced" && o.at !== null && (min === null || o.at < min)) min = o.at;
      }
    return min ?? (cost.priced_at > 0 ? cost.priced_at : null);
  });
  const stale = $derived(cost !== null && (oldest === null || now - oldest >= STALE_SECS));

  function age(secs: number): string {
    if (secs < 60) return t("time.justNow");
    if (secs < 3600) return t("time.minutesAgo", { count: Math.floor(secs / 60) });
    if (secs < 86400) return t("time.hoursAgo", { count: Math.floor(secs / 3600) });
    return t("time.daysAgo", { count: Math.floor(secs / 86400) });
  }

  $effect(() => {
    // A done event that arrives before a reply below makes that reply stale.
    let doneSeen = false;
    invoke<BuildCost | null>("get_build_cost", { set })
      .then((c) => {
        if (!doneSeen) cost = c;
      })
      .catch((e) => console.warn("could not read the build cost", e));
    if (set === "gear") {
      invoke<BuildCost | null>("get_build_cost", { set: "build" })
        .then((c) => (buildCost = c))
        .catch((e) => console.warn("could not read the build cost", e));
    }
    const unlisten = [
      listen<BuildProgressEvent>("build-price", (e) => {
        if (e.payload.set !== set) return;
        busy = true;
        progress = e.payload;
      }),
      // `cost` is null when the run ended without a result (error, cancelled while loading).
      listen<{ set: "build" | "gear"; cost: BuildCost | null }>("build-price-done", (e) => {
        if (e.payload.set !== set) return;
        doneSeen = true;
        if (e.payload.cost) cost = e.payload.cost;
        busy = false;
        mine = false;
        cancelling = false;
        progress = null;
      }),
    ];
    // Listen first, then read the state, so no event of a running build falls between.
    Promise.all(unlisten)
      .then(() => invoke<BuildPriceState>("get_build_price_state"))
      .then((s) => {
        if (!s.running || doneSeen || s.set !== set) return;
        mine = true;
        busy = true;
        cancelling = s.cancelling;
        progress = s.progress;
      })
      .catch((e) => console.warn("could not read the build price state", e));
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  /** Which of the three prices the doll, the total and the bar show. */
  let tier = $state<Tier>("recommended");
  // svelte-ignore state_referenced_locally
  let selected = $state<string | null>(initialSlot);
  let detail = $state<HTMLElement | null>(null);
  async function choose(slot: string) {
    selected = selected === slot ? null : slot;
    if (selected) {
      await tick();
      detail?.focus();
    }
  }

  /** How much each slot needs an upgrade, from the last upgrades report kept in memory. It only
   * reads that cache: it never computes a report, plans a craft or searches. A slot the report
   * has no suggestion for is "unknown" (the missing data may be why), never "ok". */
  let needs = $state<Record<string, Need> | null>(null);
  let needSeq = 0;
  $effect(() => {
    const slots = equipment.map((e) => e.slots[0]);
    if (!cost) {
      needs = null;
      return;
    }
    const seq = ++needSeq;
    invoke<{ slot: string; score: number }[] | null>("get_upgrade_needs")
      .then((r) => {
        if (seq !== needSeq) return;
        if (!r) {
          needs = null;
          return;
        }
        const best = new Map(r.map((x) => [x.slot, x.score]));
        const top = Math.max(0, ...best.values());
        const out: Record<string, Need> = {};
        for (const slot of slots) {
          const v = best.get(slot);
          if (v === undefined) continue;
          out[slot] = top > 0 && v >= top * 0.6 ? "high" : v > 0 ? "mid" : "ok";
        }
        needs = out;
      })
      .catch(() => {
        if (seq === needSeq) needs = null;
      });
  });

  const costOf = (slot: string): SlotCost | null => cost?.slots.find((s) => s.slots.includes(slot)) ?? null;
  /** When each slot of the active character's gear was captured (items from the imported build have none). */
  const capturedAt = $derived(new Map(activeCharacter(gear.info)?.slots.map((s) => [s.slot, s.captured_at]) ?? []));
  function ago(slot: string): string | null {
    const at = capturedAt.get(slot);
    if (at === undefined || !gear.info) return null;
    const days = ageDays(gear.info.now, at);
    return days === 0 ? t("gear.today") : t("gear.ago", { count: days });
  }
  // A captured item being taken off (its undo toast is up) is already gone from the doll.
  // Only the captured gear: the build's own item in that slot stays in Build mode.
  const shown = $derived(set === "gear" || !gear.info?.has_code ? equipment.filter((eq) => !isPending("slot", eq.slots[0])) : equipment);
  const cells = $derived<SlotCell[]>(
    shown.map((eq) => ({
      slot: eq.slots[0],
      item: eq.name,
      icon: null,
      rarity: eq.item?.rarity ?? null,
      need: needs?.[eq.slots[0]] ?? "unknown",
      note: ago(eq.slots[0]) ?? undefined,
    })),
  );
  async function recapture(slot: string) {
    try {
      await invoke("capture_start", { name: null, class: null, slot });
    } catch (e) {
      error = t("gear.error", { message: String(e) });
    }
  }
  const chosen = $derived(selected ? (shown.find((e) => e.slots[0] === selected) ?? null) : null);
  /** Takes the captured item off the slot (back to the build's, or empty), with "Desfazer". */
  function takeOff(slot: string, name: string) {
    selected = null;
    removeLater("slot", slot, t("char.itemRemoved", { name }), "gear_restore", { slot });
  }
  const chosenCell = $derived(cells.find((c) => c.slot === selected) ?? null);
  const parts = $derived.by<BarPart[]>(() => {
    const k = cost;
    return k
      ? cells.flatMap((c) => {
          const sc = costOf(c.slot);
          // The tier's trusted prices: the bar splits the tier's own total.
          const v = sc ? sc.price[tier] : null;
          return v !== null && v > 0
            ? [{ id: c.slot, value: v, tone: c.need === "high" ? "bad" : c.need === "mid" ? "caution" : c.need === "ok" ? "good" : "neutral", label: `${slotName(c.slot)}: ${fmtBase(v, k)}` } satisfies BarPart]
            : [];
        })
      : [];
  });
  // Each tier is priced by its own searches and totals its own trusted prices: never cut
  // down to the slots the three share (change pricing-sanity). A tier with slots it could
  // not price (or priced doubtfully) says how many, and its total is a lower bound ("≥").
  const total = $derived(cost ? cost.totals[tier] : null);
  const atLeast = (tr: Tier, s: string) => (cost && cost.totals[tr].missing > 0 ? `≥ ${s}` : s);
  /** Equal for a real reason: only uniques (one poe2scout price for all tiers) are priced. */
  const sameTiers = $derived(
    cost !== null &&
      cost.totals.budget.value === cost.totals.recommended.value &&
      cost.totals.recommended.value === cost.totals.ideal.value &&
      cost.slots.some((sc) => sc.source === "trade") &&
      cost.slots.every((sc) => sc.source === "poe2scout" || TIERS.every((x) => sc.price[x] === null)),
  );
  /** Why a priced tier is doubtful, when it is. */
  const doubtOf = (sc: SlotCost, tr: Tier) => sc.doubt?.[tr] ?? null;
  /** A slot's price as text, for the grid's accessible names. */
  function cellText(c: SlotCell): string {
    const sc = costOf(c.slot);
    if (!sc || !cost) return "";
    const v = sc.price[tier];
    return v !== null ? fmtBase(v, cost) : cell(sc.tiers[tier], cost, doubtOf(sc, tier) !== null);
  }
  const toDivine = (v: number, c: BuildCost) => (c.unit ? fmtIn(v, "Divine Orb", c.unit) : "");

  async function price(mode: PriceMode) {
    if (busy || clickThrough) return;
    busy = true;
    mine = true;
    cancelling = false;
    error = null;
    cancelledEarly = false;
    progress = null;
    try {
      cost = await invoke<BuildCost>("price_build", { mode, set });
    } catch (e: unknown) {
      // The backend answers "cancelled" when Cancel came before the first search.
      if (String(e) === "cancelled") cancelledEarly = true;
      else error = String(e);
    } finally {
      busy = false;
      mine = false;
      progress = null;
    }
  }

  function cancel() {
    cancelling = true;
    invoke("cancel_build_price").catch((e) => console.warn("could not cancel", e));
  }

  /** An amount in the build's base unit, in the view's unit (Unit picker); without
   * poe2scout rates, in divines above one divine as before. */
  function fmtBase(v: number, c: BuildCost): string {
    if (money.rates) return fmtIn(v, unitOf("build_cost"), c.unit);
    if (c.divine_price && v >= c.divine_price) return `${fmtNum(v / c.divine_price)} div`;
    return `${fmtNum(v)} ${short(c.unit ?? "")}`;
  }

  /** An outcome as text; a doubtful price shows "?" with its value (never summed). */
  function cell(o: TierOutcome, c: BuildCost, doubtful = false): string {
    switch (o.status) {
      case "priced": {
        const v = o.base !== null ? fmtBase(o.base, c) : `${fmtNum(o.value)} ${short(o.unit)}`;
        return doubtful ? `? ${v}` : v;
      }
      case "failed":
        return "—";
      case "trade_disabled":
        return t("cost.off");
      case "pending":
        return "…";
    }
  }

  function title(o: TierOutcome, sc?: SlotCost, tr?: Tier): string {
    switch (o.status) {
      case "priced": {
        const parts: string[] = [];
        const doubt = sc && tr ? doubtOf(sc, tr) : null;
        if (doubt && cost) parts.push(`${t(`cost.doubt.${doubt}` as MessageKey)}. ${t("cost.doubtful", { amount: cell(o, cost) })}`);
        if (o.listings !== null) parts.push(t("cost.listings", { count: o.listings }));
        if (o.at !== null) parts.push(t("cost.priced", { age: age(now - o.at) }));
        return parts.join(" · ");
      }
      case "failed":
        return reasonText(o.reason);
      case "trade_disabled":
        return t("trade.off");
      case "pending":
        return t("cost.notPriced");
    }
  }
</script>

<section class="cost" aria-labelledby="cost-title">
  <Section id="cost-title" title={t("cost.title")}>
    {#snippet info()}
      {#if tradeEnabled}<InfoTip label={t("common.moreInfo")}>
          <p>{t("cost.intro")}</p>
          {#if cost}<p>{t("cost.source")}{#if cost.league}{" "}· {cost.league}{/if} · {t("cost.searches", { count: cost.searches })}</p>{/if}
        </InfoTip>{/if}
    {/snippet}
  </Section>
  {#if !tradeEnabled}
    <div class="x-card off">
      <p class="note"><LucideIcon name="globe" size={20} /><span>{t("cost.tradeOff")}</span></p>
      <button type="button" class="x-chip tap" onclick={onopensettings}><LucideIcon name="settings" size={18} />{t("app.openSettings")}</button>
    </div>
  {/if}

  {#if cost}
    <!-- The total like Riqueza's (B-riqueza): caption, the figure at --fs-num-xl, the facts as badges. -->
    <div class="total">
      <p class="x-cap cap">{t("cost.total")} · {t(TIER_LABEL[tier])}</p>
      <p class="hero" data-testid="cost-total">
        {#if total && cost.unit}
          {#if total.missing > 0}<span class="ge">≥</span>{/if}{#if money.rates}<Money {...moneyIn(total.value, unitOf("build_cost"), cost.unit)} />{:else}{fmtBase(total.value, cost)}{/if}
        {:else}—{/if}
      </p>
      <div class="under">
        {#if oldest !== null}<span class="x-badge" class:amber={stale}><LucideIcon name="clock" size={16} />{t("cost.priced", { age: age(now - oldest) })}</span>{/if}
        {#if total && cost.unit && unitOf("build_cost") !== "Divine Orb"}<span class="x-sec">≈ {toDivine(total.value, cost)}</span>{/if}
        <UnitSelect view="build_cost" />
      </div>
      {#if set === "gear" && total && buildCost && buildCost.unit === cost.unit}
        <!-- Only the slots that were captured: a slot with no capture is not "missing" gear. -->
        {@const have = new Set(cost.slots.flatMap((s) => s.slots))}
        {@const wanted = buildCost.slots.filter((s) => s.slots.some((x) => have.has(x)))}
        {@const gap = wanted.reduce((n, s) => n + (s.price[tier] ?? 0), 0) - cost.slots.reduce((n, s) => n + (s.price[tier] ?? 0), 0)}
        {@const uncaptured = buildCost.slots.length - wanted.length}
        <p class="gap" role="status" title={uncaptured > 0 ? t("cmp.gapPartial", { count: uncaptured }) : undefined}>
          <span class="x-badge {gap > 0 ? 'amber' : 'good'}"><LucideIcon name={gap > 0 ? "trending-down" : "circle-check"} size={16} />{gap > 0 ? t("cmp.gap", { amount: toDivine(gap, cost) }) : t("cmp.gapNone")}{#if uncaptured > 0}{" "}(+{uncaptured}){/if}</span>
        </p>
      {/if}
      {#if (total && total.missing > 0) || (cost.mixed_runs && oldest !== null && cost.newest_price_at !== null) || stale || cost.reused || sameTiers}
        <div class="chips">
          {#if total && total.missing > 0}<span class="x-badge amber"><LucideIcon name="triangle-alert" size={16} />{t("cost.tierMissing", { count: total.missing })}</span><Hint tip={t("cost.tierMissingTip", { count: total.missing, doubtful: total.doubtful ?? 0 })} />{/if}
          {#if cost.mixed_runs && oldest !== null && cost.newest_price_at !== null}<span class="x-badge amber"><LucideIcon name="triangle-alert" size={16} />{t("cost.mixed.short")}</span><Hint tip={t("cost.mixed", { from: age(now - oldest), to: age(now - cost.newest_price_at) })} />{/if}
          {#if stale}<span class="x-badge amber"><LucideIcon name="clock" size={16} />{t("cost.stale.short")}</span><Hint tip={t("cost.stale")} />{/if}
          {#if cost.reused}<span class="x-badge"><LucideIcon name="history" size={16} />{t("cost.reused", { count: cost.reused })}</span>{/if}
          {#if sameTiers}<span class="x-badge"><LucideIcon name="equal" size={16} />{t("cost.sameTiers.short")}</span><Hint tip={t("cost.sameTiers")} />{/if}
        </div>
      {/if}
    </div>
    <div class="x-seg tiers-seg" role="group" aria-label={t("cost.tierLabel")}>
      {#each TIERS as tr}
        <button type="button" aria-pressed={tier === tr} onclick={() => (tier = tr)}>
          <span class="tn">{t(TIER_LABEL[tr])}</span>
          <span class="tv">{cost.unit ? atLeast(tr, fmtBase(cost.totals[tr].value, cost)) : "—"}</span>
          {#if cost.unit && cost.totals[tr].missing > 0}<span class="miss">{t("cost.tierMissing", { count: cost.totals[tr].missing })}</span>{/if}
        </button>
      {/each}
    </div>
    {#if parts.length}
      <StackedBar {parts} summary={t("cost.share")} total={total && cost.unit ? atLeast(tier, fmtBase(total.value, cost)) : ""} />
    {/if}
  {/if}

  <SlotGrid {cells} {selected} onselect={choose} priceText={cellText}>
    {#snippet price(c)}
      {@const sc = costOf(c.slot)}
      {#if sc && cost}
        {@const v = sc.price[tier]}
        {#if v !== null}{#if money.rates}<Money {...moneyIn(v, unitOf("build_cost"), cost.unit)} />{:else}{fmtBase(v, cost)}{/if}{:else}<span class="faint" title={title(sc.tiers[tier], sc, tier)}>{cell(sc.tiers[tier], cost, doubtOf(sc, tier) !== null)}</span>{/if}
      {/if}
    {/snippet}
  </SlotGrid>
  <ul class="legend" aria-label={t("cost.needLegend")}>
    <li class="x-badge red"><i aria-hidden="true"></i>{t("slotGrid.need.high")}</li>
    <li class="x-badge amber"><i aria-hidden="true"></i>{t("slotGrid.need.mid")}</li>
    <li class="x-badge good"><i aria-hidden="true"></i>{t("slotGrid.need.ok")}</li>
  </ul>

  {#if chosen && chosenCell}
    {@const sc = costOf(chosen.slots[0])}
    <div class="x-card detail {chosenCell.need}" role="region" tabindex="-1" bind:this={detail} aria-label={chosen.slots.map(slotName).join(" / ")}>
      <div class="dn">
        <strong class={chosen.item?.rarity ?? ""}>{chosen.name}</strong>
        <span>{chosen.slots.map(slotName).join(" / ")}{#if chosen.item?.name && chosen.item.base_type}{" "}· {chosen.item.base_type}{/if}</span>
        <span class="need"><span class="x-badge {chosenCell.need === 'high' ? 'red' : chosenCell.need === 'mid' ? 'amber' : chosenCell.need === 'ok' ? 'good' : ''}">{t(`slotGrid.need.${chosenCell.need}`)}</span></span>
      </div>
      {#if sc && cost}
        <ul class="tiers">
          {#each TIERS as tr}
            {@const v = sc.price[tr]}
            {@const max = Math.max(0, ...TIERS.map((x) => sc.price[x] ?? 0))}
            <li class:on={tier === tr} title={title(sc.tiers[tr], sc, tr)}>
              <span class="bar" style:height="{v !== null && max > 0 ? Math.max(8, (v / max) * 36) : 4}px"></span>
              <span class="tl">{t(TIER_LABEL[tr])}</span>
              <span class="tv">{#if v !== null}{#if money.rates}<Money {...moneyIn(v, unitOf("build_cost"), cost.unit)} />{:else}{fmtBase(v, cost)}{/if}{:else}{cell(sc.tiers[tr], cost, doubtOf(sc, tr) !== null)}{/if}</span>
            </li>
          {/each}
        </ul>
        {#if sc.skipped_mods.length}<p class="note">{t("quote.notSearched", { mods: sc.skipped_mods.join("; ") })}</p>{/if}
      {/if}
      {#if ago(chosen.slots[0])}<p class="note"><LucideIcon name="camera" size={18} /><span>{t("gear.captured", { when: ago(chosen.slots[0]) ?? "" })}</span></p>{/if}
      <div class="btns">
        {#if capturedAt.has(chosen.slots[0])}
          <IconAction icon="refresh" label={t("gear.recapture")} onclick={() => recapture(chosen.slots[0])} disabled={clickThrough} />
          {#if gear.info?.has_code}
            <IconAction icon="undo" label={t("gear.restore")} onclick={() => takeOff(chosen.slots[0], chosen.name)} disabled={clickThrough} />
          {:else}
            <!-- An item saved by mistake (a bag item from before change gear-equipped-only): removed with "Desfazer". -->
            <IconAction icon="trash" tone="danger" label={t("gear.removeCaptured")} data-testid="remove-captured" disabled={clickThrough} onclick={() => takeOff(chosen.slots[0], chosen.name)} />
          {/if}
        {/if}
        <IconAction icon="upgrades" label={t("app.tab.upgrades")} onclick={() => navigate({ view: "character", tab: "upgrades", slot: chosen.slots[0] })} />
        {#if chosen.item && chosen.item.rarity !== "unique"}
          <IconAction
            icon="craft"
            onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: chosen.slots[0] } })}
            label={t("cost.craftVsBuyFor", { slot: slotName(chosen.slots[0]) })}
          />
        {/if}
      </div>
    </div>
  {/if}

  <!-- One primary per screen: pricing is the primary only before the first price; after it,
       "Precificar de novo" is a chip (the Equip. screen's main action is looking at the doll). -->
  <div class="actions">
    {#if !cost}
      <button class="x-btn" onclick={() => price("all")} disabled={busy || clickThrough}>
        <LucideIcon name="coins" size={20} />{set === "gear" ? t("cmp.priceCurrent") : t("cost.priceBuild")}
      </button>
    {:else if missing > 0}
      <button type="button" class="x-chip tap" onclick={() => price("missing")} disabled={busy || clickThrough} title={t("cost.missingTitle", { count: missing })}>
        <LucideIcon name="coins" size={18} />{t("cost.priceMissing", { count: missing })}
      </button>
      <button type="button" class="x-chip tap" onclick={() => price("all")} disabled={busy || clickThrough} title={t("cost.repriceAll")}>
        <LucideIcon name="refresh-cw" size={18} />{t("cost.repriceAll.short")}
      </button>
    {:else}
      <button type="button" class="x-chip tap" onclick={() => price("all")} disabled={busy || clickThrough} title={t("cost.repriceAll")}>
        <LucideIcon name="refresh-cw" size={18} />{t("cost.repriceAll.short")}
      </button>
    {/if}
    {#if !cost}<UnitSelect view="build_cost" />{/if}
    {#if busy}
      <button type="button" class="x-chip tap stop" onclick={cancel} disabled={cancelling}>
        <LucideIcon name="square" size={18} />{cancelling ? t("common.cancelling") : t("common.cancel")}
      </button>
    {/if}
  </div>
  {#if clickThrough}
    <p class="note"><span class="x-badge"><LucideIcon name="mouse-pointer-2" size={16} />{t("common.clickThrough.short")}</span> <Hint name={t("common.moreInfo")}>{#if currentHotkeys.click_through}<Rich text={t("common.clickThroughKey")}>{#snippet key()}<kbd>{currentHotkeys.click_through}</kbd>{/snippet}</Rich>{:else}{t("common.clickThroughTray")}{/if}</Hint></p>
  {/if}

  {#if busy}
    <div class="progress" role="status">
      {#if progress && progress.total > 0}<progress max={progress.total} value={progress.done} aria-hidden="true"></progress>{/if}
      <span>
        {#if progress?.kind === "waiting"}
          {t("cost.waiting", { seconds: progress.wait_secs, done: progress.done, total: progress.total })}
        {:else if progress?.kind === "searching"}
          {t("cost.searching", { slot: slotName(progress.slot), tier: t(TIER_LABEL[progress.tier as Tier] ?? "cost.tier.recommended"), done: progress.done, total: progress.total })}
        {:else}
          {t("cost.preparing")}
        {/if}
      </span>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if cancelledEarly && !busy}<p class="note">{t("cost.cancelledEarly")}</p>{/if}
  {#if cost}
    {#if cost.stopped === "cancelled"}
      <p class="note">{t("cost.cancelled")}</p>
    {:else if cost.stopped}
      <p class="error">{t("cost.stopped", { reason: withoutFinalStop(textOf(cost.stopped_text, cost.stopped)) })}</p>
    {/if}
  {/if}
</section>

<style>
  .cost {
    display: grid;
    gap: var(--gap-3);
    margin-top: var(--gap-2);
  }
  .cost :global(.section-head) {
    margin: var(--gap-2) 0 0;
  }
  .note {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    margin: 0;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .note :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .off {
    display: grid;
    gap: var(--gap-2);
    justify-items: start;
  }
  .off .note {
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .tap {
    min-height: var(--tap);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .actions .x-btn {
    flex: 1 1 auto;
  }
  .stop {
    color: var(--red);
  }
  .total {
    display: grid;
    justify-items: center;
    gap: var(--gap-2);
    text-align: center;
  }
  .cap,
  .hero,
  .gap {
    margin: 0;
  }
  .hero {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    font-family: var(--font-display);
    font-size: var(--fs-num-xl);
    font-weight: 700;
    line-height: 1.05;
    font-variant-numeric: lining-nums tabular-nums;
    color: var(--primary-strong);
    filter: var(--text-shadow-deep);
  }
  .hero .ge {
    font-size: var(--fs-num);
  }
  .under,
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--gap-2);
  }
  .under :global(select) {
    min-height: var(--badge-h);
  }
  .tiers-seg {
    margin: 0;
  }
  .tiers-seg > button {
    flex-direction: column;
    gap: 2px;
    min-height: 64px;
    padding: var(--gap-1) 4px;
  }
  .tiers-seg .tn {
    font-size: var(--fs-secondary);
  }
  .tiers-seg .tv {
    font-size: var(--fs-body);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .tiers-seg .miss {
    font-size: var(--fs-secondary);
    font-weight: 400;
    color: var(--amber);
  }
  .tiers-seg > button[aria-pressed="true"] .miss {
    color: inherit;
  }
  .legend {
    display: flex;
    justify-content: center;
    flex-wrap: wrap;
    gap: var(--gap-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .legend i {
    display: inline-block;
    width: 14px;
    height: 4px;
    border-radius: 2px;
    background: currentColor;
  }
  .detail {
    --c: var(--line-strong);
    display: grid;
    gap: var(--gap-2);
    border-left: 3px solid var(--c);
  }
  .detail.high {
    --c: var(--red);
  }
  .detail.mid {
    --c: var(--amber);
  }
  .detail.ok {
    --c: var(--good);
  }
  .dn {
    display: grid;
    gap: 2px;
    font-size: var(--fs-label);
  }
  .dn > span {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .dn .need {
    margin-top: var(--gap-1);
  }
  .dn strong.rare {
    color: var(--r-rare);
  }
  .dn strong.unique {
    color: var(--r-unique);
  }
  .dn strong.magic {
    color: var(--r-magic);
  }
  .tiers {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .tiers li {
    display: grid;
    justify-items: center;
    align-content: end;
    gap: 2px;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .tiers .bar {
    width: 14px;
    background: var(--line-strong);
    border-radius: 2px 2px 0 0;
  }
  .tiers li.on .bar {
    background: var(--primary-strong);
  }
  .tiers .tv {
    font-size: var(--fs-body);
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .btns {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 2px;
  }
  .faint {
    color: var(--text-faint);
    font-weight: 400;
  }
  .progress {
    display: grid;
    gap: 4px;
    font-size: var(--fs-secondary);
    color: var(--primary-strong);
  }
  .progress progress {
    width: 100%;
    height: 8px;
    accent-color: var(--primary);
  }
  .error {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--red);
  }
</style>
