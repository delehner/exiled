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
    const locale = new URLSearchParams(location.search).get("locale");
    if (locale) return { ...(structuredClone(answer) as object), ui_language: locale === "pseudo" ? "en" : locale } as T;
  }
  return (typeof answer === "function" ? (answer as (a: unknown) => unknown)(args) : structuredClone(answer)) as T;
}
