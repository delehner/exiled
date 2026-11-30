// Game names (currencies, bases, uniques, gems) in the overlay's language, from the item
// text dictionary of that language when the app has it loaded (`get_game_names`); English
// otherwise, as the game's English client names them.
import { invoke } from "@tauri-apps/api/core";

let names = $state<Record<string, string>>({});
let loadedFor = "";

/** Loads the names for `locale` (once per locale; English needs none). */
export function loadGameNames(locale: string): void {
  if (locale === loadedFor) return;
  loadedFor = locale;
  if (locale === "en") {
    names = {};
    return;
  }
  invoke<Record<string, string>>("get_game_names", { language: locale })
    .then((found) => {
      if (loadedFor === locale) names = found;
    })
    .catch((e) => {
      console.warn("could not read the game names", e);
      names = {};
    });
}

/** `english` as the game names it in the overlay's language, or as is. */
export function gameName(english: string): string {
  return names[english] ?? english;
}
