// What the Riqueza tab draws (change overlay-ia-personagem-hub, B.5): the 7-day change of the
// total, the split of a snapshot by currency, and the donut's arcs. Plain functions, tested
// without the UI; the values come from the snapshots the backend keeps (wealth.json).
import type { WealthSnapshot } from "../types";

const DAY = 86400;

/**
 * How `value` moved over the last `days`: the latest snapshot against the newest one taken at
 * least `days` before it, else the oldest one. Null with fewer than two snapshots or a value
 * that cannot be read.
 */
export function changeOver<S extends { at: number }>(snaps: S[], value: (s: S) => number | null, days = 7): number | null {
  if (snaps.length < 2) return null;
  const last = snaps[snaps.length - 1];
  const cutoff = last.at - days * DAY;
  let base = snaps[0];
  for (const s of snaps) if (s.at <= cutoff) base = s;
  if (base === last) return null;
  const a = value(last);
  const b = value(base);
  return a === null || b === null ? null : a - b;
}

export interface Slice {
  /** The currency's name, or "" for the equipment. */
  name: string;
  /** In the snapshot's unit. */
  value: number;
}

/**
 * The snapshot's currency value split by the currencies it counted (only those it has), in
 * proportion to their prices now (`rateOf`, in the snapshot's unit), so the parts add up to the
 * snapshot's own currency total. Null when a held currency has no price (then the chart shows
 * the currency as one part).
 */
export function currencySlices(s: WealthSnapshot, rateOf: (name: string) => number | null): Slice[] | null {
  const held = Object.entries(s.counts).filter(([, n]) => Number.isFinite(n) && n > 0);
  if (!held.length) return [];
  const weights: Slice[] = [];
  for (const [name, n] of held) {
    const rate = rateOf(name);
    if (rate === null || !Number.isFinite(rate) || rate <= 0) return null;
    weights.push({ name, value: n * rate });
  }
  const sum = weights.reduce((a, w) => a + w.value, 0);
  if (sum <= 0) return null;
  return weights.map((w) => ({ name: w.name, value: (w.value / sum) * s.currency })).sort((a, b) => b.value - a.value);
}

export interface Arc {
  /** Length of the arc on a circle of circumference 100. */
  length: number;
  /** Where it starts (stroke-dashoffset on the same circle). */
  offset: number;
}

/** The donut's arcs for `values` (zero and negative parts get none), on a circle of length 100. */
export function donutArcs(values: number[]): Arc[] {
  const clean = values.map((v) => (Number.isFinite(v) && v > 0 ? v : 0));
  const sum = clean.reduce((a, v) => a + v, 0);
  let start = 0;
  return clean.map((v) => {
    const length = sum > 0 ? (v / sum) * 100 : 0;
    const arc = { length, offset: -start };
    start += length;
    return arc;
  });
}
