import { DEFAULT_HOTKEYS, type Hotkeys } from "./types";

/**
 * The saved hotkeys, for hints anywhere in the overlay ("press Ctrl+Shift+Y"). App keeps it
 * current from `get_settings` and each save.
 */
export const currentHotkeys = $state<Hotkeys>({ ...DEFAULT_HOTKEYS });

export function setCurrentHotkeys(hotkeys: Hotkeys) {
  Object.assign(currentHotkeys, hotkeys);
}
