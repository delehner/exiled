// Removals the backend cannot take back, held until their undo toast closes (change
// overlay-ia-personagem-hub): archiving a profile (`forget_character` deletes its gear), taking a
// captured item off a slot (`gear_restore`) and the build's local edits (`restore_build_target`,
// `remove_local_gem`: the item or gem cannot be set again without a new F2). The screens hide what
// is pending at once; the command runs when the toast expires, is dismissed or replaced, never
// after "Desfazer" (undo.svelte.ts, `commit`).
//
// `gear_restore`, `restore_build_target` and `remove_local_gem` act on the character active when
// they run, so those removals belong to the character active when they were made: their keys carry
// it, and the command is skipped if another character is active by then. A switch made by hand
// settles the toast first (`settleBeforeSwitch`), so the removal still lands on its character.
import { invoke } from "@tauri-apps/api/core";
import { SvelteSet } from "svelte/reactivity";
import { dismissUndo, offerUndo, undoState } from "../undo.svelte";
import { gear } from "../gear.svelte";
import type { LucideName } from "../ui/lucide";

/** Keys hidden while their toast is up: `profile:<name>`, `<owner>:slot:<slot>`, `<owner>:target:<slot>`, `<owner>:gem:<name>`. */
export const pending = new SvelteSet<string>();

export type PendingKind = "slot" | "target" | "gem";

const ownKey = (owner: string | null | undefined, kind: PendingKind, id: string) => `${owner ?? ""}:${kind}:${id}`;

/** Whether the active character's `kind` `id` is being removed (hidden until its toast closes). */
export function isPending(kind: PendingKind, id: string): boolean {
  return pending.has(ownKey(gear.info?.active, kind, id));
}

function later(key: string, message: string, icon: LucideName, run: () => Promise<unknown>) {
  pending.add(key);
  offerUndo(message, () => void pending.delete(key), {
    icon,
    commit: async () => {
      try {
        await run();
      } catch (e) {
        console.warn("could not finish the removal", e);
      } finally {
        pending.delete(key);
      }
    },
  });
}

/** Takes the active character's `kind` `id` off with "Desfazer"; `command` runs when the toast closes, only if that character is still active. */
export function removeLater(kind: PendingKind, id: string, message: string, command: string, args: Record<string, unknown>, icon: LucideName = "trash-2") {
  const owner = gear.info?.active ?? null;
  later(ownKey(owner, kind, id), message, icon, async () => {
    if (!owner || gear.info?.active !== owner) return;
    await invoke(command, args);
  });
}

/** Archives a profile with "Desfazer": `forget_character` runs when the toast closes. */
export function archiveLater(name: string, message: string) {
  later(`profile:${name}`, message, "archive", () => invoke("forget_character", { name }));
}

/** The profile names being archived. */
export function archivedNames(): Set<string> {
  return new Set([...pending].filter((k) => k.startsWith("profile:")).map((k) => k.slice(8)));
}

/** Before a switch by hand: the toast's pending removal runs now (and is awaited), on the character it was made for. */
export async function settleBeforeSwitch(): Promise<void> {
  const offer = undoState.current;
  const commit = offer?.commit;
  if (offer) offer.commit = undefined;
  dismissUndo();
  if (commit) await commit();
}
