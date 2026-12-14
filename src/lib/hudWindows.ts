// The mini HUD's windows (src-tauri/src/hud.rs `Surface`, tauri.conf.json, capabilities/hud.json;
// change independent-overlay-windows): one per kind of view. The app and the design preview
// both pick the page and the window from here, so the preview renders each window as the app
// does; `npm test` (hudWindows.test.mjs) keeps this list, Rust and the config in step.

/** View kind (`hud::View`'s `kind`) → the label of the window that draws it. */
export const HUD_WINDOW_OF = {
  item: "hud",
  toast: "hud-toast",
  inventory: "hud-icons",
  calibrate: "hud-icons",
  guide: "hud-guide",
  pick: "hud-pick",
} as const;

export const HUD_WINDOWS: readonly string[] = [...new Set(Object.values(HUD_WINDOW_OF))];

/** Which page a window runs: the launcher button, a mini HUD window or the overlay. */
export function pageOf(label: string): "launcher" | "hud" | "overlay" {
  if (label === "launcher") return "launcher";
  return HUD_WINDOWS.includes(label) ? "hud" : "overlay";
}
