// When the one-click consent screen shows (change one-click-consent): on the first run (never
// answered on this machine) while telemetry is off, and whenever the shipped terms changed under
// an earlier consent (`needs_consent`). Never while it is on. The answer ("Accept all", a choice
// by kind or "Not now") is remembered on this machine; the consent itself is in settings.json.
import type { TelemetryState } from "./domain";

/** The old first-run question's key: an answer to it counts, so nobody is asked twice. */
export const CONSENT_ASKED_KEY = "exiled.telemetry.asked";

export function consentWanted(state: TelemetryState | null, asked: boolean): boolean {
  if (state === null || state === "on") return false;
  return state === "needs_consent" || !asked;
}

export function readConsentAsked(): boolean {
  try {
    return globalThis.localStorage?.getItem(CONSENT_ASKED_KEY) === "1";
  } catch {
    // No storage: asking again next run is the safe side (telemetry stays off meanwhile).
    return false;
  }
}

export function markConsentAsked() {
  try {
    globalThis.localStorage?.setItem(CONSENT_ASKED_KEY, "1");
  } catch {
    // Private storage off: the screen just comes back next run.
  }
}
