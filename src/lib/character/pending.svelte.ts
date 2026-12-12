// Removals the backend cannot take back, held until their undo toast closes (change
// overlay-ia-personagem-hub): archiving a profile (`forget_character` deletes its gear), taking a
// captured item off a slot (`gear_restore`) and the build's local edits (`restore_build_target`,
// `remove_local_gem`: the item or gem cannot be set again without a new F2). The screens hide what
// is pending at once; the command runs when the toast expires, is dismissed or replaced, never
// after "Desfazer" (undo.svelte.ts, `commit`).
import { invoke } from "@tauri-apps/api/core";
import { SvelteSet } from "svelte/reactivity";
import { offerUndo } from "../undo.svelte";
import type { LucideName } from "../ui/lucide";

/** Keys hidden while their toast is up: `profile:<name>`, `slot:<slot>`, `target:<slot>`, `gem:<name>`. */
export const pending = new SvelteSet<string>();

/** Hides `key`, offers the undo and runs `command` once the toast goes without "Desfazer". */
export function removeLater(key: string, message: string, command: string, args: Record<string, unknown>, icon: LucideName = "trash-2") {
  pending.add(key);
  offerUndo(message, () => void pending.delete(key), {
    icon,
    commit: async () => {
      try {
        await invoke(command, args);
      } finally {
        pending.delete(key);
      }
    },
  });
}

/** The profile names being archived. */
export function archivedNames(): Set<string> {
  return new Set([...pending].filter((k) => k.startsWith("profile:")).map((k) => k.slice(8)));
}
