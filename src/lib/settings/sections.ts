/**
 * Ajustes' sections (change overlay-ia-personagem-hub, chunk C): order, icons, labels, and the
 * settings each section's "Restaurar padrões" puts back. Pure, tested in sections.test.mjs.
 */
import type { MessageKey } from "../i18n/index.svelte";
import type { SettingsSection } from "../routes";
import type { Hotkeys, Settings } from "../types";
import type { LucideName } from "../ui/lucide";

export const SECTIONS: { id: SettingsSection; icon: LucideName; label: MessageKey }[] = [
  { id: "general", icon: "sliders-horizontal", label: "settings.section.general" },
  { id: "hotkeys", icon: "keyboard", label: "settings.hotkeys" },
  { id: "ingame", icon: "gamepad-2", label: "settings.section.ingame" },
  { id: "privacy", icon: "shield-check", label: "settings.section.privacy" },
  { id: "assistant", icon: "bot", label: "settings.section.ai" },
  { id: "about", icon: "info", label: "settings.section.about" },
];

/** The section a route names, else Geral (Liga first). */
export function sectionOf(section: SettingsSection | undefined | null): SettingsSection {
  return SECTIONS.some((s) => s.id === section) ? (section as SettingsSection) : "general";
}

/**
 * What "Restaurar padrões" resets per section. Never a setting that reads or sends data
 * (the game log, trade, the Ctrl+C, telemetry, the assistant's opt-ins): those stay as the
 * player set them, so a reset never turns a disclosure on or off behind their back.
 */
export const RESET_KEYS: Partial<Record<SettingsSection, (keyof Settings)[]>> = {
  general: ["league", "ui_language", "game_language", "text_size_pct", "ui_scale_pct", "start_with_windows"],
  hotkeys: ["hotkeys", "hotkey_check_price", "hotkey_show_listings", "hotkey_open_craft", "hotkey_update_wealth", "f2_opens"],
  ingame: ["inventory_icons", "inventory_key", "active_guide", "launcher_enabled"],
};

/** `keys` of `from`, copied (so the defaults object is never shared). */
export function pick(from: Settings, keys: (keyof Settings)[]): Partial<Settings> {
  const out: Partial<Settings> = {};
  for (const k of keys) (out as Record<string, unknown>)[k] = structuredClone(from[k]);
  return out;
}

/** Whether `keys` of `a` and `b` already match (the reset would change nothing). */
export function sameAs(a: Settings, b: Settings, keys: (keyof Settings)[]): boolean {
  return keys.every((k) => JSON.stringify(a[k]) === JSON.stringify(b[k]));
}

/** The icon of each hotkey's row. */
export const HOTKEY_ICON: Record<keyof Hotkeys, LucideName> = {
  price_check: "coins",
  toggle_overlay: "eye",
  click_through: "mouse-pointer-2",
  vendor_search: "store",
  gear_values: "shirt",
  zone_guide: "map",
  pick_character: "arrow-left-right",
};

/** What every section gets from SettingsPanel. */
export interface SectionProps {
  settings: Settings;
  loaded: boolean;
  /** Saves at once; false (settings back) when it failed. */
  save: (next: Settings) => Promise<boolean>;
  /** "Restaurar padrões" of these keys, with "Desfazer". */
  restore: (keys: (keyof Settings)[]) => Promise<void>;
  /** Updates the local copy only (a command already saved it). */
  patch: (next: Settings) => void;
}
