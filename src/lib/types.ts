// Mirrors the Rust types serialized by item_parser and pricing.

export type Rarity = "normal" | "magic" | "rare" | "unique" | "currency" | "gem" | "quest_item" | "other";

export interface ModLine {
  text: string;
  template: string;
}

export interface Modifier {
  kind: "implicit" | "prefix" | "suffix" | "unique" | "explicit" | "rune" | "enchant";
  name: string | null;
  tier: number | null;
  fractured: boolean;
  desecrated: boolean;
  lines: ModLine[];
}

export interface Item {
  item_class: string | null;
  rarity: Rarity;
  name: string | null;
  base_type: string;
  item_level: number | null;
  corrupted: boolean;
  unidentified: boolean;
  stack_size: { current: number; max: number } | null;
  modifiers: Modifier[];
}

export type QuoteSource = "poe2scout" | "trade";

export interface Quote {
  source: QuoteSource;
  source_url: string | null;
  league: string;
  value: number;
  unit: string;
  low: number | null;
  high: number | null;
  volume: number | null;
  skipped_mods: string[];
}

export interface Settings {
  trade_enabled: boolean;
  trade_range_pct: number;
}

export const DEFAULT_SETTINGS: Settings = { trade_enabled: false, trade_range_pct: 10 };

export const TRADE_RANGE_MIN = 1;
export const TRADE_RANGE_MAX = 50;

export type NoPriceReason = "trade_disabled" | (string & {});

export type CheckEvent =
  | { status: "parsed"; item: Item }
  | { status: "priced"; item: Item; quote: Quote }
  | { status: "no_price"; item: Item; reason: NoPriceReason }
  | { status: "not_an_item" };

// Mirrors `updater::UpdateStatus` (src-tauri/src/updater.rs).
export type UpdateStatus =
  | { status: "available"; version: string }
  | { status: "up_to_date" }
  | { status: "error"; message: string };

/** A global hotkey that could not be registered at startup (get_hotkey_issues). */
export interface HotkeyIssue {
  keys: string;
  action: string;
}
