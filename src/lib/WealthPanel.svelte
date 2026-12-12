<script lang="ts">
  import { formatDate, formatNumber, i18n, t } from "./i18n/index.svelte";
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
  //
  // Layout (change overlay-ia-personagem-hub, B.5/B.6): the scope (Liga / <active character>;
  // with no active character only Liga), the total with its unit and 7-day change, the trend,
  // the split by currency (only the ones held) and the equipment, and one primary button,
  // "Contar moedas", that opens the counts of the currencies held plus "Adicionar moeda".
  // Removing a currency from the counts or deleting a snapshot offers "Desfazer".
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { untrack } from "svelte";
  import { iconOf, loadMoney, money, setUnit, short, unitOf, unitValue } from "./moneyStore.svelte";
  import GameIcon from "./GameIcon.svelte";
  import Money from "./Money.svelte";
  import Hint from "./Hint.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { offerUndo } from "./undo.svelte";
  import { changeOver, currencySlices, donutArcs, type Slice } from "./wealth/summary";
  import { gameName } from "./i18n/gameNames.svelte";
  import { commandErrorText, errorCode } from "./i18n/errors";
  import type { WealthSnapshot, WealthView } from "./types";
  import NumberField from "./ui/NumberField.svelte";
  import { loadScope, saveScope, scopedSnapshots, type WealthScope } from "./wealthScope";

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
  /** The character view needs an active character: without one, only Liga exists. */
  const characterView = $derived(scope === "character" && !!active);
  /** The chosen view's snapshots: the character view has only the active profile's own gear,
   * nothing without one (never another profile's). */
  /** Snapshots deleted but still undoable: hidden here, removed when the undo toast ends. */
  let hidden = $state<number[]>([]);
  const snapshots = $derived(
    scopedSnapshots(
      (data?.snapshots ?? []).filter((s) => sameLeague(s.league, league) && !hidden.includes(s.at)),
      characterView ? "character" : "league",
      active,
    ),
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
      counting = false;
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
    } finally {
      hidden = hidden.filter((h) => h !== at);
    }
  }

  /** Deletes a snapshot with "Desfazer": hidden now, deleted when the toast ends (the backend
   * cannot bring a deleted snapshot back). */
  function deleteSnapshot(at: number) {
    hidden = [...hidden, at];
    offerUndo(t("wealth.deleted"), () => {
      hidden = hidden.filter((h) => h !== at);
    }, { icon: "trash-2", commit: () => remove(at) });
  }

  // "Contar moedas": the counts form, with only the currencies held (and those added now).
  let counting = $state(false);
  /** The form's rows: the currencies held when it opened, plus those added; fixed while typing
   * (a field emptied to retype keeps its row). */
  let held = $state<string[]>([]);
  const addable = $derived((data?.currencies ?? []).filter((c) => !held.includes(c)));
  let pick = $state("");
  function startCounting() {
    held = (data?.currencies ?? []).filter((c) => (counts[c] ?? 0) > 0);
    counting = true;
  }
  function addCurrency(name: string) {
    if (!name || held.includes(name)) return;
    held = [...held, name];
    pick = "";
  }
  /** Takes a currency out of the counts (to 0), with "Desfazer". */
  function removeCurrency(name: string) {
    const before = counts[name] ?? null;
    counts[name] = null;
    held = held.filter((c) => c !== name);
    offerUndo(t("wealth.removed", { name: gameName(name) }), () => {
      counts[name] = before;
      if (!held.includes(name)) held = [...held, name];
    }, { icon: "trash-2" });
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

  // The trend: the total of each snapshot, as a filled line (no axes: the numbers are above).
  const W = 320;
  const H = 64;
  const trend = $derived.by(() => {
    const snaps = snapshots;
    if (snaps.length < 2) return null;
    // A snapshot without the value (no gear price then) is left out, not drawn as 0.
    const pts = snaps.flatMap((s) => {
      const v = val(characterView ? s.gear : total(s), s);
      return v === null ? [] : [{ at: s.at, v }];
    });
    if (pts.length < 2) return null;
    const t0 = pts[0].at;
    const t1 = pts[pts.length - 1].at;
    const lo = Math.min(...pts.map((p) => p.v));
    const hi = Math.max(...pts.map((p) => p.v));
    const x = (at: number) => (t1 === t0 ? W / 2 : 2 + ((at - t0) / (t1 - t0)) * (W - 8));
    const y = (v: number) => (hi === lo ? H / 2 : H - 4 - ((v - lo) / (hi - lo)) * (H - 12));
    const line = pts.map((p) => `${x(p.at).toFixed(1)},${y(p.v).toFixed(1)}`).join(" ");
    const end = pts[pts.length - 1];
    return { line, area: `2,${H} ${line} ${x(end.at).toFixed(1)},${H}`, end: { x: x(end.at), y: y(end.v) }, t0, t1 };
  });

  const last = $derived(snapshots.at(-1) ?? null);
  /** The hero number: the latest total (Liga) or the character's gear (Personagem). */
  const hero = $derived(last ? val(characterView ? last.gear : total(last), last) : null);
  const change7d = $derived(changeOver(snapshots, (s) => val(characterView ? s.gear : total(s), s)));

  /** One unit of `name` in the snapshot's unit at today's rates of this league; null when unknown. */
  function rateIn(name: string, s: WealthSnapshot): number | null {
    if (name === s.unit) return 1;
    if (name === DIV && s.divine_price) return s.divine_price;
    const rates = money.rates && money.rates.unit === s.unit && sameLeague(money.rates.league, league) ? money.rates : null;
    return rates ? unitValue(name, rates) : null;
  }
  /** The donut: each currency held (else the currency as one part) and the equipment. */
  const slices = $derived.by((): Slice[] => {
    if (!last || characterView) return [];
    const parts = currencySlices(last, (n) => rateIn(n, last)) ?? (last.currency > 0 ? [{ name: "*", value: last.currency }] : []);
    const out = parts.map((p) => ({ name: p.name, value: val(p.value, last) ?? 0 }));
    if (last.gear !== null && last.gear > 0) out.push({ name: "", value: val(last.gear, last) ?? 0 });
    return out.filter((p) => p.value > 0);
  });
  const arcs = $derived(donutArcs(slices.map((p) => p.value)));
  const COLORS = ["var(--primary-strong)", "var(--secondary)", "var(--amber)", "var(--r-magic)", "var(--red)", "var(--text-muted)"];
  const colorOf = (p: Slice, i: number) => (p.name === "" ? "var(--good)" : COLORS[i % COLORS.length]);
  const sliceName = (p: Slice) => (p.name === "" ? t("wealth.equip") : p.name === "*" ? t("wealth.currency") : gameName(p.name));
  const num = (v: number) => formatNumber(v, { minimumFractionDigits: shownUnit === DIV ? 2 : 0, maximumFractionDigits: shownUnit === DIV ? 2 : 0 });

  const scopeLabel = $derived(characterView ? (active ?? "") : t("wealth.scopeLeague"));

  const dateTime = (at: number) =>
    formatDate(at * 1000, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
</script>

<section class="wealth" aria-label={t("wealth.title")}>
  {#if noLeague}
  <p class="note" role="alert">
    {t("error.no_league")} <Hint tip={t("settings.league.note")} />
    <button class="x-chip" onclick={onopensettings}>{t("app.openSettings")}</button>
  </p>
  {:else}
  <!-- With no active character only Liga exists: no toggle, the caption names the scope. -->
  {#if active}
    <div class="x-seg" role="group" aria-label={t("wealth.scope")}>
      <button type="button" aria-pressed={!characterView} data-testid="wealth-scope-league" onclick={() => setScope("league")}
        ><LucideIcon name="globe" size={18} />{t("wealth.scopeLeague")}</button
      >
      <button type="button" aria-pressed={characterView} data-testid="wealth-scope-character" title={t("wealth.scopeCharacter")} onclick={() => setScope("character")}
        ><LucideIcon name="user-round" size={18} /><span class="ell">{active}</span></button
      >
    </div>
  {/if}

  {#if last}
    <div class="total">
      <p class="x-cap cap">{t("wealth.totalOf", { scope: scopeLabel })}</p>
      <p class="hero" data-testid="wealth-total"><Money amount={hero} unit={shownUnit} fineDivines /></p>
      <div class="under">
        {#if change7d !== null}
          <span class="x-badge {change7d > 0 ? 'good' : change7d < 0 ? 'red' : ''}" data-testid="wealth-change">
            <LucideIcon name={change7d < 0 ? "trending-down" : "trending-up"} size={16} />
            {t("wealth.change7d", { value: (change7d > 0 ? "+" : "") + num(change7d) })}
          </span>
        {/if}
        <div class="unit" role="group" aria-label={t("wealth.unitToggle")}>
          {#each [EX, DIV] as u (u)}
            <button type="button" aria-pressed={shownUnit === u} title={gameName(u)} disabled={!rateOk} onclick={() => setUnit("wealth", u)}>
              <GameIcon url={iconOf(u)} alt="" size="20px">{#snippet fallback()}{""}{/snippet}</GameIcon>{short(u)}
            </button>
          {/each}
        </div>
        {#if !rateOk}
          <Hint tip={t("wealth.noRate", { league, unit: gameName(shownUnit) })} />
        {:else if converted}
          <Hint tip={t("wealth.convertedAt", { league })} />
        {/if}
      </div>
      {#if money.unitError}<p class="error" role="alert">{money.unitError}</p>{/if}
    </div>

    {#if trend}
      <svg class="trend" viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label={t("wealth.chart", { unit: gameName(shownUnit) })}>
        <defs>
          <linearGradient id="wealth-fill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="var(--primary)" stop-opacity="0.35" />
            <stop offset="1" stop-color="var(--primary)" stop-opacity="0" />
          </linearGradient>
        </defs>
        <polygon points={trend.area} fill="url(#wealth-fill)" />
        <polyline points={trend.line} class="line" />
        <circle cx={trend.end.x} cy={trend.end.y} r="3.5" class="end" />
      </svg>
    {/if}

    {#if slices.length}
      <div class="x-card split">
        <svg class="donut" viewBox="0 0 42 42" role="img" aria-label={t("wealth.byCurrency")}>
          <circle cx="21" cy="21" r="15.9155" class="hole" />
          {#each slices as p, i (p.name)}
            <circle
              cx="21"
              cy="21"
              r="15.9155"
              class="arc"
              stroke={colorOf(p, i)}
              stroke-dasharray="{arcs[i].length} {100 - arcs[i].length}"
              stroke-dashoffset={arcs[i].offset + 25}
            />
          {/each}
        </svg>
        <ul class="legend">
          {#each slices as p, i (p.name)}
            <li>
              <span class="sw" style:background={colorOf(p, i)}></span>
              {#if p.name === ""}<LucideIcon name="shirt" size={18} />{/if}
              <span class="nm" title={p.name === "" && gearNow?.missing ? t("wealth.gearMissing", { count: gearNow.missing }) : sliceName(p)}>{sliceName(p)}</span>
              <span class="v">{num(p.value)}</span>
            </li>
          {/each}
        </ul>
      </div>
      {#if last.unpriced.length}<p class="note">{t("wealth.noPrice", { names: last.unpriced.join(", ") })}</p>{/if}
    {/if}
  {:else if data && characterView}
    <p class="note">{t("wealth.characterEmpty", { name: active ?? "" })}</p>
  {:else if data}
    <p class="note">{t("wealth.emptyShort", { league: league || t("wealth.thisLeague") })} <Hint tip={t("wealth.empty", { league: league || t("wealth.thisLeague") })} /></p>
  {/if}

  {#if characterView}
    <p class="note">{t("wealth.characterStash")}</p>
  {:else if !counting}
    <button class="x-btn" type="button" data-testid="wealth-count" disabled={clickThrough || !data} onclick={startCounting}>
      <LucideIcon name="coins" size={22} />{t("wealth.count")}
    </button>
  {:else}
    <form
      class="x-card counts"
      onsubmit={(e) => {
        e.preventDefault();
        add();
      }}
    >
      <ul>
        {#each held as name (name)}
          <li>
            <GameIcon url={iconOf(name)} alt="" size="24px" />
            <span class="txt">
              <span class="nm" title={name}>{gameName(name)}</span>
              {#if data?.held[name]}<small class="age" title={dateTime(data.held[name].at)}>{t("wealth.updated", { age: ageOf(new Date(data.held[name].at * 1000).toISOString(), i18n.locale) ?? "" })}</small>{/if}
            </span>
            <NumberField min={0} max={MAX_COUNT} size={6} placeholder="0" aria-label={gameName(name)} bind:value={counts[name]} disabled={clickThrough} />
            <button class="ib" type="button" aria-label={t("wealth.removeCurrency", { name: gameName(name) })} title={t("wealth.removeCurrency", { name: gameName(name) })} onclick={() => removeCurrency(name)}
              ><LucideIcon name="x" size={18} /></button
            >
          </li>
        {/each}
      </ul>
      {#if addable.length}
        <label class="add">
          <LucideIcon name="plus" size={18} />
          <select bind:value={pick} onchange={() => addCurrency(pick)} aria-label={t("wealth.addCurrency")} data-testid="wealth-add-currency">
            <option value="">{t("wealth.addCurrency")}</option>
            {#each addable as c (c)}<option value={c}>{gameName(c)}</option>{/each}
          </select>
        </label>
      {/if}
      {#if !parsed}<p class="error">{t("wealth.countsError")}</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <button class="x-btn" type="submit" disabled={busy || clickThrough || !parsed}><LucideIcon name="check" size={22} />{busy ? "…" : t("wealth.save")}</button>
      <div class="row">
        <button class="x-chip" type="button" onclick={() => (counting = false)}>{t("common.cancel")}</button>
        <button class="x-chip" type="button" onclick={onopenbuild}><LucideIcon name="shirt" size={18} />{t("wealth.buildPrice")}</button>
      </div>
    </form>
  {/if}
  {#if !counting && error}<p class="error" role="alert">{error}</p>{/if}

  {#if snapshots.length}
    <details class="history">
      <summary>{t("wealth.history", { count: snapshots.length })}</summary>
      <ul>
        {#each [...snapshots].reverse().slice(0, 20) as s (s.at)}
          <li>
            <span class="when" title={s.league ?? ""}>{dateTime(s.at)}</span>
            <span class="v" title={s.unpriced.length ? t("wealth.noPrice", { names: s.unpriced.join(", ") }) : ""}
              ><Money amount={val(characterView ? s.gear : total(s), s)} unit={shownUnit} fineDivines /></span
            >
            {#if !characterView}
              <button class="ib" type="button" aria-label={t("wealth.delete", { date: dateTime(s.at) })} title={t("wealth.delete", { date: dateTime(s.at) })} data-testid="delete-snapshot" onclick={() => deleteSnapshot(s.at)}
                ><LucideIcon name="trash-2" size={18} /></button
              >
            {/if}
          </li>
        {/each}
      </ul>
    </details>
  {/if}
  {/if}
</section>

<style>
  .wealth {
    display: grid;
    gap: var(--gap-3);
    margin: 0 0 var(--gap-4);
    font-size: var(--fs-body);
  }
  .x-seg {
    margin: 0;
  }
  .ell {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-muted);
  }
  .error {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--red);
  }
  .total {
    display: grid;
    justify-items: center;
    gap: var(--gap-2);
    text-align: center;
  }
  .cap,
  .hero {
    margin: 0;
  }
  .hero {
    font-family: var(--font-display);
    font-size: var(--fs-num-xl);
    font-weight: 700;
    line-height: 1.05;
    color: var(--primary-strong);
    filter: var(--text-shadow-deep);
  }
  .under {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--gap-2);
  }
  .unit {
    display: flex;
    border: 1px solid var(--line-strong);
    border-radius: calc(var(--badge-h) / 2);
    overflow: hidden;
  }
  .unit button {
    gap: 4px;
    min-height: 32px;
    padding: 0 10px;
    font-family: var(--font-ui);
    font-size: var(--fs-secondary);
    font-weight: 400;
    color: var(--text-muted);
    background: none;
    border: 0;
    border-radius: 0;
  }
  .unit button[aria-pressed="true"] {
    color: var(--primary-strong);
    background: var(--gold-bg);
  }
  .trend {
    display: block;
    width: 100%;
    height: 64px;
  }
  .trend .line {
    fill: none;
    stroke: var(--primary-strong);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .trend .end {
    fill: var(--primary-strong);
  }
  .split {
    display: flex;
    align-items: center;
    gap: var(--gap-5);
    margin: 0;
  }
  .donut {
    flex: none;
    width: 132px;
    height: 132px;
  }
  .hole {
    fill: none;
    stroke: var(--surface-sunken);
    stroke-width: 6;
  }
  .arc {
    fill: none;
    stroke-width: 6;
  }
  .legend {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: var(--gap-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
  .sw {
    flex: none;
    width: 14px;
    height: 14px;
    border-radius: 3px;
  }
  .legend .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .v {
    font-weight: 700;
    color: var(--primary-strong);
    font-variant-numeric: tabular-nums;
  }
  .counts {
    display: grid;
    gap: var(--gap-3);
    margin: 0;
  }
  .counts ul,
  .history ul {
    display: grid;
    gap: var(--gap-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .counts li {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--tap);
  }
  .counts .txt {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .counts .nm {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .age {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .counts :global(input.num) {
    flex: none;
    width: 84px;
    min-height: 40px;
    font-size: var(--fs-body);
    text-align: right;
  }
  .ib {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-muted);
    background: none;
    border-color: transparent;
  }
  .add {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    color: var(--primary-strong);
  }
  .add select {
    flex: 1;
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
  }
  .row .x-chip {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .history {
    margin: 0;
    font-size: var(--fs-body);
  }
  .history summary {
    min-height: var(--tap);
    display: flex;
    align-items: center;
  }
  .history li {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    border-bottom: 1px solid var(--line-soft);
  }
  .when {
    flex: 1;
    color: var(--text-2);
  }
</style>
