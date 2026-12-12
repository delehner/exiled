// Usage telemetry from the overlay (change `usage-telemetry`, docs/telemetry.md). Every call
// is fire-and-forget and harmless: the Rust side drops the event unless the player accepted
// the "Uso do app" toggle, and the event type is the allowlist (an enum or a number in each
// field, no text). Mirrors `domain::telemetry::events`; gameplay events never come from here.
import { invoke } from "@tauri-apps/api/core";

export type AppViewName = "price" | "build" | "guide" | "upgrades" | "craft" | "agent" | "filter" | "wealth" | "settings";
export type SettingKey =
  | "trade_enabled"
  | "log_enabled"
  | "copy_item"
  | "hotkey_check_price"
  | "hotkey_show_listings"
  | "hotkey_open_craft" // no longer a setting (change f2-item-overview); kept: it mirrors the Rust enum
  | "hotkey_update_wealth"
  | "wealth_add_stacks"
  | "vendor_hotkey"
  | "assistant_trade"
  | "assistant_share_progress"
  | "launcher_enabled"
  | "trade_range_pct"
  | "ui_scale_pct"
  | "text_size_pct"
  | "ui_language";
export type SettingValue = { bool: boolean } | { pct: number } | { language: "en" | "es" | "pt-BR" | "ru" | "ja" | "ko" | "zh-CN" };
export type ErrorCode =
  | "price_lookup"
  | "trade_search"
  | "rate_limited"
  | "item_parse"
  | "build_import"
  | "craft_plan"
  | "filter_save"
  | "update_check"
  | "assistant"
  | "other";

/** The usage events a view may send (`TelemetryEvent::from_ui`). */
export type UsageEvent =
  | { type: "hub_action"; action: "check_price" | "listings" | "buy_copy_whisper" | "open_trade" }
  | { type: "build_imported"; source: "pob_code" | "link" | "other" }
  | { type: "capture_step"; step: "started" | "slot_captured" | "skipped" | "redone" | "finished" | "cancelled" }
  | { type: "filter_generated" }
  | { type: "filter_saved" }
  | { type: "setting_changed"; key: SettingKey; value: SettingValue }
  | { type: "error_shown"; code: ErrorCode }
  | { type: "assistant_used"; turns: number };

export function track(event: UsageEvent): void {
  invoke("telemetry_event", { event }).catch(() => {});
}

/** A view of the overlay opened; the Rust side works out the time in the previous one. */
export function trackView(view: AppViewName): void {
  invoke("telemetry_view", { view }).catch(() => {});
}

/** The overlay was hidden or shown again: time while hidden is not time in a view. */
export function trackVisible(visible: boolean): void {
  invoke("telemetry_visible", { visible }).catch(() => {});
}

export type CraftResultKind = "planned" | "infeasible" | "timed_out" | "failed";

/** A craft plan request ended. The class and the plan id are text; Rust maps them to enums. */
export function trackCraft(args: {
  itemClass: string | null;
  targetSize: number;
  groups: number;
  methodId: string | null;
  result: CraftResultKind;
}): void {
  invoke("telemetry_craft", {
    itemClass: args.itemClass,
    targetSize: Math.max(1, Math.min(30, args.targetSize)),
    groups: Math.max(0, Math.min(30, args.groups)),
    methodId: args.methodId,
    result: args.result,
  }).catch(() => {});
}

const BOOL_KEYS: SettingKey[] = [
  "trade_enabled",
  "log_enabled",
  "copy_item",
  "hotkey_check_price",
  "hotkey_show_listings",
  "hotkey_update_wealth",
  "wealth_add_stacks",
  "vendor_hotkey",
  "assistant_trade",
  "assistant_share_progress",
  "launcher_enabled",
];
const PCT_KEYS: SettingKey[] = ["trade_range_pct", "ui_scale_pct", "text_size_pct"];
const LANGUAGES = ["en", "es", "pt-BR", "ru", "ja", "ko", "zh-CN"] as const;

/** Reports the settings that changed between two saves: key name and a bool, a percent or a language; never a path or text. */
export function trackSettingsChange(before: Record<string, unknown>, after: Record<string, unknown>): void {
  for (const key of BOOL_KEYS) {
    if (before[key] !== after[key] && typeof after[key] === "boolean") {
      track({ type: "setting_changed", key, value: { bool: after[key] } });
    }
  }
  for (const key of PCT_KEYS) {
    const v = after[key];
    if (before[key] !== v && typeof v === "number") track({ type: "setting_changed", key, value: { pct: v } });
  }
  const lang = after.ui_language;
  if (before.ui_language !== lang) {
    const known = LANGUAGES.find((l) => l === lang);
    if (known) track({ type: "setting_changed", key: "ui_language", value: { language: known } });
  }
}
