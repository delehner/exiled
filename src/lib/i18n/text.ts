// Messages from Rust as a code and its values (`domain::Text`): shown in the overlay's
// language when the catalog has `rust.<code>`, else the English text that came with them.
import { t, type MessageKey } from "./index.svelte";
import { en } from "./locales/en";
import { slotName } from "./names";

export interface RustText {
  code: string;
  params: Record<string, string>;
}

export function textOf(text: RustText | null | undefined, english: string): string {
  if (!text) return english;
  const key = `rust.${text.code}`;
  if (!(key in en)) return english;
  const params = { ...text.params };
  // Slot names travel in English (Path of Building's); shown translated.
  if (params.slot) params.slot = slotName(params.slot);
  return t(key as MessageKey, params);
}
