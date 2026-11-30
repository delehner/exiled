<script lang="ts">
  // Wealth over time: the build's gear value (the last "Price this build" result,
  // recommended tier) and the currency the player holds, per snapshot.
  //
  // Policy (CLAUDE.md non-negotiables): there is no allowed way to read the stash (no
  // memory or screen reading; GGG's account stash OAuth needs an approved app, future
  // work), so the player types the counts. A snapshot is taken only on "Add snapshot": the
  // backend values the counts with poe2scout's rates (no trade search, no clipboard) and
  // keeps the snapshots locally (wealth.json, capped). The chart is a small SVG, no library.
  import { invoke } from "@tauri-apps/api/core";
  import { fmtNum, loadMoney, money, short, unitOf, unitValue } from "./money.svelte";
  import UnitSelect from "./UnitSelect.svelte";
  import type { WealthSnapshot, WealthView } from "./types";

  let { clickThrough, onopenbuild }: { clickThrough: boolean; onopenbuild: () => void } = $props();

  let data = $state<WealthView | null>(null);
  let counts = $state<Record<string, string>>({});
  let busy = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    loadMoney();
    invoke<WealthView>("get_wealth")
      .then((v) => {
        data = v;
        counts = Object.fromEntries(v.currencies.map((c) => [c, v.last_counts[c] ? String(v.last_counts[c]) : ""]));
      })
      .catch((e) => (error = String(e)));
  });

  const unit = $derived(unitOf("wealth"));

  // One chart per league (prices and stashes don't carry over): the current league by
  // default (poe2scout's, else the latest snapshot's), others from the selector.
  let leagueChoice = $state<string | null>(null);
  const leagues = $derived([...new Set((data?.snapshots ?? []).map((s) => s.league ?? ""))]);
  const league = $derived(leagueChoice ?? money.rates?.league ?? data?.snapshots.at(-1)?.league ?? "");
  const sameLeague = (a: string | null, b: string) => (a ?? "").toLowerCase() === b.toLowerCase();
  const snapshots = $derived((data?.snapshots ?? []).filter((s) => sameLeague(s.league, league)));

  /** Parsed counts; null when one is not a whole number ≥ 0. */
  const parsed = $derived.by(() => {
    const out: Record<string, number> = {};
    for (const [name, text] of Object.entries(counts)) {
      const t = text.trim();
      if (!t) continue;
      const n = Number(t);
      if (!Number.isInteger(n) || n < 0) return null;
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
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function remove(at: number) {
    try {
      data = await invoke<WealthView>("delete_wealth_snapshot", { at });
    } catch (e) {
      error = String(e);
    }
  }

  /** A snapshot value (in its own base unit) in the chosen unit: divines at that
   * snapshot's divine price, other units at today's rates; null when unknown. */
  function inUnit(v: number, s: WealthSnapshot): number | null {
    if (unit === s.unit) return v;
    if (unit === "Divine Orb" && s.divine_price) return v / s.divine_price;
    const rate = money.rates && money.rates.unit === s.unit ? unitValue(unit) : null;
    return rate ? v / rate : null;
  }

  const shownUnit = $derived(
    snapshots.length && snapshots.every((s) => inUnit(1, s) !== null) ? unit : (snapshots[0]?.unit ?? unit),
  );

  function val(v: number | null, s: WealthSnapshot): number | null {
    if (v === null) return null;
    return shownUnit === unit ? inUnit(v, s) : v;
  }

  const total = (s: WealthSnapshot) => s.currency + (s.gear ?? 0);

  // Chart geometry.
  const W = 320;
  const H = 140;
  const PAD = { l: 34, r: 6, t: 6, b: 16 };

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

  const date = (at: number) => new Date(at * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  const dateTime = (at: number) =>
    new Date(at * 1000).toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
  const fmt = (v: number | null) => (v === null ? "—" : `${fmtNum(v)} ${short(shownUnit)}`);
</script>

<section class="wealth" aria-labelledby="wealth-title">
  <h2 id="wealth-title">Wealth</h2>
  <p class="note">
    Gear is the last build price (recommended tier, from the Build view). Currency is what you type below, valued at
    poe2scout's prices when you add the snapshot. exiled can't read your stash: no automatic way is allowed (stash
    access needs an app approved by GGG).
  </p>

  <div class="bar">
    <UnitSelect view="wealth" />
    {#if leagues.length > 1 || (leagues.length === 1 && !sameLeague(leagues[0], league))}
      <label class="league">
        League
        <select value={league} onchange={(e) => (leagueChoice = e.currentTarget.value)}>
          {#each leagues.some((l) => sameLeague(l, league)) ? leagues : [league, ...leagues] as l (l)}<option value={l}>{l || "unknown"}</option>{/each}
        </select>
      </label>
    {/if}
    {#if shownUnit !== unit}<span class="note">No {short(unit)} price for every snapshot: shown in {short(shownUnit)}.</span>{/if}
  </div>

  {#if series}
    <svg viewBox="0 0 {W} {H}" role="img" aria-label="Wealth over time in {shownUnit}">
      <line x1={PAD.l} y1={H - PAD.b} x2={W - PAD.r} y2={H - PAD.b} class="axis" />
      <line x1={PAD.l} y1={PAD.t} x2={PAD.l} y2={H - PAD.b} class="axis" />
      <text x={PAD.l - 3} y={PAD.t + 8} class="label" text-anchor="end">{fmtNum(series.max)}</text>
      <text x={PAD.l - 3} y={H - PAD.b} class="label" text-anchor="end">0</text>
      <text x={PAD.l} y={H - 3} class="label">{date(series.t0)}</text>
      <text x={W - PAD.r} y={H - 3} class="label" text-anchor="end">{date(series.t1)}</text>
      <polyline points={series.gear} class="gear" />
      <polyline points={series.currency} class="currency" />
      <polyline points={series.total} class="total" />
      {#each series.dots as d, i (i)}<circle cx={d.x} cy={d.y} r="2" class="dot" />{/each}
    </svg>
    <p class="legend">
      <span class="k total">Total</span> <span class="k currency">Currency</span> <span class="k gear">Gear</span>
      · {short(shownUnit)}
    </p>
  {:else if data}
    <p class="note">
      No snapshots in {league || "this league"} yet. Type your currency and add one; add more over time to see the chart.
    </p>
  {/if}

  <form
    class="counts"
    onsubmit={(e) => {
      e.preventDefault();
      add();
    }}
  >
    {#each data?.currencies ?? [] as name (name)}
      <label>
        <span>{name}</span>
        <input type="text" inputmode="numeric" size="6" placeholder="0" bind:value={counts[name]} disabled={clickThrough} />
      </label>
    {/each}
    <div class="actions">
      <button class="primary" type="submit" disabled={busy || clickThrough || !parsed}>{busy ? "…" : "Add snapshot"}</button>
      <button type="button" class="link" onclick={onopenbuild}>Build price</button>
    </div>
    {#if !parsed}<p class="error">Counts are whole numbers (0 or more).</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </form>

  {#if snapshots.length}
    <table>
      <thead>
        <tr><th scope="col">When</th><th scope="col" class="num">Currency</th><th scope="col" class="num">Gear</th><th scope="col" class="num">Total</th><th></th></tr>
      </thead>
      <tbody>
        {#each [...snapshots].reverse().slice(0, 20) as s (s.at)}
          <tr>
            <td title={s.league ?? ""}>{dateTime(s.at)}</td>
            <td class="num" title={s.unpriced.length ? `No price: ${s.unpriced.join(", ")}` : ""}>
              {fmt(val(s.currency, s))}{#if s.unpriced.length}<span class="missing">+{s.unpriced.length}?</span>{/if}
            </td>
            <td class="num" title={s.gear === null ? "No build price when this was taken" : ""}>
              {fmt(val(s.gear, s))}{#if s.gear_missing}<span class="missing">+{s.gear_missing}?</span>{/if}
            </td>
            <td class="num">{fmt(val(total(s), s))}</td>
            <td><button class="link" onclick={() => remove(s.at)} aria-label="Delete the snapshot of {dateTime(s.at)}">×</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  h2 {
    margin: 0 0 4px;
    font-size: 14px;
    color: #c8a46a;
  }
  .note,
  .legend {
    margin: 4px 0;
    font-size: 11px;
    color: #9a9080;
  }
  .league {
    font-size: 11px;
    color: #9a9080;
  }
  .league select {
    font: inherit;
    color: #e8e2d6;
    background: #2a231a;
    border: 1px solid #5c4a32;
    border-radius: 4px;
  }
  .bar {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 6px 0;
  }
  svg {
    width: 100%;
    height: auto;
    background: #1a1510;
    border: 1px solid #2a231a;
    border-radius: 4px;
  }
  .axis {
    stroke: #3b2f1f;
  }
  .label {
    font-size: 8px;
    fill: #7d7466;
  }
  polyline {
    fill: none;
    stroke-width: 1.5;
  }
  polyline.total {
    stroke: #c8a46a;
  }
  polyline.currency {
    stroke: #6aa8e0;
  }
  polyline.gear {
    stroke: #8fc46a;
  }
  .dot {
    fill: #c8a46a;
  }
  .k::before {
    content: "■ ";
  }
  .k.total::before {
    color: #c8a46a;
  }
  .k.currency::before {
    color: #6aa8e0;
  }
  .k.gear::before {
    color: #8fc46a;
  }
  .counts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 2px 8px;
    margin: 8px 0;
  }
  .counts label {
    display: flex;
    justify-content: space-between;
    gap: 4px;
    font-size: 11px;
    color: #e8e2d6;
  }
  .counts input {
    width: 60px;
    font: inherit;
    color: #e8e2d6;
    background: #2a231a;
    border: 1px solid #5c4a32;
    border-radius: 4px;
    text-align: right;
  }
  .actions {
    grid-column: 1 / -1;
    display: flex;
    gap: 6px;
    margin-top: 4px;
  }
  button {
    padding: 2px 8px;
    font: inherit;
    font-size: 12px;
    color: #e8e2d6;
    background: #2a231a;
    border: 1px solid #5c4a32;
    border-radius: 4px;
    cursor: pointer;
  }
  button.primary,
  .link {
    color: #c8a46a;
    background: #3b2f1f;
  }
  .link {
    padding: 0 6px;
    font-size: 11px;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .error {
    grid-column: 1 / -1;
    margin: 4px 0;
    font-size: 11px;
    color: #e07a6a;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 11px;
  }
  th,
  td {
    padding: 2px 3px;
    text-align: left;
    font-weight: 400;
    border-bottom: 1px solid #2a231a;
  }
  thead th {
    color: #7d7466;
    font-size: 10px;
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .missing {
    font-size: 9px;
    color: #7d7466;
  }
</style>
