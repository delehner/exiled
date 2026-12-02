// The overlay's status line about the player's character (change character-from-log): what it
// shows and how a pick is saved. Pure, so `npm test` covers it (logCharacter.test.mjs); the
// Svelte side (App.svelte) only wires the Tauri calls in.
import type { GearCharacter, LogProgress } from "./types";

export interface StatusLine {
  /** The level, or null for "Level ?". */
  level: number | null;
  /** The character's name, or null while it is unknown. */
  name: string | null;
  class: string | null;
  /** The name is a guess from the zone the login started in (the next level-up confirms it). */
  guess: boolean;
  /** Nothing is known: the "Character ?" button with its tip. */
  unknown: boolean;
  /** "Is X you?" about a level-up that may be a party member's. */
  ask: { name: string; class: string; level: number } | null;
  /** The known characters to pick from (shown while the name is unknown or a guess). */
  known: GearCharacter[];
}

/**
 * What the status line shows. `characters`: the saved records (gear.info). A "forget" runs
 * at once after its confirm (change inputs-monkey-hideout), so a forgotten one is just gone.
 */
export function statusLine(p: LogProgress, characters: GearCharacter[] | null | undefined): StatusLine {
  const name = p.character ?? null;
  const guess = name !== null && p.source === "last_zone";
  return {
    level: p.level ?? null,
    name,
    class: p.class ?? null,
    guess,
    unknown: name === null && !p.class && !p.level,
    ask: p.confirm ?? null,
    known: name === null || guess ? (characters ?? []).filter((c) => c.name !== name) : [],
  };
}

export interface PickDeps {
  invoke: (cmd: string, args: Record<string, unknown>) => Promise<unknown>;
}

/**
 * Saves the player's character: a known one (name only) or a typed one (name, class, level).
 * A "forget" is confirmed at its button and runs at once, so there is never a pending forget
 * to undo or commit first: the pick always saves against the records as they are.
 */
export async function pickCharacter(
  who: { name: string; class?: string | null; level?: number | null },
  deps: PickDeps,
): Promise<void> {
  const name = who.name.trim();
  if (!name) throw new Error("invalid character");
  await deps.invoke("pick_log_character", {
    name,
    class: who.class?.trim() || null,
    level: who.level ?? null,
  });
}
