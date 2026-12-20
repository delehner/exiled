import type { RustText } from "./i18n/text";
import type { MessageKey } from "./i18n/locales/en";
import type { ErrorCode } from "./i18n/errors";
// Mirrors the Rust types serialized by item_parser and pricing.

import type { GuidePrompt } from "./activeGuide";
import type { GearTrend, GearVerdict, TelemetryConsent, TelemetryDataType, TelemetryState, WeightsOrigin } from "./domain";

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
  /** `Key: value` lines of the property sections (rune effects, gem stats). */
  properties?: { name: string; value: string; augmented: boolean }[];
  /** Level of a skill gem. */
  gem_level?: number | null;
  /** Quality in percent. */
  quality?: number | null;
  /** Game client language of the copied text (item_parser::ClientLanguage); names are in English where known. */
  language: ClientLanguage;
}

/** Mirrors `item_parser::ClientLanguage`: languages of the game client whose item text exiled reads. */
export type ClientLanguage = "en" | "pt-BR" | "es" | "ru" | "ja" | "ko" | "zh-CN";
/** Client languages offered in "Game client language" (zh-CN is Tencent's client, not supported). */
export const GAME_LANGUAGES: ClientLanguage[] = ["en", "pt-BR", "es", "ru", "ja", "ko"];

/** `pin` = a price the player typed; `poe.ninja` = exchange data for stackables. */
export type QuoteSource = "poe2scout" | "trade" | "poe.ninja" | "pin";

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
  /** Item icon URL on GGG's CDN (trade or poe2scout), fetched through `get_icon`. */
  icon: string | null;
  /** Unix seconds the price was fetched (poe.ninja quotes). */
  fetched_at: number | null;
  /** A stackable shown from poe2scout because poe.ninja could not be reached. */
  ninja_unreachable: boolean;
  /** poe.ninja quotes: the item's own Exalted Orb pair, or its divine price at the divine rate; null for the Divine and Exalted Orbs (the rate itself). */
  ninja_pair: "exalted" | "divine" | null;
}

