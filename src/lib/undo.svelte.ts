// Undo for one-click destructive actions (change overlay-site-visual): the action is only
// pending while the toast is up (about 6 s). The views hide what it removes (`isPending`), so
// "Undo" just drops it and nothing was ever deleted; when the toast expires the same command
// as before runs. One pending action at a time: a new one, or an action that depends on the
// pending one (`flush`), commits it first.

export const UNDO_MS = 6000;

interface Job {
  id: number;
  key: string;
  message: string;
  commit: () => Promise<unknown>;
  onUndo?: () => void;
  onError?: (e: unknown) => void;
  timer: ReturnType<typeof setTimeout> | null;
  deadline: number;
  remaining: number;
}

/** What the toast shows, plus the keys still being committed (hidden until the command returns). */
export const undo = $state<{
  current: { id: number; key: string; message: string; remaining: number; paused: boolean } | null;
  committing: string[];
  /** Bumped after each commit, so a view opened during the toast reloads what changed. */
  revision: number;
}>({ current: null, committing: [], revision: 0 });

let job: Job | null = null;
let nextId = 1;

/** True while `key` is pending or being committed: the view shows it as already gone. */
export function isPending(key: string): boolean {
  return undo.current?.key === key || undo.committing.includes(key);
}

function arm(j: Job) {
  j.deadline = Date.now() + j.remaining;
  j.timer = setTimeout(() => void flush(), j.remaining);
}

/**
 * Starts an undoable action: commits any pending one first, then shows the toast. `commit`
 * runs the real command when the toast expires; `onUndo` restores anything changed eagerly.
 */
export async function deferDestructive(
  key: string,
  message: string,
  commit: () => Promise<unknown>,
  opts: { onUndo?: () => void; onError?: (e: unknown) => void } = {},
): Promise<void> {
  await flush();
  const j: Job = { id: nextId++, key, message, commit, ...opts, timer: null, deadline: 0, remaining: UNDO_MS };
  job = j;
  undo.current = { id: j.id, key, message, remaining: UNDO_MS, paused: false };
  arm(j);
}

/** Commits the pending action now (all of them, or only when it matches `key` or its prefix). */
export async function flush(key?: string): Promise<void> {
  const j = job;
  if (!j || (key !== undefined && !j.key.startsWith(key))) return;
  if (j.timer) clearTimeout(j.timer);
  job = null;
  undo.committing = [...undo.committing, j.key];
  undo.current = null;
  try {
    await j.commit();
  } catch (e) {
    if (j.onError) j.onError(e);
    else console.warn("could not finish the action", e);
  } finally {
    const i = undo.committing.indexOf(j.key);
    if (i >= 0) undo.committing = undo.committing.filter((_, n) => n !== i);
    undo.revision += 1;
  }
}

/** "Undo": drops the pending action; its command never runs. */
export function cancelPending(): void {
  const j = job;
  if (!j) return;
  if (j.timer) clearTimeout(j.timer);
  job = null;
  undo.current = null;
  j.onUndo?.();
}

/** Hover or focus on the toast: the countdown stops until they leave. */
export function pausePending(paused: boolean): void {
  const j = job;
  if (!j || !undo.current || undo.current.paused === paused) return;
  if (paused) {
    if (j.timer) clearTimeout(j.timer);
    j.timer = null;
    j.remaining = Math.max(500, j.deadline - Date.now());
  } else {
    arm(j);
  }
  undo.current = { ...undo.current, remaining: j.remaining, paused };
}

// Best effort when the page goes away with an action pending (the window is reloaded or
// closed): run it, as the toast would have. If it does not get through, nothing was deleted.
if (typeof window !== "undefined") window.addEventListener("pagehide", () => void flush());
