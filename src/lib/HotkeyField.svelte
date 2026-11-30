<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { HotkeyAction, HotkeyCheck, HotkeyProblem, Hotkeys } from "./types";

  interface Props {
    action: HotkeyAction;
    label: string;
    hotkeys: Hotkeys;
    disabled: boolean;
    /** Saves the hotkeys; resolves to false when the save failed (the panel shows why). */
    onsave: (hotkeys: Hotkeys) => Promise<boolean>;
  }

  let { action, label, hotkeys, disabled, onsave }: Props = $props();

  let recording = $state(false);
  /** `pause_hotkeys` is in flight; a blur meanwhile cancels the recording before it starts. */
  let starting = false;
  let cancelled = false;
  let busy = $state(false);
  /** Modifiers held while recording, shown until a key completes the combination. */
  let partial = $state("");
  let problem = $state<HotkeyProblem | null>(null);
  let button = $state<HTMLButtonElement | null>(null);

  const MODIFIER_CODES = new Set([
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "AltRight",
    "ShiftLeft",
    "ShiftRight",
    "MetaLeft",
    "MetaRight",
    "OSLeft",
    "OSRight",
  ]);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  function modifiers(e: KeyboardEvent): string[] {
    const mods: string[] = [];
    if (e.ctrlKey) mods.push("Ctrl");
    if (e.altKey) mods.push("Alt");
    if (e.shiftKey) mods.push("Shift");
    if (e.metaKey) mods.push("Win");
    return mods;
  }

  async function start() {
    if (starting) return;
    problem = null;
    partial = "";
    starting = true;
    cancelled = false;
    try {
      // While recording, the current hotkeys must not fire (pressing one records it).
      await invoke("pause_hotkeys");
      if (cancelled || document.activeElement !== button) {
        // Focus left the field while pausing: don't stay recording unseen.
        await resume();
        return;
      }
      recording = true;
    } catch (e: unknown) {
      problem = { action, level: "error", message: `Could not record: ${errorText(e)}` };
    } finally {
      starting = false;
    }
  }

  function onBlur() {
    if (starting) cancelled = true;
    stop();
  }

  async function resume() {
    try {
      await invoke("resume_hotkeys");
    } catch (e: unknown) {
      console.warn("could not register the hotkeys again", e);
    }
  }

  /** Cancels a recording (Esc, click elsewhere). */
  async function stop() {
    if (!recording) return;
    recording = false;
    partial = "";
    await resume();
  }

  /** Checks and saves `keys` (null = off), then registers the saved hotkeys again. */
  async function finish(keys: string | null) {
    // Not recording any more, so the blur from disabling the button is not a cancel.
    recording = false;
    partial = "";
    busy = true;
    try {
      const check = await invoke<HotkeyCheck>("check_hotkeys", {
        hotkeys: { ...hotkeys, [action]: keys },
        edited: action,
      });
      const mine = check.problems.filter((p) => p.action === action);
      const error = mine.find((p) => p.level === "error");
      if (error) {
        problem = error;
        return;
      }
      problem = (await onsave(check.hotkeys)) ? (mine[0] ?? null) : null;
    } catch (e: unknown) {
      problem = { action, level: "error", message: errorText(e) };
    } finally {
      busy = false;
      // After the save, so the saved hotkeys are the ones registered.
      await resume();
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.code === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      stop();
      return;
    }
    if (MODIFIER_CODES.has(e.code)) {
      partial = modifiers(e).join("+");
      return;
    }
    finish([...modifiers(e), keyName(e)].join("+"));
  }

  /**
   * Letters and digits by what the key types (`e.key`), so QWERTZ/AZERTY players get the
   * letter printed on the key, which is also what Windows registers; other keys (and
   * shifted or AltGr characters) by the physical key code (`F5`, `Space`, `Digit1`). The
   * backend parses both and answers with the canonical form, or why it can't be used.
   */
  function keyName(e: KeyboardEvent): string {
    return /^[a-z0-9]$/i.test(e.key) ? e.key.toUpperCase() : e.code;
  }

  function onKeyup(e: KeyboardEvent) {
    if (recording && MODIFIER_CODES.has(e.code)) partial = modifiers(e).join("+");
  }

  $effect(() => {
    // Leaving the settings while recording puts the hotkeys back.
    return () => {
      if (recording) invoke("resume_hotkeys").catch(() => {});
    };
  });

  const current = $derived(hotkeys[action]);
  const describedBy = $derived(problem ? `hotkey-${action}-problem` : undefined);
</script>

<div class="field">
  <span class="label" id="hotkey-{action}-label">{label}</span>
  <button
    bind:this={button}
    class="keys"
    class:recording
    disabled={disabled || busy}
    onclick={() => (recording ? stop() : start())}
    onkeydown={onKeydown}
    onkeyup={onKeyup}
    onblur={onBlur}
    aria-labelledby="hotkey-{action}-label"
    aria-describedby={describedBy}
    aria-pressed={recording}
  >
    {#if recording}
      {partial ? `${partial}+…` : "Press keys… (Esc cancels)"}
    {:else if current}
      <kbd>{current}</kbd>
    {:else}
      Off
    {/if}
  </button>
  {#if current && !recording}
    <button class="clear" disabled={disabled || busy} onclick={() => finish(null)} aria-label="Turn off the {label} hotkey"
      >×</button
    >
  {/if}
</div>
{#if problem}
  <p id="hotkey-{action}-problem" class="problem {problem.level}" role={problem.level === "error" ? "alert" : undefined}>
    {problem.message}
  </p>
{/if}

<style>
  .field {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
  }
  .label {
    flex: 1;
  }
  .keys {
    min-width: 9em;
    padding: 1px 6px;
    font: inherit;
    font-size: var(--fs-xs);
    color: inherit;
    text-align: center;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    cursor: pointer;
  }
  .keys.recording {
    border-color: var(--accent);
    color: var(--accent);
  }
  .clear {
    padding: 0 4px;
    font: inherit;
    color: var(--text-muted);
    background: none;
    border: none;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  kbd {
    font: inherit;
  }
  .problem {
    margin: 0 0 6px;
    font-size: var(--fs-xs);
  }
  .problem.error {
    color: var(--danger);
  }
  .problem.warning {
    color: var(--accent);
  }
</style>
