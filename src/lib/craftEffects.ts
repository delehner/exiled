// What the runes, soul cores and implicits of an item do to what it can hold
// (`domain::ItemEffect`), as the Craft view writes it.
import type { ItemEffect } from "./domain";
import type { MessageKey } from "./i18n/locales/en";

/** The catalog key and values of an effect's chip. */
export function effectMessage(e: ItemEffect): { key: MessageKey; values: Record<string, string | number> } {
  if (e.kind === "can_roll") return { key: "craft.effect.canRoll", values: { family: e.family } };
  const delta = `${e.delta > 0 ? "+" : ""}${e.delta}`;
  return { key: e.side === "prefix" ? "craft.effect.prefix" : "craft.effect.suffix", values: { delta } };
}

/** `effects` with one more of the same kind added (a second "+1 suffix" is "+2"), or the
 * effect itself when there is none of that kind yet; families are listed once. */
export function addEffect(effects: ItemEffect[], add: ItemEffect): ItemEffect[] {
  if (add.kind === "can_roll") {
    return effects.some((e) => e.kind === "can_roll" && e.family === add.family) ? effects : [...effects, add];
  }
  const same = effects.findIndex((e) => e.kind === "affix_allowed" && e.side === add.side);
  if (same < 0) return [...effects, add];
  return effects.map((e, i) => (i === same && e.kind === "affix_allowed" ? { ...e, delta: e.delta + add.delta } : e)).filter((e) => e.kind !== "affix_allowed" || e.delta !== 0);
}
