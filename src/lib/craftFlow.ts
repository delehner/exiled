import type { FlowStep } from "./domain";

export interface FlowRow {
  step: FlowStep;
  /** On a branch the plan only takes after a miss (an `otherwise` side, or under one). */
  miss: boolean;
  /** Which side of the decision above it starts here (the first step of that side). */
  branch: "then" | "otherwise" | null;
  /** 1-based position among the steps that use a method; 0 for decisions and endings. */
  number: number;
}

/** Marks which steps are on the happy path, where each branch starts and numbers the actions. */
export function rows(flow: FlowStep[]): FlowRow[] {
  const missAt: boolean[] = [];
  let number = 0;
  return flow.map((step, i) => {
    const parent = step.depth > 0 ? (missAt[step.depth - 1] ?? false) : false;
    const miss = parent || step.otherwise;
    missAt[step.depth] = miss;
    const prev = flow[i - 1];
    const first = step.depth > 0 && (!prev || prev.depth < step.depth || prev.otherwise !== step.otherwise);
    const branch = first ? (step.otherwise ? "otherwise" : "then") : null;
    if (step.method) number += 1;
    return { step, miss, branch, number: step.method ? number : 0 };
  });
}

export interface Bar {
  /** 0..1 along the axis. */
  x: number;
  w: number;
  /** 0..1, relative to the tallest bar. */
  h: number;
}

export interface Spread {
  bars: Bar[];
  lo: number;
  hi: number;
  /** 0..1 along the axis; null when the value is unknown. */
  at: (v: number | null | undefined) => number | null;
}

/** Bars to draw across the axis. */
const BINS = 16;

/** Chance a craft costs at most `x`, by linear interpolation between the percentiles
 * (equal percentiles are one jump). It starts at 5% at the first percentile. */
function cdf(quantiles: number[], x: number): number {
  const step = 1 / (quantiles.length + 1);
  let i = -1;
  for (let k = 0; k < quantiles.length; k++) if (quantiles[k] <= x) i = k;
  if (i < 0) return 0;
  if (i === quantiles.length - 1) return (i + 1) * step;
  const [a, b] = [quantiles[i], quantiles[i + 1]];
  return (i + 1) * step + (step * (x - a)) / (b - a);
}

/** The cost spread as a histogram over the axis, from the simulated percentiles (the 5th to
 * the 95th: the tails beyond are not drawn). */
export function spread(quantiles: number[], values: (number | null)[]): Spread | null {
  const known = [...quantiles, ...values.filter((v): v is number => v !== null && Number.isFinite(v))];
  if (known.length < 2) return null;
  const lo = Math.min(...known);
  const hi = Math.max(...known);
  const range = hi - lo || 1;
  const at = (v: number | null | undefined) => (v === null || v === undefined || !Number.isFinite(v) ? null : (v - lo) / range);
  const raw: Bar[] = [];
  if (quantiles.length >= 2) {
    for (let i = 0; i < BINS; i++) {
      const [x0, x1] = [lo + (range * i) / BINS, lo + (range * (i + 1)) / BINS];
      const lower = i === 0 ? 0 : cdf(quantiles, x0);
      raw.push({ x: i / BINS, w: 1 / BINS, h: Math.max(0, cdf(quantiles, x1) - lower) });
    }
  }
  const tallest = Math.max(0, ...raw.map((b) => b.h));
  const bars = tallest > 0 ? raw.map((b) => ({ ...b, h: b.h / tallest })) : [];
  return { bars, lo, hi, at };
}
