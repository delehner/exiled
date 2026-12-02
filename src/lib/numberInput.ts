// Pure logic of the shared numeric field (src/lib/ui/NumberField.svelte), with no UI imports so
// `npm test` runs it. Every numeric input of the overlay goes through here: only digits (plus
// one decimal separator where decimals are allowed, and a leading minus where negatives are),
// clamped to the field's range, never NaN or Infinity.

export interface NumberRules {
  /** Lowest value; a minus sign can be typed only when it is below 0. */
  min?: number;
  /** Highest value. */
  max?: number;
  /** Decimal places allowed (0: whole numbers only). */
  decimals?: number;
}

/** The decimal separator of a locale ("," in pt-BR, "." in en). */
export function decimalSeparator(locale: string): string {
  try {
    return new Intl.NumberFormat(locale).formatToParts(1.5).find((p) => p.type === "decimal")?.value ?? ".";
  } catch {
    return ".";
  }
}

/** Full-width (IME) and other Unicode decimal digits → ASCII. */
function asciiDigits(text: string): string {
  const isDigit = (cp: number) => /\p{Nd}/u.test(String.fromCodePoint(cp));
  return text
    .replace(/\p{Nd}/gu, (d) => {
      const cp = d.codePointAt(0)!;
      // Unicode decimal digits come in runs of ten, 0 to 9, some runs back to back.
      let start = cp;
      while (start > 0 && cp - start < 100 && isDigit(start - 1)) start--;
      return String((cp - start) % 10);
    })
    .replace(/[，．]/g, (c) => (c === "，" ? "," : "."));
}

/**
 * What the field may hold while typing: digits, at most one separator (`.` or `,`, kept as the
 * locale's) when decimals are allowed, at most `decimals` digits after it, and a leading minus
 * when negatives are allowed. Anything else (letters, emoji, `e`, spaces) is dropped.
 */
export function sanitize(text: string, rules: NumberRules, sep = "."): string {
  const decimals = rules.decimals ?? 0;
  const negative = (rules.min ?? 0) < 0;
  let out = "";
  let seenSep = false;
  let after = 0;
  for (const ch of asciiDigits(text)) {
    if (ch >= "0" && ch <= "9") {
      if (seenSep) {
        if (after >= decimals) continue;
        after++;
      }
      out += ch;
    } else if ((ch === "." || ch === ",") && decimals > 0 && !seenSep) {
      seenSep = true;
      out += sep;
    } else if ((ch === "-" || ch === "−") && negative && out === "") {
      out += "-";
    }
  }
  // Long junk never makes a number past what a double holds exactly.
  return out.slice(0, 16 + (seenSep ? 1 : 0) + (out.startsWith("-") ? 1 : 0));
}

/** The number in `text` (any separator), or null when there is none. Never NaN. */
export function parse(text: string): number | null {
  const t = text.trim().replace(",", ".").replace("−", "-");
  if (t === "" || t === "-" || t === "." || t === "-.") return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
}

/** `n` rounded to the allowed decimals and clamped to the range. Non-finite → null. */
export function clamp(n: number | null | undefined, rules: NumberRules): number | null {
  if (n === null || n === undefined || typeof n !== "number" || !Number.isFinite(n)) return null;
  const f = 10 ** (rules.decimals ?? 0);
  let v = Math.round(n * f) / f;
  if (rules.min !== undefined) v = Math.max(rules.min, v);
  if (rules.max !== undefined) v = Math.min(rules.max, v);
  return Object.is(v, -0) ? 0 : v;
}

/** `n` as the field shows it: no grouping, the locale's separator, empty for null. */
export function format(n: number | null | undefined, rules: NumberRules, sep = "."): string {
  const v = clamp(n, rules);
  if (v === null) return "";
  return String(v).replace(".", sep);
}

/**
 * The value on blur or Enter: the typed number clamped, or, when the field is empty, null
 * (`empty: "null"`), 0 (`"zero"`) or the previous value (`"previous"`).
 */
export function commit(
  text: string,
  rules: NumberRules,
  empty: "null" | "zero" | "previous",
  previous: number | null,
): number | null {
  const n = clamp(parse(text), rules);
  if (n !== null) return n;
  if (empty === "zero") return clamp(0, rules) ?? 0;
  if (empty === "previous") return clamp(previous, rules) ?? (rules.min !== undefined ? rules.min : 0);
  return null;
}
