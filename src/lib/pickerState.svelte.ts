// Whether the character switcher is open (changes character-profiles, overlay-ia-personagem-hub):
// the strip's "Trocar", the pick_character hotkey and the Guide's and Wealth's "which character?"
// links open it. It is a Personagem screen (src/lib/character/Switcher.svelte); with no character
// the Personagem tab is the chooser itself.
import { navigate, nav } from "./nav.svelte";

export const picker = $state<{ open: boolean }>({ open: false });

/** Opens Personagem on the switcher (or the chooser, with no character). */
export function openPicker() {
  if (nav.route.view !== "character") navigate({ view: "character" });
  picker.open = true;
}
