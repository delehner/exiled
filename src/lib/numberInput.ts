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
 * Which of `chars` is the decimal separator (its index), or -1.
 *
 * Typing: the first "." or "," is the decimal point, whatever the locale (the numpad key and
 * English habits type "." in pt-BR too); later ones are ignored. Never grouping, so "12.5"
 * is 12.5 in any locale and "1" "." "5" "0" "0" is 1.50, never 1500.
 * Paste: grouping only when it cannot be ambiguous: one kind repeated ("1.000.000") or both
 * kinds present, the last one being decimal ("1,500.25", "1.500,25"). A lone separator is
 * the decimal point in any locale ("1.375" and "1,375" are 1.375, "12.5" is 12.5): the worst
 * case is a visible 1000 → 1, never a silent 1000× increase. Whole-number fields (`whole`)
 * read a lone separator before exactly three digits, after a real integer part, as grouping
 * ("1.500" is 1500) and any other one as a decimal point to cut at ("2,5" is 2).
 */
function decimalIndex(chars: string[], mode: "type" | "paste", whole: boolean): number {
  const at = (c: string) => chars.reduce((last, ch, i) => (ch === c ? i : last), -1);
  if (mode === "type") {
    const dot = chars.indexOf(".");
    const comma = chars.indexOf(",");
    return dot < 0 ? comma : comma < 0 ? dot : Math.min(dot, comma);
  }
  const dots = chars.filter((c) => c === ".").length;
  const commas = chars.filter((c) => c === ",").length;
  if (dots && commas) return Math.max(at("."), at(","));
  const only = dots ? "." : commas ? "," : null;
  if (!only) return -1;
  if (dots + commas > 1) return -1;
  const i = chars.indexOf(only);
  if (!whole) return i;
  const integer = chars.slice(0, i).filter((c) => c >= "0" && c <= "9").join("");
  const after = chars.slice(i + 1).filter((c) => c >= "0" && c <= "9").length;
  const grouping = after === 3 && integer !== "" && !/^0+$/.test(integer);
  return grouping ? -1 : i;
}

/**
 * What the field may hold: digits, at most one decimal separator (shown as the locale's) when
 * decimals are allowed, and a leading minus when negatives are allowed. Anything else
 * (letters, emoji, `e`, spaces, grouping separators) is dropped. Decimals past the allowed
 * precision are cut, never turned into more integer digits: "0.125" in a field with two
 * decimals is "0.12". `mode` says how the separator is read
 * (see `decimalIndex`): "type" for keys and IME, "paste" for paste and drop.
 */
export function sanitize(text: string, rules: NumberRules, sep = ".", mode: "type" | "paste" = "type"): string {
  const decimals = rules.decimals ?? 0;
  const negative = (rules.min ?? 0) < 0;
  const chars = [...asciiDigits(text)].filter((ch) => (ch >= "0" && ch <= "9") || ch === "." || ch === "," || ch === "-" || ch === "\u2212");
  // A whole-number field ignores separators while typing ("1.500" is 1500).
  const decimalAt = mode === "type" && decimals === 0 ? -1 : decimalIndex(chars, mode, decimals === 0);
  let out = "";
  let after = 0;
  let inFraction = false;
  chars.forEach((ch, i) => {
    if (ch >= "0" && ch <= "9") {
      if (inFraction) {
        if (after >= decimals) return;
        after++;
      }
      out += ch;
    } else if (i === decimalAt) {
      inFraction = true;
      if (decimals > 0) out += sep;
    } else if ((ch === "-" || ch === "\u2212") && negative && out === "") {
      out += "-";
    }
  });
  const hasSep = decimals > 0 && inFraction;
  // Long junk never makes a number past what a double holds exactly.
  return out.slice(0, 16 + (hasSep ? 1 : 0) + (out.startsWith("-") ? 1 : 0));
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
 * A paste or drop into a field: `pasted` is read with the paste rules on its own, then put in
 * place of the selection, and the whole is read with the typing rules. So a separator in the
 * pasted text never joins the digits around it into one number (pasting ".25" after "1500" is
 * 1500.25), and digits already in the field keep their meaning. A minus sign that cannot stay
 * (the paste does not start the field, or the field takes no negatives) drops the whole paste:
 * "-5" pasted after "12" leaves "12", never 125. `notice` is set when the value differs from
 * the pasted text in a way the player should see: a whole-number field read a separator
 * (grouping or a cut fraction), or the paste was dropped.
 */
export function pasteInto(
  current: string,
  start: number,
  end: number,
  pasted: string,
  rules: NumberRules,
  sep = ".",
): { text: string; caret: number; notice: boolean } {
  const negative = (rules.min ?? 0) < 0;
  const before = current.slice(0, start);
  const after = current.slice(end);
  if (/[-\u2212]/.test(pasted) && (!negative || before !== "")) {
    return { text: current, caret: end, notice: true };
  }
  const piece = sanitize(pasted, rules, sep, "paste");
  const text = sanitize(before + piece + after, rules, sep, "type");
  const caret = Math.min(text.length, start + piece.length);
  const notice = (rules.decimals ?? 0) === 0 && /[.,\uFF0C\uFF0E]/.test(pasted);
  return { text, caret, notice };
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
