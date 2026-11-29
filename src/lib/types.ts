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

export interface Quote {
  source: string;
  source_url: string | null;
  league: string;
  value: number;
  unit: string;
  low: number | null;
  high: number | null;
  volume: number | null;
}

export type CheckEvent =
  | { status: "parsed"; item: Item }
  | { status: "priced"; item: Item; quote: Quote }
  | { status: "no_price"; item: Item; reason: string }
  | { status: "not_an_item" };
