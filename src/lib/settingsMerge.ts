// A save from one screen must never undo a change another screen (or Rust) saved meanwhile
// (Denilson's inventory key went back to I: a screen saved its stale copy of the whole
// settings). `mergeChanges` applies only what this screen changed (`base` → `next`) onto the
// settings saved now (`current`); plain objects merge key by key. Pure, tested by npm test.

type Json = unknown;

function plain(v: Json): v is Record<string, Json> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function same(a: Json, b: Json): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** `current` with the fields `next` changed from `base` (recursively for plain objects). */
export function mergeChanges<T>(current: T, base: T, next: T): T {
  if (same(base, next)) return current;
  if (!plain(current) || !plain(base) || !plain(next)) return next;
  const out: Record<string, Json> = { ...current };
  for (const key of new Set([...Object.keys(base), ...Object.keys(next)])) {
    const b = base[key];
    const n = next[key];
    // A key the screen's copy lacks is not a change (JSON would drop it, and Rust would
    // put back its default).
    if (n === undefined || same(b, n)) continue;
    out[key] = plain(b) && plain(n) && plain(current[key]) ? mergeChanges(current[key], b, n) : n;
  }
  return out as T;
}
