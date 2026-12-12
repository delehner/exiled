<script lang="ts">
  import { formatDate, i18n, t } from "./i18n/index.svelte";
  import { ageOf } from "./listingText";
  // Wealth over time: what the equipped items are worth (per captured slot: the captured
  // gear's price run, else the F2 price of the item put there; never the build's target
  // price, change pricing-sanity) and the currency the player holds, per snapshot.
  //
  // Policy (CLAUDE.md non-negotiables): there is no allowed way to read the stash (no
  // memory or screen reading; GGG's account stash OAuth needs an approved app, future
  // work), so the player types the counts. A snapshot is taken only on "Add snapshot": the
  // backend values the counts with poe2scout's rates (no trade search, no clipboard) and
  // keeps the snapshots locally (wealth.json, capped). The chart is a small SVG, no library.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { untrack } from "svelte";
  import { fmtNum, iconOf, loadMoney, money, setUnit, short, unitOf, unitValue } from "./moneyStore.svelte";
  import GameIcon from "./GameIcon.svelte";
  import Money from "./Money.svelte";
  import BigNumber from "./BigNumber.svelte";
  import InfoTip from "./InfoTip.svelte";
  import Chip from "./ui/Chip.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Section from "./ui/Section.svelte";
  import Hint from "./Hint.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { commandErrorText, errorCode } from "./i18n/errors";
  import type { WealthSnapshot, WealthView } from "./types";
  import NumberField from "./ui/NumberField.svelte";
  import ConfirmAction from "./ui/ConfirmAction.svelte";
  import { loadScope, saveScope, scopedSnapshots, type WealthScope } from "./wealthScope";
  import { openPicker } from "./pickerState.svelte";

  /** The most of one currency a snapshot takes (the backend refuses more: wealth.rs). */
  const MAX_COUNT = 1_000_000_000;

  let {
    clickThrough,
    onopenbuild,
    onopensettings,
  }: { clickThrough: boolean; onopenbuild: () => void; onopensettings: () => void } = $props();

  let data = $state<WealthView | null>(null);
  let counts = $state<Record<string, number | null>>({});
  let busy = $state(false);
  let error = $state<string | null>(null);
  /** No league decidable (blank setting, no league listed): Wealth shows nothing else. */
  let noLeague = $state(false);
  /** "league" (stash + every character of the league) or "character" (the active profile's
   * own gear only); remembered (wealthScope.ts, change character-profiles). */
  let scope = $state<WealthScope>(loadScope());
  function setScope(s: WealthScope) {
    scope = s;
    saveScope(s);
  }

  /** Shows a command error; `no_league` turns the view into the "choose the league" line. */
  function fail(e: unknown) {
    if (errorCode(e) === "no_league") {
      noLeague = true;
      data = null;
      error = null;
    } else {
      error = commandErrorText(e);
    }
  }

  /** Numbers the loads: only the latest one's answer is shown (never an older profile's). */
  let loadSeq = 0;
  function load(prefill: boolean) {
    const mine = ++loadSeq;
    invoke<WealthView>("get_wealth")
      .then((v) => {
        if (mine !== loadSeq) return;
        data = v;
        noLeague = false;
        if (prefill) counts = Object.fromEntries(v.currencies.map((c) => [c, v.last_counts[c] || null]));
      })
      .catch((e) => {
        if (mine === loadSeq) fail(e);
      });
  }

  $effect(() => {
    // Once per mount: rates loading later must not prefill the counts again.
    const off = untrack(() => {
      loadMoney();
      load(true);
      // The active profile changed (picked, switched, neutral, league): the character view
      // follows it (the typed counts stay as they are).
      return listen("gear-changed", () => load(false));
    });
    return () => {
      off.then((f) => f());
    };
  });

  // Wealth switches between exalteds and divines only (the toggle by the total); the choice is
  // the view's unit preference (`set_view_unit`), and any other saved unit reads as exalteds.
  const EX = "Exalted Orb";
  const DIV = "Divine Orb";
  const unit = $derived(unitOf("wealth") === DIV ? DIV : EX);

  // One league only (prices and stashes don't carry over): the backend sends just the
  // league selected in Settings, so no other league's snapshots or counts reach here.
  const league = $derived(data?.league ?? "");
  const sameLeague = (a: string | null, b: string) => (a ?? "").toLowerCase() === b.toLowerCase();
  /** The active profile; null in the neutral state. */
  const active = $derived(data?.active ?? null);
  const characterView = $derived(scope === "character");
  /** The chosen view's snapshots: the character view has only the active profile's own gear,
   * nothing without one (never another profile's). */
  const snapshots = $derived(
    scopedSnapshots((data?.snapshots ?? []).filter((s) => sameLeague(s.league, league)), scope, active),
  );
  /** What the gear line says the gear is now: the league's, or the active profile's. */
  const gearNow = $derived(characterView ? (data?.active_gear ?? null) : (data?.gear ?? null));

  /** The counts to send: whole numbers from 0 to MAX_COUNT (NumberField never holds
   * anything else); null when one is somehow not, so "Add" stays off. */
  const parsed = $derived.by(() => {
    const out: Record<string, number> = {};
    for (const [name, n] of Object.entries(counts)) {
      if (n === null || n === undefined) continue;
      if (!Number.isInteger(n) || n < 0 || n > MAX_COUNT) return null;
      if (n > 0) out[name] = n;
    }
    return out;
  });

  async function add() {
    if (busy || clickThrough || !parsed) return;
    busy = true;
    error = null;
    try {
      data = await invoke<WealthView>("add_wealth_snapshot", { counts: parsed });
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  async function remove(at: number) {
    try {
      data = await invoke<WealthView>("delete_wealth_snapshot", { at });
    } catch (e) {
      fail(e);
    }
  }

  /** A snapshot value (in its own base unit) in `to`: divines at that snapshot's divine price
   * (same league), other units at today's rates of this league only; null when unknown. */
  function inUnit(v: number, s: WealthSnapshot, to: string = unit): number | null {
    if (to === s.unit) return v;
    if (to === DIV && s.divine_price) return v / s.divine_price;
    const rates = money.rates && money.rates.unit === s.unit && sameLeague(money.rates.league, league) ? money.rates : null;
    const rate = rates ? unitValue(to, rates) : null;
    return rate ? v / rate : null;
  }

  const convertible = (to: string) => snapshots.every((s) => inUnit(1, s, to) !== null);
  /** Both units have this league's rate for every snapshot: the toggle works. */
  const rateOk = $derived(convertible(EX) && convertible(DIV));
  const shownUnit = $derived(
    snapshots.length && convertible(unit) ? unit : (snapshots[0]?.unit ?? unit),
  );
  /** The total is shown in another unit than it was valued in. */
  const converted = $derived(snapshots.some((s) => s.unit !== shownUnit));

  function val(v: number | null, s: WealthSnapshot): number | null {
    if (v === null) return null;
    return shownUnit === unit ? inUnit(v, s) : v;
  }

  const total = (s: WealthSnapshot) => s.currency + (s.gear ?? 0);

  // Chart geometry.
  const W = 320;
  const H = 140;
  const PAD = { l: 6, r: 6, t: 6, b: 6 };

  const series = $derived.by(() => {
    const snaps = snapshots;
    if (!snaps.length) return null;
    const pts = snaps.map((s) => ({
      at: s.at,
      total: val(total(s), s) ?? 0,
      currency: val(s.currency, s) ?? 0,
      gear: s.gear === null ? null : (val(s.gear, s) ?? 0),
    }));
    const t0 = pts[0].at;
    const t1 = pts[pts.length - 1].at;
    const max = Math.max(...pts.map((p) => p.total), 1e-9);
    const x = (at: number) => (t1 === t0 ? PAD.l + (W - PAD.l - PAD.r) / 2 : PAD.l + ((at - t0) / (t1 - t0)) * (W - PAD.l - PAD.r));
    const y = (v: number) => H - PAD.b - (v / max) * (H - PAD.t - PAD.b);
    const line = (pick: (p: (typeof pts)[number]) => number | null) =>
      pts
        .filter((p) => pick(p) !== null)
        .map((p) => `${x(p.at).toFixed(1)},${y(pick(p) as number).toFixed(1)}`)
        .join(" ");
    return {
      max,
      t0,
      t1,
      total: line((p) => p.total),
      currency: line((p) => p.currency),
      gear: line((p) => p.gear),
      dots: pts.map((p) => ({ x: x(p.at), y: y(p.total) })),
    };
  });

  const last = $derived(snapshots.at(-1) ?? null);
  const prev = $derived(snapshots.length > 1 ? snapshots[snapshots.length - 2] : null);
  /** The three KPI tiles: the latest snapshot and how it moved since the one before. */
  const kpis = $derived.by(() => {
    if (!last) return [];
    if (characterView) {
      const label = t("wealth.characterGear", { name: active ?? "" });
      const cur = val(last.gear, last);
      const old = prev ? val(prev.gear, prev) : null;
      return [{ id: "gear", label, cur, old, diff: cur !== null && old !== null ? cur - old : null }];
    }
    const pick = [
      { id: "total", label: t("cost.total"), cur: val(total(last), last), old: prev ? val(total(prev), prev) : null },
      { id: "currency", label: t("wealth.currency"), cur: val(last.currency, last), old: prev ? val(prev.currency, prev) : null },
      { id: "gear", label: t("wealth.gear"), cur: val(last.gear, last), old: prev && prev.gear !== null ? val(prev.gear, prev) : null },
    ];
    return pick.map((k) => ({ ...k, diff: k.cur !== null && k.old !== null ? k.cur - k.old : null }));
  });

  const SCOPES: WealthScope[] = ["league", "character"];
  const scopeLabel = (s: WealthScope) => (s === "league" ? t("wealth.scopeLeague") : t("wealth.scopeCharacter"));

  const date = (at: number) => formatDate(at * 1000, { month: "short", day: "numeric" });
  const dateTime = (at: number) =>
    formatDate(at * 1000, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
</script>

<section class="wealth" aria-labelledby="wealth-title">
  <Section level={2} id="wealth-title" title={t("wealth.title")}>
    {#snippet info()}<InfoTip label={t("common.moreInfo")}><p>{t("wealth.intro")}</p><p>{t("wealth.scopeIntro")}</p></InfoTip>{/snippet}
  </Section>

  {#if noLeague}
  <p class="note" role="alert">
    {t("error.no_league")} <Hint tip={t("settings.league.note")} />
    <button class="link" onclick={onopensettings}>{t("app.openSettings")}</button>
  </p>
  {:else}
  <div class="scope chips" role="group" aria-label={t("wealth.scope")}>
    {#each SCOPES as s (s)}
      <button type="button" class:on={scope === s} aria-pressed={scope === s} data-testid="wealth-scope-{s}" onclick={() => setScope(s)}>{scopeLabel(s)}</button>
    {/each}
  </div>
  {#if characterView && data && !active}
    <p class="note" role="status" data-testid="wealth-character-none">
      {t("wealth.characterNone")}
      <button class="link" onclick={openPicker}>{t("app.char.switch")}</button>
    </p>
  {:else}
  {#if kpis.length}
    <div class="hero">
      <BigNumber label={kpis[0].label} win>
        <Money amount={kpis[0].cur} unit={shownUnit} fineDivines />
      </BigNumber>
      <div class="unit-pick">
        <div class="chips" role="group" aria-label={t("wealth.unitToggle")}>
          {#each [EX, DIV] as u (u)}
            <button
              type="button"
              class:on={shownUnit === u}
              aria-pressed={shownUnit === u}
              aria-label={gameName(u)}
              title={gameName(u)}
              disabled={!rateOk}
              onclick={() => setUnit("wealth", u)}
            >
              <GameIcon url={iconOf(u)} alt="" size="22px">{#snippet fallback()}{short(u)}{/snippet}</GameIcon>
            </button>
          {/each}
        </div>
        {#if !rateOk}
          <Hint tip={t("wealth.noRate", { league, unit: gameName(shownUnit) })} />
        {:else if converted}
          <Hint tip={t("wealth.convertedAt", { league })} />
        {/if}
      </div>
    </div>
    {#if money.unitError}<p class="error" role="alert">{money.unitError}</p>{/if}
    <div class="kpis">
      {#each kpis.slice(1) as k (k.id)}
        <BigNumber size="md" label={k.label}>
          <Money amount={k.cur} unit={shownUnit} fineDivines />
        </BigNumber>
      {/each}
    </div>
    <ul class="deltas" aria-label={t("wealth.sinceLast")}>
      {#each kpis as k (k.id)}
        {#if k.diff !== null}
          <li class:up={k.diff > 0} class:down={k.diff < 0}>
            <span class="dk">{k.label}</span>
            <span aria-hidden="true">{k.diff > 0 ? "▲" : k.diff < 0 ? "▼" : "="}</span>
            {k.diff > 0 ? "+" : ""}<Money amount={k.diff} unit={shownUnit} fineDivines />
          </li>
        {/if}
      {/each}
    </ul>
  {/if}

  {#if series}
    <div class="chart">
      <div class="yaxis" aria-hidden="true"><span>{fmtNum(series.max)}</span><span>0</span></div>
      <svg viewBox="0 0 {W} {H}" role="img" aria-label={t("wealth.chart", { unit: shownUnit })}>
        <line x1={PAD.l} y1={H - PAD.b} x2={W - PAD.r} y2={H - PAD.b} class="axis" />
        <line x1={PAD.l} y1={PAD.t} x2={PAD.l} y2={H - PAD.b} class="axis" />
        {#if !characterView}
          <polyline points={series.gear} class="gear" />
          <polyline points={series.currency} class="currency" />
        {/if}
        <polyline points={series.total} class="total" />
        {#each series.dots as d, i (i)}<circle cx={d.x} cy={d.y} r="2" class="dot" />{/each}
      </svg>
      <div class="xaxis" aria-hidden="true"><span>{date(series.t0)}</span><span>{date(series.t1)}</span></div>
    </div>
    <p class="legend">
      {#if characterView}
        <span class="k total">{t("wealth.characterGear", { name: active ?? "" })}</span>
      {:else}
        <span class="k total">{t("cost.total")}</span> <span class="k currency">{t("wealth.currency")}</span> <span class="k gear">{t("wealth.gear")}</span>
      {/if}
      · {short(shownUnit)}
    </p>
  {:else if data && characterView}
    <p class="note">{t("wealth.characterEmpty", { name: active ?? "" })}</p>
  {:else if data}
    <p class="note">
      {t("wealth.emptyShort", { league: league || t("wealth.thisLeague") })}
      <Hint tip={t("wealth.empty", { league: league || t("wealth.thisLeague") })} />
    </p>
  {/if}

  <p class="gear-line">
    <Chip tone="ok">{t("wealth.auto")}</Chip>
    {#if gearNow && gearNow.value !== null}
      {t(characterView ? "wealth.gearAuto" : "wealth.gearLeague", { value: fmtNum(gearNow.value), unit: short(gearNow.unit) })}
      {#if gearNow.missing}· {t("wealth.gearMissing", { count: gearNow.missing })}{/if}
    {:else}
      {t("wealth.gearNoneShort")} <Hint tip={t("wealth.gearNone")} />
    {/if}
  </p>

  {/if}

  {#if characterView}
    {#if active}<p class="note">{t("wealth.characterStash")}</p>{/if}
  {:else}
  <form
    class="counts"
    onsubmit={(e) => {
      e.preventDefault();
      add();
    }}
  >
    {#each data?.currencies ?? [] as name (name)}
      <label>
        <span class="name" title={name}>
          <GameIcon url={iconOf(name)} alt="" size="20px" />
          <span class="txt"><span class="nm">{name}</span>
          {#if data?.held[name]}<small class="age" title={dateTime(data.held[name].at)}>{t("wealth.updated", { age: ageOf(new Date(data.held[name].at * 1000).toISOString(), i18n.locale) ?? "" })}</small>{/if}</span>
        </span>
        <NumberField min={0} max={MAX_COUNT} size={6} placeholder="0" bind:value={counts[name]} disabled={clickThrough} />
      </label>
    {/each}
    <div class="actions">
      <button class="primary" type="submit" disabled={busy || clickThrough || !parsed}>{busy ? "…" : t("wealth.add")}</button>
      <IconAction icon="build" label={t("wealth.buildPrice")} onclick={onopenbuild} />
    </div>
    {#if !parsed}<p class="error">{t("wealth.countsError")}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </form>
  {/if}

  {#if snapshots.length}
    <details class="history">
    <summary>{t("wealth.history", { count: snapshots.length })}</summary>
    <div class="table-wrap">
    <table>
      <thead>
        <tr><th scope="col">{t("wealth.when")}</th>{#if !characterView}<th scope="col" class="num">{t("wealth.currency")}</th>{/if}<th scope="col" class="num">{t("wealth.gear")}</th>{#if !characterView}<th scope="col" class="num">{t("cost.total")}</th><th></th>{/if}</tr>
      </thead>
      <tbody>
        {#each [...snapshots].reverse().slice(0, 20) as s (s.at)}
          <tr>
            <td title={s.league ?? ""}>{dateTime(s.at)}</td>
            {#if !characterView}
            <td class="num" title={s.unpriced.length ? t("wealth.noPrice", { names: s.unpriced.join(", ") }) : ""}>
              <Money amount={val(s.currency, s)} unit={shownUnit} fineDivines />{#if s.unpriced.length}<span class="missing">+{s.unpriced.length}?</span>{/if}
            </td>
            {/if}
            <td class="num" title={s.gear === null ? t("wealth.noGearPrice") : ""}>
              <Money amount={val(s.gear, s)} unit={shownUnit} fineDivines />{#if s.gear_missing}<span class="missing">+{s.gear_missing}?</span>{/if}
            </td>
            {#if !characterView}
            <td class="num"><Money amount={val(total(s), s)} unit={shownUnit} fineDivines /></td>
            <td><ConfirmAction size={14} label={t("wealth.delete", { date: dateTime(s.at) })} testid="delete-snapshot" onconfirm={() => remove(s.at)} /></td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
    </div>
    </details>
  {/if}
  {/if}
</section>

<style>
  .note,
  .legend {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .hero {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: center;
    margin: var(--space-2) 0;
  }
  .hero :global(.num) {
    font-size: var(--fs-price);
  }
  .unit-pick {
    display: grid;
    gap: var(--space-1);
    justify-items: center;
  }
  .chips {
    display: flex;
    gap: 4px;
  }
  .scope {
    margin: var(--space-1) 0;
  }
  .chips button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 2.5rem;
    min-height: 2.25rem;
    padding: 2px 6px;
    font-size: var(--ui-detail-fs);
    border-radius: var(--ui-radius);
  }
  .chips button.on {
    background: var(--surface-active);
    border-color: var(--focus);
  }
  svg {
    width: 100%;
    height: auto;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .axis {
    stroke: var(--chip-bg);
  }
  .chart {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: var(--space-1);
  }
  .chart svg {
    grid-column: 2;
  }
  .yaxis {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    font-size: var(--fs-xs);
    color: var(--text-faint);
    text-align: right;
  }
  .xaxis {
    grid-column: 2;
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 var(--space-2);
    font-size: var(--fs-xs);
    color: var(--text-faint);
  }
  polyline {
    fill: none;
    stroke-width: 1.5;
  }
  polyline.total {
    stroke: var(--accent);
  }
  polyline.currency {
    stroke: var(--info);
    stroke-dasharray: 5 3;
  }
  polyline.gear {
    stroke: var(--success);
    stroke-dasharray: 1.5 3;
  }
  .kpis {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-2);
    margin: var(--space-2) 0;
  }
  .kpis :global(.big) {
    padding: var(--space-3) var(--space-1) var(--space-2);
  }
  .kpis :global(.num) {
    font-size: var(--fs-lg);
  }
  .deltas {
    display: flex;
    flex-wrap: wrap;
    gap: 2px var(--space-3);
    margin: 0 0 var(--space-2);
    padding: 0;
    list-style: none;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .deltas .up {
    color: var(--success);
  }
  .deltas .down {
    color: var(--danger);
  }
  .dk {
    color: var(--text-muted);
  }
  .dot {
    fill: var(--accent);
  }
  .k::before {
    content: "■ ";
  }
  .k.total::before {
    color: var(--accent);
  }
  .k.currency::before {
    color: var(--info);
  }
  .k.gear::before {
    color: var(--success);
  }
  .counts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: var(--ui-stack) var(--ui-gap);
    margin: 8px 0;
  }
  .counts label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding: var(--ui-pad-y) var(--ui-pad-x);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
    font-size: var(--ui-detail-fs);
    color: var(--ui-title);
  }
  .counts .name {
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .counts .txt {
    min-width: 0;
    display: grid;
  }
  .counts .nm {
    min-width: 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: break-word;
  }
  .counts :global(input.num) {
    flex: none;
    box-sizing: border-box;
    width: 64px;
    font: inherit;
    color: var(--text);
    background: var(--surface-sunken);
    border: 1px solid var(--ui-border);
    border-radius: var(--radius-sm);
    text-align: right;
  }
  .actions {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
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
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .missing {
    font-size: var(--fs-2xs);
    color: var(--text-faint);
  }
  .age {
    display: block;
    font-size: var(--ui-detail-fs);
    color: var(--ui-detail);
  }
  .gear-line {
    margin: var(--space-2) 0;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }

</style>
