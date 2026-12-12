// Wealth's two views (change character-profiles): "Liga" (league) is the shared stash's typed
// currency plus every character of the league's equipped gear; "Personagem" (character) is the
// active profile's own equipped gear only. The choice is remembered on this machine.
//
// The character view reads only the active profile's own value in each snapshot
// (`characters[name]`): a snapshot without it (taken before, or the character had no priced
// gear) is left out, and with no active profile (neutral state) nothing is shown, never
// another profile's value.
import type { WealthSnapshot } from "./types";

export type WealthScope = "league" | "character";

const KEY = "exiled.wealth.scope";

type Store = Pick<Storage, "getItem" | "setItem">;

function storage(): Store | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

/** The view chosen last; "league" when none was (or it can't be read). */
export function loadScope(store: Store | null = storage()): WealthScope {
  try {
    return store?.getItem(KEY) === "character" ? "character" : "league";
  } catch {
    return "league";
  }
}

export function saveScope(scope: WealthScope, store: Store | null = storage()) {
  try {
    store?.setItem(KEY, scope);
  } catch {
    // Not remembered: the view still switches.
  }
}

/** The snapshots the chosen view charts. "league": as they are. "character": the active
 * profile's own gear value as the whole point (no currency: the stash is the league's), only
 * where the snapshot has it; none without an active profile. */
export function scopedSnapshots(
  snapshots: WealthSnapshot[],
  scope: WealthScope,
  active: string | null,
): WealthSnapshot[] {
  if (scope === "league") return snapshots;
  if (!active) return [];
  return snapshots.flatMap((s) => {
    const own = s.characters?.[active];
    if (own === undefined || !Number.isFinite(own)) return [];
    return [{ ...s, counts: {}, currency: 0, unpriced: [], gear: own, gear_missing: 0, characters: { [active]: own } }];
  });
}
