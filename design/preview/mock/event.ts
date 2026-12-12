// Browser stand-in for @tauri-apps/api/event: replays fixture events after listen, and lets
// the preview's own mocks emit (`mockEmit`, the guide window's toggles).
import { EVENTS } from "./fixtures";

type Handler<T> = (e: { event: string; payload: T }) => void;

const handlers = new Map<string, Set<Handler<unknown>>>();

export async function listen<T>(event: string, handler: Handler<T>): Promise<() => void> {
  const set = handlers.get(event) ?? new Set();
  handlers.set(event, set);
  set.add(handler as Handler<unknown>);
  const payload = EVENTS[event];
  if (payload !== undefined) setTimeout(() => handler({ event, payload: payload as T }), 30);
  return () => set.delete(handler as Handler<unknown>);
}

export async function emit(): Promise<void> {}

/** Sends `payload` to the page's listeners of `event` (preview only). */
export function mockEmit(event: string, payload: unknown): void {
  setTimeout(() => handlers.get(event)?.forEach((h) => h({ event, payload })), 0);
}
