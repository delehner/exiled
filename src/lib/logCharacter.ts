// The overlay's status line about the player's character (change character-from-log): what it
// shows and how a pick is saved. Pure, so `npm test` covers it (logCharacter.test.mjs); the
// Svelte side (App.svelte) only wires the Tauri calls and the undo queue in.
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
 * What the status line shows. `characters`: the saved records (gear.info, which already hides
 * the ones whose "forget" is still pending, so a pending undo never blocks the line).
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
  /** The undo toast's pending key, if any (src/lib/undo.svelte.ts). */
  pendingKey: () => string | null;
  /** "Undo" on the pending action. */
  cancelPending: () => void;
  /** Commits the pending action whose key starts with `prefix` and waits for every commit. */
  flush: (prefix: string) => Promise<void>;
}

/**
 * Saves the player's character: a known one (name only) or a typed one (name, class, level).
 * Picking a character whose "forget" is still pending undoes that forget, so the record the
 * pick saves is never deleted a few seconds later; any other pending forget is committed
 * first, so the backend sees the records as the player does.
 */
export async function pickCharacter(
  who: { name: string; class?: string | null; level?: number | null },
  deps: PickDeps,
): Promise<void> {
  const name = who.name.trim();
  if (!name) throw new Error("invalid character");
  if (deps.pendingKey() === `character:${name}`) deps.cancelPending();
  await deps.flush("character:");
  await deps.invoke("pick_log_character", {
    name,
    class: who.class?.trim() || null,
    level: who.level ?? null,
  });
}
