/**
 * The answer of `price_guide_gear` for Guia › Níveis da build's "Precificar" (change
 * overlay-ia-personagem-hub, chunk C): a quote with a finite value, or "no price" for anything
 * else (null, missing value, NaN), so the panel says "sem preço" instead of crashing. Pure,
 * tested in gearPrice.test.mjs.
 */
import type { Quote } from "../types";

export type PricedOrNone = { state: "priced"; quote: Quote } | { state: "none" };

export function gearPriceOf(answer: unknown): PricedOrNone {
  const q = answer as Partial<Quote> | null | undefined;
  if (!q || typeof q !== "object" || typeof q.value !== "number" || !Number.isFinite(q.value)) return { state: "none" };
  return { state: "priced", quote: q as Quote };
}
