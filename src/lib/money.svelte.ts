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
import { DEFAULT_SETTINGS, SETTINGS_EVENT, type CurrencyRates, type Settings, type UnitPrefs, type UnitView } from "./types";

/** Units offered when poe2scout's rates are not loaded (amounts then stay in the base unit). */
export const FALLBACK_UNITS = ["Chaos Orb", "Exalted Orb", "Divine Orb"];

export const money = $state<{ rates: CurrencyRates | null; prefs: UnitPrefs; error: string | null }>({
  rates: null,
  prefs: DEFAULT_SETTINGS.currency_units,
  error: null,
});

let loading: Promise<void> | null = null;

/** Loads the units, their prices and the player's choices (once; `force` reloads the rates). */
export function loadMoney(force = false): Promise<void> {
  if (loading && !force) return loading;
  loading = Promise.all([
    invoke<CurrencyRates>("get_currency_rates")
      .then((r) => {
        money.rates = r;
        money.error = null;
      })
      .catch((e: unknown) => {
        money.error = String(e);
      }),
    invoke<UnitPrefs>("get_unit_prefs")
      .then((p) => (money.prefs = p))
      .catch((e: unknown) => console.warn("could not read the currency units", e)),
  ]).then(() => undefined);
  return loading;
}

if (typeof window !== "undefined") {
  // A new default unit saved in Settings applies to the views at once.
  window.addEventListener(SETTINGS_EVENT, (e) => {
    const settings = (e as CustomEvent<Settings>).detail;
    if (settings?.currency_units) money.prefs = settings.currency_units;
  });
}

/** The unit `view` shows money and takes budgets in. */
export function unitOf(view: UnitView): string {
  return money.prefs.views[view] ?? money.prefs.default_unit;
}

/** Remembers the unit picked in `view` (saved in settings.json). */
export async function setUnit(view: UnitView, unit: string) {
  money.prefs = { ...money.prefs, views: { ...money.prefs.views, [view]: unit } };
  try {
    money.prefs = await invoke<UnitPrefs>("set_view_unit", { view, unit });
  } catch (e) {
    console.warn("could not save the currency unit", e);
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

/**
 * An amount in the base currency (`baseUnit`, poe2scout's) shown in `unit`. Falls back to
 * the base currency when `unit` has no price, so a number is never shown in the wrong unit.
 */
export function fmtIn(base: number | null | undefined, unit: string, baseUnit: string | null = null): string {
  if (base === null || base === undefined || !Number.isFinite(base)) return "—";
  const from = baseUnit ?? money.rates?.unit ?? "Exalted Orb";
  const rate = unitValue(unit);
  if (unit !== from && rate && rate > 0 && (!money.rates || money.rates.unit === from)) {
    return `${fmtNum(base / rate)} ${short(unit)}`;
  }
  return `${fmtNum(base)} ${short(from)}`;
}
