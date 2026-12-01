// Pure text helpers of the listings (no UI imports, so `npm test` runs them).

/** The age of an ISO 8601 time ("3 days ago"), or null when it is not a time. */
export function ageOf(iso: string | null, locale: string, now = Date.now()): string | null {
  if (!iso) return null;
  const then = Date.parse(iso);
  if (Number.isNaN(then)) return null;
  const secs = Math.round((then - now) / 1000);
  const rtf = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  const steps: [Intl.RelativeTimeFormatUnit, number][] = [
    ["day", 86400],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, size] of steps) {
    if (Math.abs(secs) >= size) return rtf.format(Math.round(secs / size), unit);
  }
  return rtf.format(0, "second");
}

/** A mod line with its numbers as `#`, lower-cased: the same stat reads the same at any value. */
export function modTemplate(text: string): string {
  return text.replace(/[+-]?\d+(?:[.,]\d+)?/g, "#").replace(/\s+/g, " ").trim().toLowerCase();
}
