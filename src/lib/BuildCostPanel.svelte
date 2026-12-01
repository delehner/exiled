<script lang="ts">
  import { textOf } from "./i18n/text";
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
  import { navigate } from "./nav.svelte";
  import { fmtIn, fmtNum, money, moneyIn, short, unitOf } from "./money.svelte";
  import Money from "./Money.svelte";
  import UnitSelect from "./UnitSelect.svelte";
  import {
    TIERS,
    type BuildCost,
    type BuildPriceState,
    type BuildProgress,
    type PriceMode,
    type Tier,
    type TierOutcome,
  } from "./types";

  let {
    clickThrough,
    tradeEnabled,
    onopensettings,
  }: { clickThrough: boolean; tradeEnabled: boolean; onopensettings: () => void } = $props();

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
    invoke<BuildCost | null>("get_build_cost")
      .then((c) => {
        if (!doneSeen) cost = c;
      })
      .catch((e) => console.warn("could not read the build cost", e));
    const unlisten = [
      listen<BuildProgress>("build-price", (e) => {
        busy = true;
        progress = e.payload;
      }),
      // `null` when the run ended without a result (error, cancelled while loading).
      listen<BuildCost | null>("build-price-done", (e) => {
        doneSeen = true;
        if (e.payload) cost = e.payload;
        busy = false;
        cancelling = false;
        progress = null;
      }),
    ];
    // Listen first, then read the state, so no event of a running build falls between.
    Promise.all(unlisten)
      .then(() => invoke<BuildPriceState>("get_build_price_state"))
      .then((s) => {
        if (!s.running || doneSeen) return;
        busy = true;
        cancelling = s.cancelling;
        progress = s.progress;
      })
      .catch((e) => console.warn("could not read the build price state", e));
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  async function price(mode: PriceMode) {
    if (busy || clickThrough) return;
    busy = true;
    cancelling = false;
    error = null;
    cancelledEarly = false;
    progress = null;
    try {
      cost = await invoke<BuildCost>("price_build", { mode });
    } catch (e: unknown) {
      // The backend answers "cancelled" when Cancel came before the first search.
      if (String(e) === "cancelled") cancelledEarly = true;
      else error = String(e);
    } finally {
      busy = false;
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

  /** The base-unit amount of a priced tier, else null. */
  function baseOf(o: TierOutcome): number | null {
    return o.status === "priced" ? o.base : null;
  }

  function cell(o: TierOutcome, c: BuildCost): string {
    switch (o.status) {
      case "priced":
        return o.base !== null ? fmtBase(o.base, c) : `${fmtNum(o.value)} ${short(o.unit)}`;
      case "failed":
        return "—";
      case "trade_disabled":
        return t("cost.off");
      case "pending":
        return "…";
    }
  }

  function title(o: TierOutcome): string {
    switch (o.status) {
      case "priced":
        return o.listings !== null ? t("cost.listings", { count: o.listings }) : "";
      case "failed":
        return o.reason;
      case "trade_disabled":
        return t("trade.off");
      case "pending":
        return t("cost.notPriced");
    }
  }
</script>

<section class="cost" aria-labelledby="cost-title">
  <h3 id="cost-title">{t("cost.title")}</h3>
  {#if !tradeEnabled}
    <p class="note">
      {t("cost.tradeOff")}
      <button class="link" onclick={onopensettings}>{t("app.openSettings")}</button>
    </p>
  {:else}
    <p class="note">{t("cost.intro")}</p>
  {/if}

  <div class="actions">
    {#if cost && missing > 0}
      <button class="primary" onclick={() => price("missing")} disabled={busy || clickThrough} title={t("cost.missingTitle", { count: missing })}>
        {t("cost.priceMissing", { count: missing })}
      </button>
      <button onclick={() => price("all")} disabled={busy || clickThrough}>{t("cost.repriceAll")}</button>
    {:else}
      <button class="primary" onclick={() => price("all")} disabled={busy || clickThrough}>
        {cost ? t("cost.repriceAll") : t("cost.priceBuild")}
      </button>
    {/if}
    <UnitSelect view="build_cost" />
    {#if busy}
      <button onclick={cancel} disabled={cancelling}>{cancelling ? t("common.cancelling") : t("common.cancel")}</button>
    {/if}
  </div>
  {#if clickThrough}
    <p class="note">
      {#if currentHotkeys.click_through}<Rich text={t("common.clickThroughKey")}
          >{#snippet key()}<kbd>{currentHotkeys.click_through}</kbd>{/snippet}</Rich
        >{:else}{t("common.clickThroughTray")}{/if}
    </p>
  {/if}

  {#if busy}
    <p class="progress" role="status">
      {#if progress?.kind === "waiting"}
        {t("cost.waiting", { seconds: progress.wait_secs, done: progress.done, total: progress.total })}
      {:else if progress?.kind === "searching"}
        {t("cost.searching", { slot: slotName(progress.slot), tier: t(TIER_LABEL[progress.tier as Tier] ?? "cost.tier.recommended"), done: progress.done, total: progress.total })}
      {:else}
        {t("cost.preparing")}
      {/if}
    </p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if cancelledEarly && !busy}<p class="note">{t("cost.cancelledEarly")}</p>{/if}

  {#if cost}
    {#if oldest !== null}
      <p class="note" class:stale>
        {t("cost.priced", { age: age(now - oldest) })}{#if cost.reused}{" "}· {t("cost.reused", { count: cost.reused })}{/if}{#if stale}{" "}· {t("cost.stale")}{/if}
      </p>
    {/if}
    {#if cost.stopped === "cancelled"}
      <p class="note">{t("cost.cancelled")}</p>
    {:else if cost.stopped}
      <p class="error">{t("cost.stopped", { reason: textOf(cost.stopped_text, cost.stopped) })}</p>
    {/if}
    <div class="table-wrap">
    <table>
      <thead>
        <tr>
          <th scope="col">{t("cost.slot")}</th>
          {#each TIERS as tier}<th scope="col" class="num">{t(TIER_LABEL[tier])}</th>{/each}
        </tr>
      </thead>
      <tbody>
        {#each cost.slots as slot}
          <tr>
            <th scope="row" class={slot.rarity} title={slot.skipped_mods.length ? t("quote.notSearched", { mods: slot.skipped_mods.join("; ") }) : ""}>
              <span class="slot">{slotName(slot.slots[0])}</span>
              {slot.name}
              {#if slot.rarity !== "unique"}
                <button
                  class="link craft"
                  onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: slot.slots[0] } })}
                  aria-label={t("cost.craftVsBuyFor", { slot: slotName(slot.slots[0]) })}>{t("cost.craftVsBuy")}</button
                >
              {/if}
            </th>
            {#each TIERS as tier}
              <td class="num {slot.tiers[tier].status}" title={title(slot.tiers[tier])}>{#if money.rates && baseOf(slot.tiers[tier]) !== null}<Money {...moneyIn(baseOf(slot.tiers[tier]), unitOf("build_cost"), cost.unit)} />{:else}{cell(slot.tiers[tier], cost)}{/if}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
      <tfoot>
        <tr>
          <th scope="row">{t("cost.total")}</th>
          {#each TIERS as tier}
            <td class="num">
              {#if money.rates && cost.unit}<Money {...moneyIn(cost.totals[tier].value, unitOf("build_cost"), cost.unit)} />{:else}{cost.unit ? fmtBase(cost.totals[tier].value, cost) : "—"}{/if}
              {#if cost.totals[tier].missing}<span class="missing" title={t("cost.missingSlots")}>+{cost.totals[tier].missing}?</span>{/if}
            </td>
          {/each}
        </tr>
      </tfoot>
    </table>
    </div>
    <p class="source">
      {t("cost.source")}{#if cost.league}{" "}· {cost.league}{/if}
      · {t("cost.searches", { count: cost.searches })}
    </p>
  {/if}
</section>

<style>
  .cost {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  .note,
  .source {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 6px 0;
  }
  .link.craft {
    display: block;
    margin-top: 2px;
    font-size: var(--fs-2xs);
  }
  .note.stale {
    color: var(--accent);
  }
  .progress {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--accent);
  }
  .table-wrap {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-xs);
  }
  th,
  td {
    padding: 2px 3px;
    text-align: left;
    font-weight: 400;
    border-bottom: 1px solid var(--line);
  }
  thead th {
    color: var(--text-faint);
    font-size: var(--fs-2xs);
  }
  tfoot th,
  tfoot td {
    font-weight: 600;
    border-bottom: none;
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .slot {
    display: block;
    font-family: var(--font-display);
    font-size: var(--fs-2xs);
    font-weight: 700;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }
  th.rare { color: var(--r-rare); }
  th.unique { color: var(--r-unique); }
  th.magic { color: var(--r-magic); }
  td.failed,
  td.trade_disabled,
  td.pending {
    color: var(--text-faint);
  }
  .missing {
    font-size: var(--fs-2xs);
    font-weight: 400;
    color: var(--text-faint);
  }
</style>
