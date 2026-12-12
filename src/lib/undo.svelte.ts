// The "Desfazer" toast (change overlay-ia-personagem-hub): every removal or edit the player makes
// offers an undo for a few seconds. One toast at a time: a new offer replaces the one shown (its
// action stays done). Drawn by src/lib/ui/UndoToast.svelte, mounted once by the shell.
//
//   offerUndo(t("build.edit.removed", { name }), () => restoreEdit(id), { icon: "trash-2" });
//
// Normally the action is done before the offer and `undo` puts things back. When the backend has no
// way back (forgetting a profile deletes its gear), pass `commit` instead of doing the action: it
// runs once when the toast expires, is dismissed or is replaced by a new offer, and never after
// "Desfazer" (then `undo` only restores the screen).
import type { LucideName } from "./ui/lucide";

/** How long a toast stays, in ms. */
export const UNDO_MS = 8000;

export interface UndoOffer {
  /** Increases with every offer; the toast's key. */
  id: number;
  /** What happened, already translated ("Pierce removida"). Short: one line. */
  message: string;
  /** Leading icon; `trash-2` by default. */
  icon: LucideName;
  /** Puts things back. May be async; a failure is logged and the toast closes. */
  undo: () => void | Promise<void>;
  /** The deferred action, if any: runs once unless the player undoes. */
  commit?: () => void | Promise<void>;
}

export const undoState = $state<{ current: UndoOffer | null; busy: boolean }>({ current: null, busy: false });

let seq = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let remaining = UNDO_MS;
let startedAt = 0;
let pointerIn = false;
let focusIn = false;
let held = false;

/** Runs the offer's deferred action once (errors logged). */
function settle(offer: UndoOffer | null) {
  const commit = offer?.commit;
  if (!offer || !commit) return;
  offer.commit = undefined;
  Promise.resolve()
    .then(commit)
    .catch((e) => console.warn("could not finish the action", e));
}

function arm(ms: number) {
  clearTimeout(timer);
  held = false;
  pointerIn = false;
  focusIn = false;
  remaining = ms;
  startedAt = Date.now();
  const id = undoState.current?.id;
  timer = setTimeout(() => {
    if (undoState.current?.id !== id) return;
    settle(undoState.current);
    undoState.current = null;
  }, ms);
}

/** Shows "<message> [Desfazer]" for `UNDO_MS`. Returns the offer's id. */
export function offerUndo(
  message: string,
  undo: () => void | Promise<void>,
  options: { icon?: LucideName; ms?: number; commit?: () => void | Promise<void> } = {},
): number {
  settle(undoState.current);
  const offer: UndoOffer = { id: ++seq, message, icon: options.icon ?? "trash-2", undo, commit: options.commit };
  undoState.current = offer;
  undoState.busy = false;
  arm(options.ms ?? UNDO_MS);
  return offer.id;
}

/** The toast's "Desfazer": runs the undo once and closes the toast. */
export async function runUndo(): Promise<void> {
  const offer = undoState.current;
  if (!offer || undoState.busy) return;
  undoState.busy = true;
  offer.commit = undefined;
  clearTimeout(timer);
  try {
    await offer.undo();
  } catch (e) {
    console.warn("could not undo", e);
  } finally {
    if (undoState.current?.id === offer.id) undoState.current = null;
    undoState.busy = false;
  }
}

/** Closes the toast (the action stays done). `id`: only if that offer is still the one shown. */
export function dismissUndo(id?: number): void {
  if (id !== undefined && undoState.current?.id !== id) return;
  clearTimeout(timer);
  settle(undoState.current);
  undoState.current = null;
}

/** Pauses the countdown while the pointer or the focus is on the toast (`via` says which moved);
 * it resumes once neither is. */
export function holdUndo(hold: boolean, via: "pointer" | "focus" = "pointer"): void {
  if (via === "pointer") pointerIn = hold;
  else focusIn = hold;
  hold = pointerIn || focusIn;
  if (!undoState.current || undoState.busy || hold === held) return;
  if (hold) {
    held = true;
    clearTimeout(timer);
    remaining = Math.max(0, remaining - (Date.now() - startedAt));
  } else {
    arm(Math.max(remaining, 2000));
  }
}
