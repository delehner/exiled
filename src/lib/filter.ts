// Loot filter types, mirroring src-tauri/src/filter.rs and crates/filter (serde shapes).
// Not in domain.ts: these are shell types, not the shared domain vocabulary.

export interface FolderStatus {
  confirmed: string | null;
  proposed: string | null;
  proposed_exists: boolean;
  confirmed_exists: boolean;
  can_save: boolean;
}

export type FolderChoice = "proposed" | "pick" | "clear";

export interface FilterFile {
  name: string;
  size: number;
  modified: number | null;
  too_large: boolean;
}

export interface NeverSinkFile {
  strictness: number;
  label: string;
  size: number;
  cached: boolean;
}

export interface NeverSinkStatus {
  version: string;
  license: string;
  repository: string;
  files: NeverSinkFile[];
}

export type FilterSource = { kind: "own"; name: string } | { kind: "neversink"; strictness: number };

/** `filter::Options`. */
export interface FilterOptions {
  highlight_bases: boolean;
  highlight_classes: boolean;
  price_tiers: boolean;
  hide_useless: boolean;
  min_item_level: boolean;
  color_blind: boolean;
  hide_from_area_level: number;
}

export const DEFAULT_FILTER_OPTIONS: FilterOptions = {
  highlight_bases: true,
  highlight_classes: true,
  price_tiers: true,
  hide_useless: false,
  min_item_level: false,
  color_blind: false,
  hide_from_area_level: 65,
};

export type FilterReason =
  | "build_bases"
  | "build_classes"
  | "price_top"
  | "price_mid"
  | "unique_top"
  | "unique_mid"
  | "hide_useless";

export type FilterWarningCode =
  | "no_build"
  | "no_prices"
  | "unknown_class"
  | "nothing_to_hide"
  | "dropped_bases"
  | "dropped_classes";

export interface FilterWarning {
  code: FilterWarningCode;
  detail: string | null;
  names: string[];
}

/** `filter_save` refusals the panel translates: `filter-save:<code>:<value>` from the shell. */
export type FilterSaveRefusal = { code: "unknown_name" | "malformed_line"; value: string };

export function parseSaveRefusal(message: string): FilterSaveRefusal | null {
  const m = /^filter-save:(unknown_name|malformed_line):([\s\S]*)$/.exec(message);
  return m ? { code: m[1] as FilterSaveRefusal["code"], value: m[2] } : null;
}

export interface GeneratedBlock {
  reason: FilterReason;
  text: string;
  entries: number;
}

export interface Generated {
  blocks: GeneratedBlock[];
  warnings: FilterWarning[];
  build_classes: string[];
  build_bases: string[];
  thresholds: { top: number; mid: number } | null;
}

export interface FilterInfo {
  version: string | null;
  kind: string | null;
  style: string | null;
  author: string | null;
  shows: number;
  hides: number;
  continues: number;
  imports: number;
}

export interface FilterPreview {
  base: { name: string; size: number; info: FilterInfo } | null;
  needs_download: boolean;
  generated: Generated;
  output_name: string | null;
  has_build: boolean;
  price_league: string | null;
}
