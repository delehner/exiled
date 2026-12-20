import { invoke } from "@tauri-apps/api/core";
import { latestOnly } from "./latestOnly";
import { mergeChanges } from "./settingsMerge";
import type { Settings } from "./types";

/**
 * Saves the change from `base` (the copy the screen holds) to `next` on top of the settings
 * saved now, so a stale copy never puts back an older value of another field (the inventory
 * key, the guide window, the telemetry consent). Returns the saved settings, or `null` when a
 * newer save started meanwhile: the screen keeps its newer copy and shows that save's answer
 * (the latest wins, no flicker back to an older value). Every caller skips a `null`.
 */
export const saveSettings: (base: Settings, next: Settings) => Promise<Settings | null> = latestOnly(saveQueued);

function saveQueued(base: Settings, next: Settings): Promise<Settings> {
  // One save at a time: a save reads the settings only after the one before it was written,
  // so two quick changes both land.
  const run = queue.then(async () => {
    const current = await invoke<Settings>("get_settings");
    return invoke<Settings>("set_settings", { settings: mergeChanges(current, base, next) });
  });
  queue = run.catch(() => undefined);
  return run;
}

let queue: Promise<unknown> = Promise.resolve();
