// "Recentes" of the Preço tab (change overlay-ia-personagem-hub, B.4): the last priced items,
// kept on this machine so a click reopens the stored result without a new search. Rust keeps
// only one `last_check`, so a reopened item shows its stored price and the actions that read
// `last_check` (filters, listings, craft, compare, use, the assistant) are off on it.
//
// Plain functions over a small store, so the rules are tested without the UI. Each item keeps
// the League setting it was priced under (`null` = poe2scout's current league): only the
// items of the league selected now are shown, the others stay until pushed out.
import type { CheckEvent } from "../types";

export type PricedCheck = Extract<CheckEvent, { status: "priced" }>;

export interface RecentItem {
  /** Same item = same key (rarity, names, item level, mod lines). */
  key: string;
  /** The League setting when it was priced, lowercased ("" = automatic, the current league). */
  league: string;
  /** Unix ms of the check. */
  at: number;
  check: PricedCheck;
}

/** Items shown in the list. */
export const RECENT_SHOWN = 8;
/** Items kept in all (all leagues). */
export const RECENT_KEPT = 16;

const KEY = "exiled.price.recent";

type Store = Pick<Storage, "getItem" | "setItem">;

function storage(): Store | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

/** The League setting as the list compares it. */
export function leagueKey(league: string | null | undefined): string {
  return (league ?? "").trim().toLowerCase();
}

/** The identity of a checked item: the same copy checked again replaces its older entry. */
export function recentKey(check: PricedCheck): string {
  const it = check.item;
  const mods = it.modifiers.flatMap((m) => m.lines.map((l) => l.text)).join("|");
  return [it.rarity, it.name ?? "", it.base_type, it.item_level ?? "", it.stack_size?.current ?? "", mods].join("§");
}

/** The list with `check` first (a same item is moved, not repeated), at most RECENT_KEPT. */
export function pushRecent(items: RecentItem[], check: PricedCheck, league: string | null, at: number): RecentItem[] {
  const key = recentKey(check);
  const entry: RecentItem = { key, league: leagueKey(league), at, check };
  return [entry, ...items.filter((i) => i.key !== key)].slice(0, RECENT_KEPT);
}

/** The items of the league selected now, newest first, at most RECENT_SHOWN. */
export function recentOf(items: RecentItem[], league: string | null): RecentItem[] {
  const k = leagueKey(league);
  return items.filter((i) => i.league === k).slice(0, RECENT_SHOWN);
}

function valid(v: unknown): v is RecentItem {
  if (!v || typeof v !== "object") return false;
  const r = v as Partial<RecentItem>;
  const c = r.check as Partial<PricedCheck> | undefined;
  return (
    typeof r.key === "string" &&
    typeof r.league === "string" &&
    typeof r.at === "number" &&
    !!c &&
    c.status === "priced" &&
    !!c.item &&
    typeof c.item.base_type === "string" &&
    Array.isArray(c.item.modifiers) &&
    !!c.quote &&
    typeof c.quote.value === "number" &&
    typeof c.quote.unit === "string"
  );
}

/** The saved list; empty when there is none or it cannot be read (bad entries are dropped). */
export function loadRecent(store: Store | null = storage()): RecentItem[] {
  try {
    const raw = store?.getItem(KEY);
    if (!raw) return [];
    const list = JSON.parse(raw);
    return Array.isArray(list) ? list.filter(valid).slice(0, RECENT_KEPT) : [];
  } catch {
    return [];
  }
}

export function saveRecent(items: RecentItem[], store: Store | null = storage()) {
  try {
    store?.setItem(KEY, JSON.stringify(items));
  } catch {
    // Not kept: the list still works this session.
  }
}
