// Browser stand-in for @tauri-apps/api/core: answers invoke with fixture data.
import { COMMANDS } from "./fixtures";

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const answer = COMMANDS[cmd];
  if (answer === undefined) {
    console.warn("[mock] unhandled invoke", cmd, args);
    return null as T;
  }
  return (typeof answer === "function" ? (answer as (a: unknown) => unknown)(args) : structuredClone(answer)) as T;
}
