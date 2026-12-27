// Bounded waits for the views (Personagem › Resumo, Melhorias): every backend call a screen waits
// for has a time limit, so no screen shows "Loading…" forever; past it the screen says so and
// offers to try again. Pure, so `npm test` covers it (bounded.test.mjs).
//
// Memory reads (the build, its saved price, the slot needs, the upgrades context) decide whether a
// screen shows at all, with READ_TIMEOUT_MS. The upgrades report plans a craft for every slot with
// the league's crafting data (about 1.5 s per slot, longer on a slow PC): it gets
// UPGRADES_TIMEOUT_MS and never holds back the rest of the screen.

/** Memory reads (build, price, needs, upgrades context). */
export const READ_TIMEOUT_MS = 15_000;
/** The upgrades report (`suggest_upgrades`). */
export const UPGRADES_TIMEOUT_MS = 90_000;

export type Settled<T> = { ok: true; value: T } | { ok: false; reason: "timeout" | "error"; error?: unknown };

/**
 * `promise` settled within `ms`: its value, its error, or a timeout when it is still pending then.
 * Never rejects and never waits longer than `ms` (the work itself goes on; its late answer is
 * dropped).
 */
export function settleWithin<T>(promise: Promise<T>, ms: number): Promise<Settled<T>> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ ok: false, reason: "timeout" }), ms);
    promise.then(
      (value) => {
        clearTimeout(timer);
        resolve({ ok: true, value });
      },
      (error: unknown) => {
        clearTimeout(timer);
        resolve({ ok: false, reason: "error", error });
      },
    );
  });
}
