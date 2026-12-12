// Geometry and levels of the Preço result (change overlay-ia-personagem-hub, B.1): where the
// median and the listings sit on the min–max bar, and how much the price can be trusted.

/** Position (0–100 %) of `v` on the bar from `low` to `high`, clamped; 50 when they are equal. */
export function rangePos(v: number, low: number, high: number): number {
  if (!Number.isFinite(v) || !Number.isFinite(low) || !Number.isFinite(high) || high <= low) return 50;
  return Math.min(100, Math.max(0, ((v - low) / (high - low)) * 100));
}

export type Confidence = "high" | "medium" | "low";

/** Confidence from the listings the median is based on (up to 10): 8+ high, 4+ medium. */
export function confidenceOf(count: number): Confidence {
  return count >= 8 ? "high" : count >= 4 ? "medium" : "low";
}

/** Lit segments of the 5-segment meter: one per two listings, at least one with any listing. */
export function confidenceCells(count: number): number {
  if (!Number.isFinite(count) || count <= 0) return 0;
  return Math.min(5, Math.ceil(Math.min(count, 10) / 2));
}

/** The verdict's gain ("+0.42" in `verdict_upgrade`'s params), or null. */
export function verdictGain(params: Record<string, string> | undefined | null): number | null {
  const raw = params?.score;
  if (raw === undefined) return null;
  const n = Number(raw);
  return Number.isFinite(n) ? n : null;
}
