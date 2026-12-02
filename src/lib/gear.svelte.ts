// The saved gear and the running capture, shared by the Build view's panels. Kept current by
// the backend's events; `refreshGear` reads it once when a view opens.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CaptureSession, GearCharacter, GearInfo } from "./types";

export const gear = $state<{ info: GearInfo | null; notice: "not_item" | "not_game" | "retry" | "finished" | null }>({ info: null, notice: null });

export async function refreshGear() {
  try {
    gear.info = await invoke<GearInfo>("get_gear");
  } catch (e) {
    console.warn("could not read the captured gear", e);
  }
}

let listening = false;

/** Starts listening to the backend (once). */
export function listenGear() {
  if (listening) return;
  listening = true;
  void refreshGear();
  void listen<GearInfo>("gear-changed", (e) => {
    gear.info = e.payload;
  });
  void listen<CaptureSession | null>("capture-state", (e) => {
    if (gear.info) gear.info = { ...gear.info, session: e.payload };
    gear.notice = null;
  });
  void listen<"not_item" | "not_game" | "retry" | "finished">("capture-notice", (e) => (gear.notice = e.payload));
}

export function activeCharacter(info: GearInfo | null): GearCharacter | null {
  return info?.characters.find((c) => c.name === info.active) ?? null;
}

/** Whole days since `at` (seconds since the epoch). */
export function ageDays(now: number, at: number): number {
  return Math.max(0, Math.floor((now - at) / 86400));
}
