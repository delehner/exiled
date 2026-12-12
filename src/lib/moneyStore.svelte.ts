/**
 * Currency units for money and budgets (`pricing::units`, `src-tauri/src/money.rs`).
 *
 * Every amount from the backend is in poe2scout's base currency (exalted). Each view
 * shows money in the unit the player picked there (else the default from Settings) and
 * sends budgets with that unit; the backend converts them once, with the same poe2scout
 * rates, to the unit its planner works in. Reading the rates is a poe2scout request at
 * most (refreshed when stale), never a trade search.
 */
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n/index.svelte";
import { DEFAULT_SETTINGS, SETTINGS_EVENT, type CurrencyRates, type Settings, type UnitPrefs, type UnitView } from "./types";

/** Units offered when poe2scout's rates are not loaded (amounts then stay in the base unit). */
export const FALLBACK_UNITS = ["Chaos Orb", "Exalted Orb", "Divine Orb"];

export const money = $state<{
  rates: CurrencyRates | null;
  prefs: UnitPrefs;
  error: string | null;
  /** Shown by the unit pickers when a choice could not be saved. */
  unitError: string | null;
}>({
  rates: null,
  prefs: DEFAULT_SETTINGS.currency_units,
  error: null,
  unitError: null,
});

/** Rates older than this are read again (the backend refreshes poe2scout on its own clock). */
const RATES_TTL_MS = 10 * 60 * 1000;

let loading: Promise<void> | null = null;
let loadedAt = 0;
/** The league setting last seen (`null` = poe2scout's current; `undefined` = none yet). */
let loadedLeague: string | null | undefined;

/**
 * Loads the units, their prices and the player's choices. Reuses the last answer for
 * RATES_TTL_MS; a failure is never cached (the next call tries again); `force` reloads.
 */
export function loadMoney(force = false): Promise<void> {
  const fresh = money.rates !== null && Date.now() - loadedAt < RATES_TTL_MS;
  if (loading && !force && (fresh || loadedAt === 0)) return loading;
  const run: Promise<void> = Promise.all([
    invoke<CurrencyRates>("get_currency_rates").then((r) => {
      money.rates = r;
      money.error = null;
      loadedAt = Date.now();
    }),
    invoke<UnitPrefs>("get_unit_prefs").then((p) => {
      money.prefs = p;
    }),
  ])
    .then(() => undefined)
    .catch((e: unknown) => {
      money.error = String(e);
      // Not cached: the next view that asks tries again.
      if (loading === run) loading = null;
    });
  loading = run;
  return run;
}

if (typeof window !== "undefined") {
  // A new default unit saved in Settings applies to the views at once; another league
  // means other prices, so the rates are read again.
  window.addEventListener(SETTINGS_EVENT, (e) => {
    const settings = (e as CustomEvent<Settings>).detail;
    if (!settings) return;
    if (settings.currency_units) money.prefs = settings.currency_units;
    const league = settings.league ?? null;
    const changed = loadedLeague !== undefined && league !== loadedLeague;
    loadedLeague = league;
    // Also when the rates are of another league than the one just set (first save seen).
    const otherLeague = league !== null && money.rates !== null && money.rates.league.toLowerCase() !== league.toLowerCase();
    if (changed || otherLeague) loadMoney(true);
  });
}

/** The unit `view` shows money and takes budgets in. */
export function unitOf(view: UnitView): string {
  return money.prefs.views[view] ?? money.prefs.default_unit;
}

/** Remembers the unit picked in `view` (saved in settings.json). */
export async function setUnit(view: UnitView, unit: string) {
  const previous = money.prefs;
  money.prefs = { ...money.prefs, views: { ...money.prefs.views, [view]: unit } };
  money.unitError = null;
  try {
    money.prefs = await invoke<UnitPrefs>("set_view_unit", { view, unit });
  } catch (e) {
    // Back to what is saved, so the view never shows a unit it would not keep.
    money.prefs = previous;
    money.unitError = t("money.unitError", { error: String(e) });
  }
}

/** The units to offer: poe2scout's priced ones, else the three main ones. */
export function unitNames(): string[] {
  return money.rates?.units.map((u) => u.name) ?? FALLBACK_UNITS;
}

/** One `unit` in the base currency, at the current rates; null when unknown. */
export function unitValue(unit: string, rates: CurrencyRates | null = money.rates): number | null {
  if (!rates) return null;
  if (unit === rates.unit) return 1;
  if (unit === "Divine Orb" && rates.divine_price) return rates.divine_price;
  return rates.units.find((u) => u.name === unit)?.value ?? null;
}

const SHORT: Record<string, string> = {
  "Exalted Orb": "ex",
  "Divine Orb": "div",
  "Chaos Orb": "c",
  "Mirror of Kalandra": "mirror",
};

/** Short label of a unit ("ex", "div", "c"; other currencies by name). */
export function short(unit: string): string {
  return SHORT[unit] ?? unit;
}

export function fmtNum(n: number): string {
  const a = Math.abs(n);
  return a >= 100 ? n.toFixed(0) : a >= 1 ? n.toFixed(1) : n.toFixed(2);
}

/** Icon URL of a currency, unique or the base unit, from poe2scout's rates; `null` if none. */
export function iconOf(name: string): string | null {
  return money.rates?.icons[name] ?? null;
}

/**
 * An amount in the base currency (`baseUnit`, poe2scout's) in `unit`, for `Money`. Falls back
 * to the base currency when `unit` has no price, so a number is never shown in the wrong unit.
 */
export function moneyIn(
  base: number | null | undefined,
  unit: string,
  baseUnit: string | null = null,
): { amount: number | null; unit: string } {
  if (base === null || base === undefined || !Number.isFinite(base)) return { amount: null, unit };
  const from = baseUnit ?? money.rates?.unit ?? "Exalted Orb";
  const rate = unitValue(unit);
  if (unit !== from && rate && rate > 0 && (!money.rates || money.rates.unit === from)) {
    return { amount: base / rate, unit };
  }
  return { amount: base, unit: from };
}

/** `moneyIn` as text ("299 div"), for labels and attributes that cannot hold an icon. */
export function fmtIn(base: number | null | undefined, unit: string, baseUnit: string | null = null): string {
  const m = moneyIn(base, unit, baseUnit);
  return m.amount === null ? "—" : `${fmtNum(m.amount)} ${short(m.unit)}`;
}
