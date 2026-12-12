/** The keys a key press can set as the game's inventory key (`hotkey::watch::canonical`). */
export interface KeyPress {
  key: string;
  code: string;
  ctrlKey?: boolean;
  altKey?: boolean;
  metaKey?: boolean;
}

/**
 * The inventory key a press names: a letter, a digit, F1–F12 or Tab, in the backend's
 * canonical form; `null` for anything else (modifiers, combinations, Escape, other keys).
 * Letters by what the key types (`e.key`, so AZERTY players get the letter on the key, as
 * Windows reports it), or by the physical key on a non-Latin layout; digits by the physical
 * key, so a layout that types `&` on 1 still gives `1`.
 */
export function inventoryKeyOf(e: KeyPress): string | null {
  if (e.ctrlKey || e.altKey || e.metaKey) return null;
  if (/^[a-z]$/i.test(e.key)) return e.key.toUpperCase();
  if (/^[0-9]$/.test(e.key)) return e.key;
  const digit = /^Digit([0-9])$/.exec(e.code);
  if (digit) return digit[1];
  if (/^F([1-9]|1[0-2])$/.test(e.key)) return e.key;
  if (e.key === "Tab") return "Tab";
  const letter = /^Key([A-Z])$/.exec(e.code);
  if (letter && e.key.length === 1) return letter[1];
  return null;
}
