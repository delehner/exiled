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
  /** Trade: the filters the search used, editable for "Search again". Null for poe2scout. */
  filters: TradeFilters | null;
}

// Mirrors pricing::TradeFilters (crates/pricing/src/filters.rs).
export interface StatFilter {
  id: string;
  label: string;
  enabled: boolean;
  /** The item's value for this stat (summed for pseudo totals). */
  value: number | null;
  min: number | null;
  max: number | null;
}

export interface RangeFilter {
  enabled: boolean;
  min: number | null;
  max: number | null;
}

export interface ToggleFilter {
  enabled: boolean;
  value: boolean;
}

export type TradeRarity = "normal" | "nonunique";

export interface TradeFilters {
  stats: StatFilter[];
  item_level: RangeFilter;
  quality: RangeFilter;
  corrupted: ToggleFilter;
  /** Fixed by the item; not editable. */
  category: string | null;
  rarity: TradeRarity;
  base_type: string | null;
}

/** Error of the `search_again` command; `wait_secs` is set when rate-limited. */
export interface SearchError {
  message: NoPriceReason;
  wait_secs: number | null;
  /** The search ran and found nothing. */
  no_listings: boolean;
}

/** Mirrors pricing::EditableSearch: a trade search built for an item that got no price. */
export interface EditableSearch {
  filters: TradeFilters;
  skipped_mods: string[];
}

export interface Settings {
  trade_enabled: boolean;
  trade_range_pct: number;
  /** Read the game log (Client.txt) for level and zone. Off by default. */
  log_enabled: boolean;
  /** Client.txt set by the player; null = default Steam/standalone locations. */
  log_path: string | null;
}

export const DEFAULT_SETTINGS: Settings = {
  trade_enabled: false,
  trade_range_pct: 10,
  log_enabled: false,
  log_path: null,
};

/** What the game log says (`log_watcher::Progress`). */
export interface LogProgress {
  character: string | null;
  class: string | null;
  level: number | null;
  area: string | null;
  area_level: number | null;
}

export type WatchStatus =
  | { state: "reading" }
  | { state: "file_missing" }
  | { state: "error"; message: string };

/** `log-status` event / `get_log_status`. */
export type LogStatus =
  | { kind: "off" }
  | { kind: "not_found" }
  | { kind: "watching"; path: string; status: WatchStatus; progress: LogProgress };

export const TRADE_RANGE_MIN = 1;
export const TRADE_RANGE_MAX = 50;

export type NoPriceReason = "trade_disabled" | (string & {});

export type CheckEvent =
  | { status: "parsed"; item: Item }
  | { status: "priced"; item: Item; quote: Quote }
  | { status: "no_price"; item: Item; reason: NoPriceReason; search: EditableSearch | null }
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
