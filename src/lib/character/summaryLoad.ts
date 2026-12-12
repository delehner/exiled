// Personagem › Resumo: every call the screen waits for has a time limit, so it never shows
// "Loading…" forever. Pure, so `npm test` covers it (summaryLoad.test.mjs).
//
// The screen loads in two parts. The build, its saved price and the slot needs are memory reads:
// they decide whether the screen shows at all, with SUMMARY_TIMEOUT_MS. The next upgrade asks for
// the build-wide upgrades report, which plans a craft for every slot with the league's crafting
// data (tens of seconds on real data): it fills its own card later, with NEXT_UPGRADE_TIMEOUT_MS,
// and never holds back the equipment grid.

/** The memory reads of the summary (build, price, needs, upgrades context). */
export const SUMMARY_TIMEOUT_MS = 15_000;
/** The build-wide upgrades report behind the next-upgrade card. */
export const NEXT_UPGRADE_TIMEOUT_MS = 90_000;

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
