<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { inventoryKeyOf } from "./inventoryKey";

  interface Props {
    label: string;
    value: string;
    disabled: boolean;
    /** Saves the key (canonical: a letter, a digit, F1–F12 or Tab). */
    onsave: (key: string) => void;
  }

  let { label, value, disabled, onsave }: Props = $props();

  // Records the next key press, like the hotkey fields: a letter is taken as the key, not
  // typed into a text box (where "B" after "I" read as "IB", an unusable key).
  let recording = $state(false);
  let starting = false;
  let cancelled = false;
  let button = $state<HTMLButtonElement | null>(null);

  async function start() {
    if (starting) return;
    starting = true;
    cancelled = false;
    try {
      // The registered hotkeys (F2, F3…) must not fire while a key is recorded.
      await invoke("pause_hotkeys");
      if (cancelled || document.activeElement !== button) {
        await resume();
        return;
      }
      recording = true;
    } catch (e: unknown) {
      console.warn("could not pause the hotkeys", e);
    } finally {
      starting = false;
    }
  }

  async function resume() {
    try {
      await invoke("resume_hotkeys");
    } catch (e: unknown) {
      console.warn("could not register the hotkeys again", e);
    }
  }

  async function stop() {
    if (!recording) return;
    recording = false;
    await resume();
  }

  function onBlur() {
    if (starting) cancelled = true;
    stop();
  }

  function onKeydown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.code === "Escape") {
      stop();
      return;
    }
    const key = inventoryKeyOf(e);
    // Anything else (a modifier, Space): keep waiting for a usable key.
    if (!key) return;
    stop();
    if (key !== value) onsave(key);
  }

  $effect(() => {
    return () => {
      if (recording) invoke("resume_hotkeys").catch(() => {});
    };
  });
</script>

<span class="label" id="inventory-key-label">{label}</span>
<button
  bind:this={button}
  class="key"
  class:recording
  {disabled}
  onclick={() => (recording ? stop() : start())}
  onkeydown={onKeydown}
  onblur={onBlur}
  aria-labelledby="inventory-key-label"
  aria-pressed={recording}
>
  {#if recording}{t("settings.inventoryKey.press")}{:else}<kbd>{value}</kbd>{/if}
</button>

<style>
  .label {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-body);
  }
  .key {
    flex: none;
    min-width: 64px;
    min-height: var(--tap);
    padding: 0 var(--gap-3);
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: var(--fs-body);
    font-weight: 700;
    letter-spacing: 0;
    color: var(--text);
    text-align: center;
    background: linear-gradient(180deg, var(--surface-2), var(--surface-sunken));
    border: 1px solid var(--line-strong);
    border-bottom-width: 3px;
    border-radius: var(--radius-sm);
    cursor: pointer;
  }
  .key kbd {
    font: inherit;
    background: none;
    border: 0;
    padding: 0;
  }
  .key.recording {
    font-family: var(--font-ui);
    font-weight: 400;
    border-color: var(--primary-strong);
    color: var(--primary-strong);
  }
</style>
