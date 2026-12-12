/**
 * Guide undos bound to a character (change overlay-ia-personagem-hub, chunk C). Rust keeps the
 * guide marks per character and its commands act on the ACTIVE one, so a "Desfazer" captures
 * the character the action was for and runs only while that same character is active again; if
 * the player switched to another (or the profile is gone), the undo does nothing instead of
 * unmarking the other character's zone. Pure, tested in undoBinding.test.mjs.
 */
import type { GearInfo } from "../types";

/** The active character as league + name, or null in the neutral state. */
export function characterKey(info: Pick<GearInfo, "active" | "characters" | "league"> | null | undefined): string | null {
  if (!info?.active) return null;
  if (!info.characters.some((c) => c.name === info.active)) return null;
  return `${info.league ?? ""}\u0000${info.active}`;
}

/**
 * `undo`, run only when `current()` is the character captured as `captured` (never without
 * one). Returns whether it ran.
 */
export function bindToCharacter(
  captured: string | null,
  current: () => Pick<GearInfo, "active" | "characters" | "league"> | null | undefined,
  undo: () => void | Promise<void>,
): () => Promise<boolean> {
  return async () => {
    if (captured === null || characterKey(current()) !== captured) return false;
    await undo();
    return true;
  };
}

/** Whether the captured character is still one of the profiles (active or not). */
export function stillThere(captured: string | null, info: Pick<GearInfo, "characters" | "league"> | null | undefined): boolean {
  if (captured === null || !info) return false;
  return info.characters.some((c) => `${info.league ?? ""}\u0000${c.name}` === captured);
}
