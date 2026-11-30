// Messages from Rust as a code and its values (`domain::Text`): shown in the overlay's
// language when the catalog has `rust.<code>`, else the English text that came with them.
import { i18n, t, type MessageKey } from "./index.svelte";
import { en } from "./locales/en";
import { slotName } from "./names";

export interface RustText {
  code: string;
  params: Record<string, string>;
  /** Parts that are messages themselves, put in place of `{name}`. */
  nested?: Record<string, RustText>;
  /** Parts of a list code (`list_and`, `list_or`, `list_unit`), in order. */
  items?: RustText[];
}

/** Catalog key of a code: `rust.<code>`, or the code itself when it names an area
 * (`error.no_league`, the pricing errors). */
const keyOf = (code: string) => (code.includes(".") ? code : `rust.${code}`);

const LISTS: Record<string, Intl.ListFormatType> = {
  list_and: "conjunction",
  list_or: "disjunction",
  list_unit: "unit",
};

/** Whether every code in `text` (and its parts) has a catalog entry. */
export function known(text: RustText): boolean {
  if (text.code !== "plain" && !(text.code in LISTS) && text.code !== "list_slash" && !(keyOf(text.code) in en)) return false;
  return Object.values(text.nested ?? {}).every(known) && (text.items ?? []).every(known);
}

/** `text` in the overlay's language; assumes `known(text)`. */
export function render(text: RustText): string {
  if (text.code === "plain") return text.params.text ?? "";
  const list = LISTS[text.code];
  if (text.code === "list_slash") return (text.items ?? []).map(render).join(" / ");
  // `join_and`, `join_or`...: the parts joined by the catalog's separator (" and ").
  if (text.code.startsWith("join_")) return (text.items ?? []).map(render).join(t(keyOf(text.code) as MessageKey));
  if (list) {
    const parts = (text.items ?? []).map(render);
    return new Intl.ListFormat(i18n.locale, { style: "long", type: list }).format(parts);
  }
  const params: Record<string, string> = { ...text.params };
  // Slot names travel in English (Path of Building's); shown translated.
  if (params.slot) params.slot = slotName(params.slot);
  for (const [name, part] of Object.entries(text.nested ?? {})) params[name] = render(part);
  return t(keyOf(text.code) as MessageKey, params);
}

export function textOf(text: RustText | null | undefined, english: string): string {
  if (!text || !known(text)) return english;
  return render(text);
}

/** Each text translated, or all the English lines when any is unknown (never a mix). */
export function textsOf(texts: RustText[] | null | undefined, english: string[]): string[] {
  if (!texts || texts.length !== english.length || !texts.every(known)) return english;
  return texts.map(render);
}
