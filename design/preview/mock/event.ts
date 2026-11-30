// Browser stand-in for @tauri-apps/api/event: replays fixture events after listen.
import { EVENTS } from "./fixtures";

type Handler<T> = (e: { event: string; payload: T }) => void;

export async function listen<T>(event: string, handler: Handler<T>): Promise<() => void> {
  const payload = EVENTS[event];
  if (payload !== undefined) setTimeout(() => handler({ event, payload: payload as T }), 30);
  return () => {};
}

export async function emit(): Promise<void> {}
