// The overlay's character pill and picker (changes character-from-log and character-profiles):
// what the log line shows, which one-click choices the picker offers and how a pick is saved.
// Pure, so `npm test` covers it (logCharacter.test.mjs); App.svelte only wires the Tauri calls.
// The player's choice is the source of truth; the log only confirms a known character or puts
// the overlay in the neutral "which character?" state after a login.
import type { GearCharacter, GearInfo, LogProgress } from "./types";

export interface StatusLine {
  /** The level, or null for "Level ?". */
  level: number | null;
  /** The character's name, or null while it is unknown. */
  name: string | null;
  class: string | null;
  /** The log saw a login and nobody was confirmed or picked since: nothing old is shown. */
  unsure: boolean;
  /** Nothing is known about the character. */
  unknown: boolean;
  /** "Is X you?" about a level-up that may be a party member's. */
  ask: { name: string; class: string; level: number } | null;
  /** The login's first area is at area level 1: a new character, probably. */
  freshStart: boolean;
}

/** What the log line shows. While unsure, no character, class or level is shown. */
export function statusLine(p: LogProgress): StatusLine {
  const unsure = p.unsure === true && !p.character;
  const name = p.character ?? null;
  return {
    level: unsure ? null : (p.level ?? null),
    name,
    class: unsure ? null : (p.class ?? null),
    unsure,
    unknown: name === null,
    ask: p.confirm ?? null,
    freshStart: !name && p.hint === "fresh_start",
  };
}

/** One one-click choice of the character picker. */
export type PickerOption =
  /** The known character the login's first zone points at (never active on its own). */
  | { kind: "suggested"; character: GearCharacter }
  /** The level-up the log asks about ("Is X you?"). */
  | { kind: "ask"; name: string; class: string; level: number }
  /** A profile of the current league. */
  | { kind: "known"; character: GearCharacter }
  /** A profile from before profiles, with no league: picking adopts it. */
  | { kind: "unplaced"; character: GearCharacter }
  /** Opens the small "new character" form. */
  | { kind: "new" }
  /** No character: the neutral state. */
  | { kind: "none" };

/**
 * The picker's choices, in order: "new" first when the log hints at a fresh character, the
 * suggestion, the pending question, the league's other profiles, the league-less ones, "new",
 * and "none" while someone is active. The active profile is never offered; no name twice.
 */
export function pickerOptions(p: LogProgress | null | undefined, info: GearInfo | null | undefined): PickerOption[] {
  const active = info?.active ?? null;
  const characters = info?.characters ?? [];
  const seen = new Set<string>(active ? [active] : []);
  const out: PickerOption[] = [];
  const fresh = !!p && !p.character && p.hint === "fresh_start";
  if (fresh) out.push({ kind: "new" });
  const suggested = p?.suggestion ? characters.find((c) => c.name === p.suggestion) : undefined;
  if (suggested && !seen.has(suggested.name)) {
    out.push({ kind: "suggested", character: suggested });
    seen.add(suggested.name);
  }
  if (p?.confirm && !seen.has(p.confirm.name)) {
    out.push({ kind: "ask", ...p.confirm });
    seen.add(p.confirm.name);
  }
  for (const c of characters) {
    if (seen.has(c.name)) continue;
    out.push({ kind: "known", character: c });
    seen.add(c.name);
  }
  for (const c of info?.unplaced ?? []) {
    if (seen.has(c.name)) continue;
    out.push({ kind: "unplaced", character: c });
    seen.add(c.name);
  }
  if (!fresh) out.push({ kind: "new" });
  if (active) out.push({ kind: "none" });
  return out;
}

/** The active profile's record, or null (neutral state). */
export function activeProfile(info: GearInfo | null | undefined): GearCharacter | null {
  if (!info?.active) return null;
  return info.characters.find((c) => c.name === info.active) ?? null;
}

export interface PickDeps {
  invoke: (cmd: string, args: Record<string, unknown>) => Promise<unknown>;
}

/**
 * Saves the player's character: a known one (name only) or a new one (name, class, level).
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

/**
 * How the active profile was chosen, for the Character tab's card: "log" when the game log
 * proved it now (a level-up, a death, the player's "yes"), else "hand" (picked in the picker,
 * restored after a restart, or the log is off). Null in the neutral state.
 */
export function activeSource(p: LogProgress | null | undefined, info: GearInfo | null | undefined): "log" | "hand" | null {
  const active = info?.active;
  if (!active) return null;
  const proven = p?.source === "level_up" || p?.source === "death" || p?.source === "confirmed";
  return proven && p?.character === active && !p?.unsure ? "log" : "hand";
}
