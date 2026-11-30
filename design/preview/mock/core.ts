// Browser stand-in for @tauri-apps/api/core: answers invoke with fixture data.
import { COMMANDS } from "./fixtures";

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const answer = COMMANDS[cmd];
  if (answer === undefined) {
    console.warn("[mock] unhandled invoke", cmd, args);
    return null as T;
  }
  if (cmd === "get_settings") {
    // ?locale=<code> (or pseudo) in the preview: the overlay's language.
    const q = new URLSearchParams(location.search);
    const locale = q.get("locale");
    const textsize = Number(q.get("textsize")) || undefined;
    if (locale || textsize)
      return {
        ...(structuredClone(answer) as object),
        ...(locale ? { ui_language: locale === "pseudo" ? "en" : locale } : {}),
        ...(textsize ? { text_size_pct: textsize } : {}),
      } as T;
  }
  return (typeof answer === "function" ? (answer as (a: unknown) => unknown)(args) : structuredClone(answer)) as T;
}