/** `pricing::PricePin`: a price the player typed for an item in a league. */
export interface PricePin {
  league: string;
  name: string;
  value: number;
  unit: string;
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

export type TradeRarity = "normal" | "magic" | "nonunique" | "unique";

export interface TradeFilters {
  stats: StatFilter[];
  item_level: RangeFilter;
  quality: RangeFilter;
  /** Character level requirement; set (max) only by the guide's gear progression search. */
  required_level?: RangeFilter;
  corrupted: ToggleFilter;
  /** Fixed by the item; not editable. */
  category: string | null;
  rarity: TradeRarity;
  base_type: string | null;
  /** Unique name (uniques only); fixed by the item. */
  name?: string | null;
}

/** Error of the `search_again` command; `wait_secs` is set when rate-limited. */
export interface SearchError {
  message: NoPriceReason;
  /** `message` as a code for the overlay's language (pricing::ErrorCode). */
  code: ErrorCode | null;
  wait_secs: number | null;
  /** The search ran and found nothing. */
  no_listings: boolean;
}

/** `SearchError.message` when the listings of a search left the memory of the app. */
export const LISTINGS_EXPIRED = "listings_expired";

/** `pricing::TradeListing`: one listing the trade search returned. */
export interface TradeListing {
  id: string;
  amount: number;
  /** Trade currency id (e.g. "divine"). */
  currency: string;
  /** Full currency name when it is a known one (e.g. "Divine Orb"). */
  currency_name: string | null;
  /** When it was listed (UTC, ISO 8601); null when the API did not say. */
  indexed: string | null;
  /** Null when the API gave none (it sends nothing for an offline seller). */
  seller_status: "online" | "afk" | null;
  item_level: number | null;
  mods: { kind: "enchant" | "implicit" | "fractured" | "explicit" | "crafted" | "rune"; text: string }[];
  /** Whether "Copy whisper" has a text to copy. */
  can_whisper: boolean;
  /** Instant buyout (merchant tab): "Travel to Hideout" on the trade site. */
  instant_buyout: boolean;
}

/** `pricing::ListingsPage`: the listings of a search so far, cheapest first. */
export interface ListingsPage {
  league: string;
  search_id: string;
  total: number;
  listings: TradeListing[];
  has_more: boolean;
  url: string;
  filters: TradeFilters | null;
  skipped_mods: string[];
}

/** `wealth::WealthTarget`: the copied item as a Wealth currency. */
export interface WealthTarget {
  currency: string;
  stack: number;
  held: HeldCount | null;
  /** The price check the target is for. */
  check_id: number;
}

/** `pricing::HeldCount`: a count set in Wealth and when (Unix seconds). */
export interface HeldCount {
  count: number;
  at: number;
}

/** `wealth::StackApplied`: a count set from a copied stack, with what it was before (undo). */
export interface StackApplied {
  /** Which count Undo puts back; only the latest one can be undone. */
  id: number;
  /** The price check it was applied for. */
  check_id: number;
  currency: string;
  stack: number;
  previous: HeldCount | null;
  now: HeldCount;
  add: boolean;
}

/** Mirrors pricing::ItemSearch: a trade search built for an item that got no price. */
export interface ItemSearch {
  filters: TradeFilters;
  skipped_mods: string[];
}

// Mirrors hotkey::Hotkeys (crates/hotkey). null = hotkey off.
export interface Hotkeys {
  price_check: string | null;
  toggle_overlay: string | null;
  click_through: string | null;
  /** Only registered while `Settings.vendor_hotkey` is on. */
  vendor_search: string | null;
  /** Shows or hides the equipped items' values (change gear-equipped-only). */
  gear_values: string | null;
  /** Shows the zone guide for the place the player is in, or hides it (change guide-window). */
  zone_guide: string | null;
  /** Shows the overlay with the character picker open (change character-profiles). */
  pick_character: string | null;
}

export type HotkeyAction = keyof Hotkeys;

export const HOTKEY_ACTIONS: { action: HotkeyAction; label: MessageKey }[] = [
  { action: "price_check", label: "hotkey.label.priceCheck" },
  { action: "toggle_overlay", label: "hotkey.label.toggleOverlay" },
  { action: "click_through", label: "hotkey.label.clickThrough" },
  { action: "gear_values", label: "hotkey.label.gearValues" },
  { action: "zone_guide", label: "hotkey.label.zoneGuide" },
  { action: "pick_character", label: "hotkey.label.pickCharacter" },
];

export const DEFAULT_HOTKEYS: Hotkeys = {
  price_check: "F2",
  toggle_overlay: "F3",
  click_through: "F4",
  vendor_search: "F6",
  gear_values: "F10",
  zone_guide: "F7",
  pick_character: "Shift+F3",
};

/** Mirrors hotkey::Problem. */
export interface HotkeyProblem {
  action: HotkeyAction;
  level: "error" | "warning";
  message: string;
}

/** Result of the `check_hotkeys` command (hotkey::Checked). */
export interface HotkeyCheck {
  hotkeys: Hotkeys;
  problems: HotkeyProblem[];
}

/** `domain::inventory::Calibration`. */
export interface InventoryCalibration {
  client_width: number;
  client_height: number;
  first: [number, number];
  last: [number, number];
}

/** `settings::F2Opens`. */
export type F2Opens = "mini" | "overlay";

export interface Settings {
  trade_enabled: boolean;
  trade_range_pct: number;
  /** Read the game log (Client.txt) for level and zone. Off by default. */
  log_enabled: boolean;
  /** Client.txt set by the player; null = default Steam/standalone locations. */
  log_path: string | null;
  /** The price-check hotkey sends one Ctrl+C to the game first (ADR 0007). On by default. */
  copy_item: boolean;
  /** The one-time "Copy the item for me is on" notice was dismissed. */
  copy_item_notice_seen: boolean;
  /** "When I press the price-check hotkey": by default the key only selects the item; each of these adds one action. All off by default. */
  hotkey_check_price: boolean;
  hotkey_show_listings: boolean;
  hotkey_update_wealth: boolean;
  /** A copied stack is added to the Wealth count instead of replacing it. */
  wealth_add_stacks: boolean;
  /** "Vendor search hotkey": one press fills the game's search box (Ctrl+F, Ctrl+A, Ctrl+V once). Off by default. */
  vendor_hotkey: boolean;
  /** What the price-check hotkey opens: the mini HUD's badge (default) or the full overlay. */
  f2_opens: F2Opens;
  /** "Inventory icons": arrows and prices on the remembered inventory cells (on by default). */
  inventory_icons: boolean;
  /** The equipped items' values show; only their hotkey changes it. */
  show_gear_values: boolean;
  /** "Active guide": short prompts in the mini HUD from the game log (on by default, each category too). */
  active_guide: ActiveGuideSettings;
  /** The zone guide window (change guide-window); only its own controls change it. */
  guide_window: GuideWindowSettings;
  /** The game's inventory key, observed only (default `I`). */
  inventory_key: string;
  /** Calibrations per game client size; only the calibration commands change them. */
  inventory_calibration: InventoryCalibration[];
  hotkeys: Hotkeys;
  /** Defaults version the hotkeys were saved under (hotkey::DEFAULTS_VERSION). */
  hotkey_defaults_version: number;
  /** `settings::DEFAULTS_VERSION` the file was saved under (1 = 1.0.2: log and price check on). */
  defaults_version: number;
  /** League to price in; null = poe2scout's current league. */
  league: string | null;
  /** The assistant's AI provider (BYOK; the key is in the OS keyring, never here). */
  assistant_provider: AssistantProvider;
  /** Model id sent to the provider. */
  assistant_model: string;
  /** "Let the assistant search trade": one search per message, only with trade on. Off by default. */
  assistant_trade: boolean;
  /** "Share level and zone with the AI provider": only with the game log on. Off by default. */
  assistant_share_progress: boolean;
  /** "Share passive changes with the AI provider": its own opt-in, only with the game log on. Off by default. */
  assistant_share_passives: boolean;
  /** Crafting telemetry consent. Off by default; only the telemetry commands change it. */
  telemetry: TelemetryConsent;
  /** UI scale of the overlay in percent (UI_SCALE_MIN..=UI_SCALE_MAX). */
  ui_scale_pct: number;
  /** Text size in percent, one of TEXT_SIZES (settings::TEXT_SIZES). */
  text_size_pct: number;
  /** Where the overlay was left (physical px); saved by the app, never by the settings panel. */
  window: WindowGeometry | null;
  /** Show the launcher button. On by default. */
  launcher_enabled: boolean;
  /** Where the launcher was left; saved by the app. */
  launcher_position: WindowGeometry | null;
  /** Start with Windows, in the tray, and follow Path of Exile 2. On by default. */
  start_with_windows: boolean;
  /** Currency units: the global default (here) and the last unit per view (saved by the views). */
  currency_units: UnitPrefs;
  /** Overlay language (BCP 47); null = the system's, English when it is not translated. */
  ui_language: string | null;
  /** Game client language for item text; null = auto. */
  game_language: ClientLanguage | null;
  /** The loot filter's folder and flags; changed only by the filter commands. */
  loot_filter: { folder: string | null; import_mode: boolean };
}

/** Mirrors `settings::AssistantProvider`. */
export type AssistantProvider = "anthropic";

/** A league of the picker (`get_leagues`): the trade site's leagues merged with poe.ninja's
 * and poe2scout's running ones; Standard and Hardcore last. Any other name can be typed. */
export interface LeagueInfo {
  name: string;
  /** The league prices are of while the setting is blank: one whenever a league is listed
   * (the trade site's newest when two run at once). */
  current: boolean;
}

/** `get_leagues`: the picker's list, and the league set in Settings that the trade site no
 * longer lists (it ended; the setting went back to the current league). */
export interface LeagueList {
  leagues: LeagueInfo[];
  ended: string | null;
}

export const DEFAULT_SETTINGS: Settings = {
  trade_enabled: true,
  trade_range_pct: 10,
  log_enabled: true,
  log_path: null,
  league: null,
  copy_item: true,
  copy_item_notice_seen: false,
  hotkey_check_price: true,
  hotkey_show_listings: false,
  hotkey_update_wealth: false,
  wealth_add_stacks: false,
  vendor_hotkey: false,
  f2_opens: "mini",
  inventory_icons: true,
  show_gear_values: true,
  active_guide: { enabled: true, zone: true, level: true, reminders: true, maps: true, cooldown_secs: 90 },
  guide_window: { layout: "horizontal", horizontal: null, vertical: null, vertical_height: null },
  inventory_key: "I",
  inventory_calibration: [],
  hotkeys: { ...DEFAULT_HOTKEYS },
  hotkey_defaults_version: 2,
  defaults_version: 1,
  assistant_provider: "anthropic",
  assistant_model: "claude-sonnet-5-5",
  assistant_trade: false,
  assistant_share_progress: false,
  assistant_share_passives: false,
  telemetry: { enabled: false, accepted_version: null, data_types: [], accepted_at: null, install_id: null },
  ui_scale_pct: 100,
  text_size_pct: 100,
  window: null,
  launcher_enabled: true,
  launcher_position: null,
  start_with_windows: true,
  currency_units: { default_unit: "Divine Orb", views: { craft: "Exalted Orb" } },
  ui_language: null,
  game_language: null,
  loot_filter: { folder: null, import_mode: false },
};

/** Mirrors `settings::WindowGeometry` (src-tauri/src/settings.rs): physical pixels. */
export interface WindowGeometry {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** UI scale choices in the settings (percent), within settings::UI_SCALE_MIN..=UI_SCALE_MAX. */
export const UI_SCALES = [90, 100, 110, 125, 135, 150] as const;

/** Text size choices in the settings (percent), same as settings::TEXT_SIZES. */
export const TEXT_SIZES = [90, 100, 115, 130] as const;

/** `get_telemetry` and the `telemetry-status` event (`src-tauri/src/telemetry.rs`). */
export interface TelemetryStatus {
  state: TelemetryState;
  /** Terms version this app ships: the one the terms screen shows and accepts. */
  terms_version: number;
  /** The toggles of the terms screen. */
  offered_data_types: TelemetryDataType[];
  /** What the player accepted (empty unless the state is `on`). */
  data_types: TelemetryDataType[];
  accepted_at: string | null;
  /** A deletion can be requested. */
  has_install_id: boolean;
  /** The pseudonymous installation ID (in use, or the one that would be made), shown in the terms. */
  install_id: string | null;
  queued: number;
  queued_events: number;
  last_sent_at: string | null;
  last_error: string | null;
  weights_origin: WeightsOrigin;
}

/** One line of "Ver dados enviados" (`get_telemetry_events`): what was queued, as the JSON that is sent. */
export interface TelemetryAuditLine {
  kind: "usage" | "gameplay" | "craft";
  at: number | null;
  json: string;
}

/** `get_telemetry_events`: the batch envelope once, then the newest of `total` waiting items. */
export interface TelemetryAuditView {
  envelope: string;
  total: number;
  lines: TelemetryAuditLine[];
}

/** What the game log says (`log_watcher::Progress`). */
export interface LogProgress {
  character: string | null;
  class: string | null;
  level: number | null;
  area: string | null;
  area_level: number | null;
  /** Logins / character select screens the log showed; a change = another character. */
  switches: number;
  /** Class and level set by hand in the overlay (the log does not know the character). */
  manual: boolean;
  /** How the character was found (change character-from-log); null while unknown. */
  source: "level_up" | "death" | "picked" | "confirmed" | "zone" | null;
  /** A level-up that may be a party member's: the overlay asks "Is X you?" once. */
  confirm: { name: string; class: string; level: number } | null;
  /** A login was seen and nobody confirmed or picked since: the neutral "which character?" state. */
  unsure?: boolean;
  /** A known character the login's first zone points at: the picker's first option, never active. */
  suggestion?: string | null;
  /** The login's first area is at area level 1: probably a new character. */
  hint?: "fresh_start" | null;
  /** The login's first zone recognized nobody: the game shows "Which character?" (change auto-reconfirm-character). */
  ask?: boolean;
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
  /** Copied and parsed. `pricing`: "Check price" ran with the press (automatic); else the item waits for the player's choice. */
  | { status: "parsed"; item: Item; pricing: boolean; stored?: boolean; gear?: GearNote }
  | { status: "priced"; item: Item; quote: Quote; base_price?: Quote }
  | { status: "no_price"; item: Item; reason: NoPriceReason; code: ErrorCode | null; search: ItemSearch | null; base_price?: Quote }
  | { status: "not_an_item" }
  /** Item text from Tencent's client (mainland China), which exiled cannot price. */
  | { status: "unsupported_language"; language: ClientLanguage }
  /** Item text in another language whose dictionary could not be loaded. */
  | { status: "unknown_language" };

// Mirrors `updater::UpdateStatus` (src-tauri/src/updater.rs).
export type UpdateStatus =
  | { status: "available"; version: string }
  | { status: "up_to_date" }
  | { status: "error"; message: string };

/** A global hotkey that could not be registered (get_hotkey_issues, `hotkey-issues` event). */
export interface HotkeyIssue {
  keys: string;
  action: string;
}

/** Window event (CustomEvent<Settings>) the settings panel sends after a successful save. */
export const SETTINGS_EVENT = "exiled:settings";

/** Mirrors `builds::PriceState` (src-tauri/src/builds.rs). */
export interface BuildPriceState {
  running: boolean;
  /** The set the run prices. */
  set: "build" | "gear";
  cancelling: boolean;
  progress: BuildProgress | null;
}

// Mirrors build::BuildSummary (crates/build/src/summary.rs).
export interface SkillGroupSummary {
  label: string | null;
  slot: string | null;
  enabled: boolean;
  main: boolean;
  skills: string[];
  supports: string[];
}

export interface EquippedItem {
  /** PoB slot names, canonical first (e.g. ["Weapon 1", "Weapon 1 Swap"]). */
  slots: string[];
  item_id: number;
  name: string;
  item: Item | null;
}

/** Guided gear capture (`gear.rs`, `domain::capture`). */
export type StepState = "pending" | "current" | "captured" | "skipped" | "empty";

export interface CaptureStep {
  slot: string;
  state: StepState;
  item: string | null;
  rarity: string | null;
}

export interface CaptureSession {
  character: { name: string; class: string };
  steps: CaptureStep[];
  current: string | null;
  mismatch: { slot: string; item: string; item_class: string | null } | null;
  done: boolean;
  /** A recapture of one slot (it finishes by itself). */
  single: boolean;
}

export interface GearCharacter {
  name: string;
  class: string;
  level: number | null;
  /** The league the profile plays in (null: unknown, from before profiles). */
  league?: string | null;
  /** The profile has its own build. */
  has_build?: boolean;
  updated_at: number;
  slots: { slot: string; captured_at: number }[];
  empty: string[];
}

export interface GearInfo {
  /** The active profile of the current league; null = no character (the neutral state). */
  active: string | null;
  /** The profiles of the current league (change character-profiles). */
  characters: GearCharacter[];
  /** The app's current league (the profiles' scope). */
  league?: string | null;
  /** Profiles from before profiles, with no league: picking one adopts it. */
  unplaced?: GearCharacter[];
  /** The log saw a login and nobody was confirmed or picked since. */
  unsure?: boolean;
  session: CaptureSession | null;
  /** The character the game log names now. */
  log_character: { name: string; class: string } | null;
  /** The class the log or the hand-set picker shows while no character is named. */
  log_class: string | null;
  /** The build has an imported Path of Building code. */
  has_code: boolean;
  /** Seconds since the Unix epoch. */
  now: number;
}

export interface BuildSummary {
  /** The profile this build belongs to (change character-profiles); rendered only for the active one. */
  owner?: string | null;
  /** The league of that profile: rendered only in the app's league (R-LOG-006). */
  league?: string | null;
  class_name: string | null;
  ascendancy: string | null;
  level: number | null;
  main_skill: string | null;
  skill_groups: SkillGroupSummary[];
  equipment: EquippedItem[];
}

// Mirrors pricing::BuildCost (crates/pricing/src/build_cost.rs).
export type Tier = "budget" | "recommended" | "ideal";

export const TIERS: Tier[] = ["budget", "recommended", "ideal"];

export interface PerTier<T> {
  budget: T;
  recommended: T;
  ideal: T;
}

export type TierOutcome =
  | {
      status: "priced";
      value: number;
      unit: string;
      /** `value` in BuildCost.unit; null when it can't be converted. */
      base: number | null;
      listings: number | null;
      url: string | null;
      /** When the price was fetched (Unix seconds); null in results saved before timestamps. */
      at: number | null;
      /** Trade: the cheapest valid listing in `unit` (price fixers dropped); null otherwise. */
      low?: number | null;
    }
  /** `transient`: may go away by itself; "Price missing only" tries it again. */
  | { status: "failed"; reason: string; transient?: boolean }
  | { status: "trade_disabled" }
  | { status: "pending" };

export interface SlotCost {
  slots: string[];
  name: string;
  rarity: Rarity;
  source: "poe2scout" | "trade" | "none";
  tiers: PerTier<TierOutcome>;
  skipped_mods: string[];
  /** Each tier's trusted price as shown and summed (base unit), its own search's;
   * null when not priced or doubtful. */
  price: PerTier<number | null>;
  /** Level used for the sanity bounds; null when unknown. */
  level?: number | null;
  /** Why a priced tier is doubtful (shown with "?", never summed); null when trusted. */
  doubt?: PerTier<PriceDoubt | null>;
}

/** `pricing::Doubt`: why a trade price is not trusted. */
export type PriceDoubt = "few_listings" | "above_level" | "scattered" | "below_looser";

export interface TierTotal {
  /** The tier's own sum of its trusted prices (each tier priced by its own searches). */
  value: number;
  /** Slots left out of `value`: unpriced or doubtful. */
  missing: number;
  /** Of `missing`, the doubtful ones. */
  doubtful?: number;
}

export interface BuildCost {
  league: string | null;
  unit: string | null;
  divine_price: number | null;
  slots: SlotCost[];
  totals: PerTier<TierTotal>;
  trade_enabled: boolean;
  searches: number;
  /** "cancelled", or the error that stopped the run early. */
  stopped: string | null;
  /** `stopped` as a code for the overlay's language (absent in prices saved before it). */
  stopped_text?: RustText | null;
  /** When the run ended (Unix seconds); 0 when unknown. */
  priced_at: number;
  /** Tier prices (one per slot and tier) kept from the last result by a "Price missing only" run. */
  reused: number;
  /** Slots with a trusted price in all three tiers. */
  compared_slots: number;
  /** Newest price in the result (Unix seconds). */
  newest_price_at: number | null;
  /** Prices from different runs: kept from an earlier run, or 30 minutes or more apart. */
  mixed_runs: boolean;
}

/** `pricing::PriceMode`: what a build price click prices. */
export type PriceMode = "all" | "missing";

/** `pricing::UnitView`: views with their own currency unit. */
export type UnitView = "craft" | "upgrades" | "build_cost" | "wealth";

/** `pricing::UnitPrefs`, in `Settings.currency_units`. */
export interface UnitPrefs {
  /** Unit of a view the player never changed. */
  default_unit: string;
  /** Last unit picked per view (saved by `set_view_unit`, never by a settings save). */
  views: Partial<Record<UnitView, string>>;
}

/** `pricing::CurrencyRates`: units to offer and their poe2scout prices. */
export interface CurrencyRates {
  league: string;
  /** poe2scout base currency every amount is in. */
  unit: string;
  divine_price: number | null;
  units: { name: string; value: number }[];
  /** Icon URL on GGG's CDN by name (currencies, uniques, the base unit). */
  icons: Record<string, string>;
}

/** `pricing::WealthSnapshot`: one point of the wealth chart, values in `unit`. */
export interface WealthSnapshot {
  at: number;
  league: string | null;
  unit: string;
  divine_price: number | null;
  counts: Record<string, number>;
  currency: number;
  unpriced: string[];
  /** Recommended total of the last build price; null without one. */
  gear: number | null;
  gear_missing: number;
  gear_priced_at: number | null;
  /** "equipped" when `gear` is the equipped items' value. */
  gear_source?: "equipped";
  /** Each character's own gear value (change character-profiles); absent in older snapshots,
   * whose `gear` was the then-active character's. */
  characters?: Record<string, number>;
}

/** `wealth::WealthView`. */
export interface WealthView {
  /** The league shown: the one selected in Settings (only its snapshots and counts). */
  league: string;
  snapshots: WealthSnapshot[];
  currencies: string[];
  last_counts: Record<string, number>;
  /** When each count was last set (typed or from a copied stack). */
  held: Record<string, HeldCount>;
  /** The gear value of the next snapshot: what every character of the league wears is worth
   * (automatic); `value` null when no equipped slot has a price. */
  gear: GearValue | null;
  /** The active profile; null in the neutral state (the "Personagem" view shows nothing). */
  active: string | null;
  /** The active profile's own gear value now. */
  active_gear: GearValue | null;
}

/** `pricing::GearValue`. */
export interface GearValue {
  value: number | null;
  unit: string;
  priced: number;
  missing: number;
}

/** Payload of the `build-price` event. */
export type BuildProgress =
  | { kind: "searching"; slot: string; tier: Tier; done: number; total: number }
  | { kind: "waiting"; wait_secs: number; done: number; total: number };

/** `build-price` event: the progress and the set (the build's or the current gear's) it is for. */
export type BuildProgressEvent = BuildProgress & { set: "build" | "gear" };

/** The active build's local edits (`targets::BuildEdits`): wanted items over the PoB ones, gems added by hand. */
export interface BuildEdits {
  targets: { slot: string; name: string }[];
  gems: { name: string; support: boolean; level: number | null; quality: number | null }[];
}

/** `passives::LiveTreeInfo`: the passive tree as imported from Path of Building plus the game log's changes. */
export interface LiveTreeInfo {
  has_tree: boolean;
  changes: number;
  /** Newest first. */
  recent: { allocate: boolean; name: string }[];
  /** A change did not fit the allocation: the tree may be out of date. */
  diverged: boolean;
  /** Changes read before the character was known, waiting for its name. */
  pending: number;
  /** Changes dropped because the session ended before the character was known. */
  dropped: number;
}

/** One slot of the Build view's "current vs build" comparison (`gear::SlotCompare`). */
export interface SlotCompare {
  slot: string;
  current: string | null;
  current_rarity: string | null;
  build: string | null;
  build_rarity: string | null;
  comparison: {
    slot: string;
    deltas: { template: string; current: number | null; candidate: number | null; target: number | null }[];
    meets_target: boolean;
    score: number;
  } | null;
}

/** What the item view needs to route a copied item (`targets::KindInfo`, `domain::kind`). */
export type ItemKind =
  | "gear" | "flask" | "charm" | "jewel" | "currency" | "omen" | "rune" | "soul_core"
  | "skill_gem" | "support_gem" | "waystone" | "tablet" | "relic" | "key" | "logbook" | "quest" | "unknown";

export type HubAction =
  | "filters" | "price" | "listings" | "buy" | "craft" | "use_as_current" | "set_build_target"
  | "update_wealth" | "gem_info" | "gem_in_build" | "add_gem_to_build" | "what_it_does" | "not_copyable";

export interface KindInfo {
  kind: ItemKind;
  actions: HubAction[];
  uncut: boolean;
  /** Slots the item can be used in (rings: both; weapons: both sets). */
  slots: string[];
  /** The effect text of an omen, rune or soul core. */
  effect: string[];
}

export interface GemCheck {
  name: string;
  uses: { label: string | null; skills: string[]; main: boolean; support: boolean }[];
  local: boolean;
}

/** `settings::ActiveGuideSettings` (change `active-guide`). */
export interface ActiveGuideSettings {
  enabled: boolean;
  zone: boolean;
  level: boolean;
  reminders: boolean;
  maps: boolean;
  /** The same prompt does not come back for this long (30–900 s). */
  cooldown_secs: number;
}

/** `hud::Amount`. */
export interface HudAmount {
  amount: number;
  unit: string;
}

/** `hud::BadgePrice`: in Exalted Orbs, or Divine Orbs from one divine up. */
export interface HudPrice {
  each: HudAmount;
  stack: number | null;
  total: HudAmount | null;
  source: QuoteSource;
  league: string;
}

/** `hud::Toast`. */
export type HudToast = "filled" | "no_build" | "empty" | "failed" | "busy" | "not_game" | "not_an_item" | "calibrated" | "open_inventory" | "values_on" | "values_off" | "guide_off" | "guide_nothing";

/** `domain::guide_window::GuideLayout`. */
export type GuideLayout = "horizontal" | "vertical";

/** `domain::guide_window::GuideWindow`: places are shares of the game window (0..1). */
export interface GuideWindowSettings {
  layout: GuideLayout;
  horizontal: { x: number; y: number } | null;
  vertical: { x: number; y: number } | null;
  vertical_height: number | null;
}

/** `gear::GearNote`: an F2 press on an equipment slot saved in the active character's gear, or not (no character). */
export type GearNote = { status: "saved"; slot: string } | { status: "no_character" };

/** `hud::IconCell`: one remembered inventory cell. */
/** `hud::Icon`: one icon over the inventory panel (a grid cell or an equipment slot). */
export interface HudIcon {
  /** The F2 press whose stored result a click opens (`inventory_open`). */
  id: number | null;
  /** An equipped slot priced by the Build view's captured gear: a click opens the Build view. */
  slot: string | null;
  /** The cell or slot in percent of the window: left, top, width, height. */
  area: [number, number, number, number];
  equipped: boolean;
  trend: GearTrend | null;
  price: HudAmount | null;
}

/** `hud::View`: the mini HUD's badge of an F2 press, or a toast. */
export type HudView =
  | {
      kind: "item";
      id: number;
      name: string;
      rarity: Rarity;
      verdict: GearVerdict | null;
      price: HudPrice | null;
      loading: boolean;
    }
  | { kind: "toast"; toast: HudToast }
  | { kind: "inventory"; icons: HudIcon[]; /** A hotkey's word over the icons for a moment (F10's "Values: on/off"). */ notice?: HudToast | null }
  | { kind: "calibrate"; step: 0 | 1 }
  | { kind: "guide"; id: number; prompt: GuidePrompt; layout?: GuideLayout; unlocked?: boolean }
  | { kind: "pick"; id: number; choices: HudPickChoice[] };

/** `hud::PickChoice`: one of the player's own saved characters on the in-game question. */
export interface HudPickChoice {
  name: string;
  class: string;
  level: number | null;
  /** The login's first zone is this character's last one. */
  here: boolean;
}

/** `hud::Shown`: the `hud` event and `get_hud`. */
export interface HudShown {
  /** The HUD window the view is for (`hud::Surface::label`); every window hears every event. */
  window?: string;
  view: HudView;
  locale: string | null;
}
