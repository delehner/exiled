// The pure logic of the undo toast (src/lib/undo.svelte.ts holds the reactive state the views
// read). One action is pending at a time; starting another one, or `flush`, takes the pending
// one out of the slot synchronously and queues its commit, so commits run one after another in
// the order the player asked for them and no click can overwrite or re-arm a pending action.
// Timers are injected so the tests can drive them.

export interface PendingView {
  id: number;
  key: string;
  message: string;
  paused: boolean;
}

export interface DeferOptions {
  onUndo?: () => void;
  onError?: (e: unknown) => void;
}

interface Job extends DeferOptions {
  id: number;
  key: string;
  message: string;
  commit: () => Promise<unknown>;
  timer: unknown;
  deadline: number;
  remaining: number;
}

export interface Clock {
  now: () => number;
  setTimeout: (fn: () => void, ms: number) => unknown;
  clearTimeout: (t: unknown) => void;
}

export interface UndoListener {
  /** The toast: the pending action, or null. */
  current: (view: PendingView | null) => void;
  /** Keys whose commit is queued or running: still shown as gone. */
  committing: (keys: string[]) => void;
  /** A commit finished (well or not). */
  committed: () => void;
}

export class UndoQueue {
  private job: Job | null = null;
  private nextId = 1;
  private queue: Promise<void> = Promise.resolve();
  private inFlight: string[] = [];
  private readonly ms: number;
  private readonly clock: Clock;
  private readonly on: UndoListener;

  constructor(ms: number, clock: Clock, on: UndoListener) {
    this.ms = ms;
    this.clock = clock;
    this.on = on;
  }

  /** The pending action's key, if any. */
  get pendingKey(): string | null {
    return this.job?.key ?? null;
  }

  /**
   * Starts an undoable action. The pending one (if any) is committed first; the same key
   * already pending is ignored (a double click). Resolves when the earlier commits are done.
   */
  defer(key: string, message: string, commit: () => Promise<unknown>, opts: DeferOptions = {}): Promise<void> {
    if (this.job?.key === key) return this.queue;
    const done = this.take();
    const j: Job = { id: this.nextId++, key, message, commit, ...opts, timer: null, deadline: 0, remaining: this.ms };
    this.job = j;
    this.arm(j);
    this.publish();
    return done;
  }

  /** Commits the pending action now if its key starts with `prefix` (any, without one). */
  flush(prefix?: string): Promise<void> {
    const j = this.job;
    if (j && (prefix === undefined || j.key.startsWith(prefix))) {
      const done = this.take();
      this.publish();
      return done;
    }
    return this.queue;
  }

  /** "Undo": the pending action is dropped and its command never runs. */
  cancel(): void {
    const j = this.job;
    if (!j) return;
    this.disarm(j);
    this.job = null;
    this.publish();
    j.onUndo?.();
  }

  /** Hover or focus on the toast stops the countdown; leaving starts it again. */
  pause(paused: boolean): void {
    const j = this.job;
    if (!j) return;
    if (paused && j.timer !== null) {
      this.disarm(j);
      j.remaining = Math.max(500, j.deadline - this.clock.now());
    } else if (!paused && j.timer === null) {
      this.arm(j);
    } else return;
    this.publish();
  }

  private arm(j: Job) {
    if (j.timer !== null) return;
    j.deadline = this.clock.now() + j.remaining;
    const id = j.id;
    j.timer = this.clock.setTimeout(() => {
      // Only the job this timer was armed for, and only while it is still the pending one.
      if (this.job?.id === id) void this.flush();
    }, j.remaining);
  }

  private disarm(j: Job) {
    if (j.timer !== null) this.clock.clearTimeout(j.timer);
    j.timer = null;
  }

  /** Takes the pending job out of the slot (synchronously) and queues its commit. */
  private take(): Promise<void> {
    const j = this.job;
    if (!j) return this.queue;
    this.disarm(j);
    this.job = null;
    this.inFlight = [...this.inFlight, j.key];
    this.on.committing(this.inFlight);
    this.queue = this.queue.then(async () => {
      try {
        await j.commit();
      } catch (e) {
        if (j.onError) j.onError(e);
        else console.warn("could not finish the action", e);
      } finally {
        const i = this.inFlight.indexOf(j.key);
        if (i >= 0) this.inFlight = this.inFlight.filter((_, n) => n !== i);
        this.on.committing(this.inFlight);
        this.on.committed();
      }
    });
    return this.queue;
  }

  private publish() {
    const j = this.job;
    this.on.current(j ? { id: j.id, key: j.key, message: j.message, paused: j.timer === null } : null);
  }
}
