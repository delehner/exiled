// Names that come from Rust or the game data in English and are shown translated: equipment
// slots (Path of Building names), hotkey actions and client languages. Unknown values are
// shown as they came.
import { t, type MessageKey } from "./index.svelte";
import type { ClientLanguage } from "../types";

/** Each game client language in its own language. */
export const GAME_LANGUAGE_NAMES: Record<ClientLanguage, string> = {
  en: "English",
  "pt-BR": "Português (Brasil)",
  es: "Español",
  ru: "Русский",
  ja: "日本語",
  ko: "한국어",
  "zh-CN": "简体中文",
};

const SLOT_KEYS: Record<string, MessageKey> = {
  "Weapon 1": "slot.weapon1",
  "Weapon 2": "slot.weapon2",
  "Weapon 1 Swap": "slot.weapon1Swap",
  "Weapon 2 Swap": "slot.weapon2Swap",
  Helmet: "slot.helmet",
  "Body Armour": "slot.bodyArmour",
  Gloves: "slot.gloves",
  Boots: "slot.boots",
  Amulet: "slot.amulet",
  "Ring 1": "slot.ring1",
  "Ring 2": "slot.ring2",
  "Ring 3": "slot.ring3",
  Belt: "slot.belt",
  "Flask 1": "slot.flask1",
  "Flask 2": "slot.flask2",
  "Charm 1": "slot.charm1",
  "Charm 2": "slot.charm2",
  "Charm 3": "slot.charm3",
};

/** A slot name ("Body Armour", "Ring 1") in the overlay's language. */
export function slotName(slot: string): string {
  const key = SLOT_KEYS[slot];
  return key ? t(key) : slot;
}

const ACTION_KEYS: Record<string, MessageKey> = {
  price_check: "hotkey.action.priceCheck",
  "price check": "hotkey.action.priceCheck",
  toggle_overlay: "hotkey.action.toggleOverlay",
  "show/hide overlay": "hotkey.action.toggleOverlay",
  click_through: "hotkey.action.clickThrough",
  "click-through": "hotkey.action.clickThrough",
  vendor_search: "hotkey.action.vendorSearch",
  "vendor search": "hotkey.action.vendorSearch",
  gear_values: "hotkey.action.gearValues",
  pick_character: "hotkey.action.pickCharacter",
  "show/hide equipped values": "hotkey.action.gearValues",
  zone_guide: "hotkey.action.zoneGuide",
  "show/hide zone guide": "hotkey.action.zoneGuide",
};

/** A hotkey action, by id (`price_check`) or by the label Rust sends (`"price check"`). */
export function hotkeyActionName(action: string): string {
  const key = ACTION_KEYS[action];
  return key ? t(key) : action;
}
