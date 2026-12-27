// The saved gear and the running capture, shared by the Build view's panels. Kept current by
// the backend's events; `refreshGear` reads it once when a view opens.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { READ_TIMEOUT_MS, settleWithin } from "./bounded";
import type { CaptureSession, GearCharacter, GearInfo, GearNote } from "./types";

export type CaptureNotice = "not_item" | "not_game" | "retry" | "finished" | "not_equipped" | "uncalibrated";

/** `press`: what the last F2 press on an equipment slot did with the gear (change gear-equipped-only).
 * `failed`: the last read of the gear did not answer in time or failed, with nothing to show
 * yet (the Character tab then says so with "Try again" instead of "Loading…" forever). */
export const gear = $state<{ info: GearInfo | null; notice: CaptureNotice | null; press: GearNote | null; failed: "timeout" | "error" | null }>({
  info: null,
  notice: null,
  press: null,
  failed: null,
});

/** Reads the gear once, within READ_TIMEOUT_MS (bounded.ts): never waits forever. */
export async function refreshGear() {
  gear.failed = null;
  const r = await settleWithin(invoke<GearInfo>("get_gear"), READ_TIMEOUT_MS);
  if (r.ok) {
    gear.info = r.value;
    return;
  }
  console.warn("could not read the captured gear", r.reason, r.error);
  if (!gear.info) gear.failed = r.reason;
}

let listening = false;

/** Starts listening to the backend (once). */
export function listenGear() {
  if (listening) return;
  listening = true;
  void refreshGear();
  void listen<GearInfo>("gear-changed", (e) => {
    gear.info = e.payload;
    gear.failed = null;
  });
  void listen<CaptureSession | null>("capture-state", (e) => {
    if (gear.info) gear.info = { ...gear.info, session: e.payload };
    gear.notice = null;
  });
  void listen<CaptureNotice>("capture-notice", (e) => (gear.notice = e.payload));
}

export function activeCharacter(info: GearInfo | null): GearCharacter | null {
  return info?.characters.find((c) => c.name === info.active) ?? null;
}

/** Whole days since `at` (seconds since the epoch). */
export function ageDays(now: number, at: number): number {
  return Math.max(0, Math.floor((now - at) / 86400));
}
