// Undo for one-click destructive actions (change overlay-site-visual): the action is only
// pending while the toast is up (about 6 s). The views hide what it removes (`isPending`), so
// "Undo" just drops it and nothing was ever deleted; when the toast expires the same command
// as before runs. One pending action at a time; the queue logic is in undoQueue.ts.
//
// Quitting from the tray commits the pending action first: the backend sends `flush-pending`
// and waits briefly for `pending_flushed` (src-tauri/src/lib.rs). A crash or a killed process
// leaves it undone, which is the safe side: nothing was deleted.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { UndoQueue, type DeferOptions, type PendingView } from "./undoQueue";

export const UNDO_MS = 6000;

/** What the toast shows, plus the keys still being committed (hidden until the command returns). */
export const undo = $state<{
  current: PendingView | null;
  committing: string[];
  /** Bumped after each commit, so a view opened during the toast reloads what changed. */
  revision: number;
}>({ current: null, committing: [], revision: 0 });

const queue = new UndoQueue(
  UNDO_MS,
  { now: () => Date.now(), setTimeout: (fn, ms) => setTimeout(fn, ms), clearTimeout: (t) => clearTimeout(t as ReturnType<typeof setTimeout>) },
  {
    current: (v) => (undo.current = v),
    committing: (keys) => (undo.committing = keys),
    committed: () => (undo.revision += 1),
  },
);

/** True while `key` is pending or being committed: the view shows it as already gone. */
export function isPending(key: string): boolean {
  return undo.current?.key === key || undo.committing.includes(key);
}

/**
 * Starts an undoable action: the pending one is committed first, then the toast shows this
 * one. `commit` runs the real command when the toast expires; `onUndo` restores anything
 * changed eagerly. Resolves when the earlier commits are done.
 */
export function deferDestructive(key: string, message: string, commit: () => Promise<unknown>, opts: DeferOptions = {}): Promise<void> {
  return queue.defer(key, message, commit, opts);
}

/** Commits the pending action now (any, or only when its key starts with `prefix`) and waits for every commit. */
export function flush(prefix?: string): Promise<void> {
  return queue.flush(prefix);
}

/** "Undo": drops the pending action; its command never runs. */
export function cancelPending(): void {
  queue.cancel();
}

/** Hover or focus on the toast: the countdown stops until they leave. */
export function pausePending(paused: boolean): void {
  queue.pause(paused);
}

if (typeof window !== "undefined") {
  void listen("flush-pending", async () => {
    await queue.flush();
    await invoke("pending_flushed").catch(() => {});
  });
}
