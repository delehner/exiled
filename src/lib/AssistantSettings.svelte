<script lang="ts">
  // The assistant's section of the settings: the player's own API key (BYOK, kept in the
  // Windows Credential Manager by the Rust side; this view never reads it back), the
  // model, and the two opt-ins, both off by default (ADR 0009).
  import { invoke } from "@tauri-apps/api/core";
  import type { Settings } from "./types";

  interface Props {
    settings: Settings;
    loaded: boolean;
    save: (next: Settings) => Promise<boolean>;
  }

  let { settings, loaded, save }: Props = $props();

  // Suggestions only; any id Anthropic accepts can be typed.
  const MODELS = [
    { id: "claude-sonnet-5-5", label: "Claude Sonnet 5.5: fast, good reasoning (default)" },
    { id: "claude-haiku-5-5", label: "Claude Haiku 5.5: fastest, cheapest" },
    { id: "claude-opus-5-5", label: "Claude Opus 5.5: strongest, slower" },
  ];

  let hasKey = $state<boolean | null>(null);
  let keyInput = $state("");
  let modelInput = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    invoke<boolean>("has_api_key")
      .then((h) => (hasKey = h))
      .catch((e: unknown) => (error = errorText(e)));
  });

  $effect(() => {
    modelInput = settings.assistant_model;
  });

  async function saveKey() {
    if (!keyInput.trim() || busy) return;
    busy = true;
    error = null;
    try {
      await invoke("set_api_key", { key: keyInput });
      keyInput = "";
      hasKey = true;
    } catch (e: unknown) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function removeKey() {
    busy = true;
    error = null;
    try {
      await invoke("clear_api_key");
      hasKey = false;
    } catch (e: unknown) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function openKeysPage() {
    invoke("open_api_key_page").catch((e: unknown) => (error = errorText(e)));
  }

  function onModel() {
    const model = modelInput.trim();
    if (model !== settings.assistant_model) save({ ...settings, assistant_model: model });
  }
</script>

<h3 id="assistant-title">Assistant (AI)</h3>
<div role="group" aria-labelledby="assistant-title">
  <p class="note flush">
    Ask about your build, prices, upgrades and levelling. It uses your own Anthropic API key: you pay Anthropic for
    what you use, exiled charges nothing. The key is kept in the Windows Credential Manager and sent only to
    Anthropic. Each question sends your message, your build and the items and prices the assistant looks up to
    Anthropic.
  </p>

  <div class="row">
    {#if hasKey === null}
      <span class="muted">Checking for a saved key…</span>
    {:else if hasKey}
      <span>Anthropic key saved.</span>
      <button class="link" disabled={busy} onclick={removeKey}>Remove key</button>
    {:else}
      <span class="muted">No key saved.</span>
      <button class="link" onclick={openKeysPage}>Get a key</button>
    {/if}
  </div>
  {#if hasKey === false}
    <label class="row path">
      API key
      <input
        type="password"
        bind:value={keyInput}
        disabled={busy}
        autocomplete="off"
        spellcheck="false"
        placeholder="Paste your key"
        onkeydown={(e) => e.key === "Enter" && saveKey()}
      />
      <button class="small" disabled={busy || !keyInput.trim()} onclick={saveKey}>Save</button>
    </label>
  {/if}

  <label class="row path">
    Model
    <input
      type="text"
      list="assistant-models"
      bind:value={modelInput}
      disabled={!loaded}
      onchange={onModel}
      placeholder="claude-sonnet-5-5"
      spellcheck="false"
    />
  </label>
  <datalist id="assistant-models">
    {#each MODELS as model (model.id)}<option value={model.id}>{model.label}</option>{/each}
  </datalist>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.assistant_trade}
      disabled={!loaded}
      onchange={(e) => save({ ...settings, assistant_trade: e.currentTarget.checked })}
      aria-describedby="assistant-trade-note"
    />
    Let the assistant search trade
  </label>
  <p id="assistant-trade-note" class="note">
    Off by default. When on, the assistant may run one trade search per question (the first item it prices), through
    the same rate limit, never retried. Only works while "Price rares with the trade site" is on{#if !settings.trade_enabled}
      (it is off){/if}.
  </p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.assistant_share_progress}
      disabled={!loaded}
      onchange={(e) => save({ ...settings, assistant_share_progress: e.currentTarget.checked })}
      aria-describedby="assistant-progress-note"
    />
    Share level and zone with the AI provider
  </label>
  <p id="assistant-progress-note" class="note">
    Off by default. When on, your character's level, class or ascendancy and current zone (with its area level), read
    from the game log, are sent to Anthropic when the assistant looks at your build or guide. Nothing else from the
    log, and never your character's name. Only works while "Read game log" is on{#if !settings.log_enabled}
      (it is off){/if}.
  </p>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  h3 {
    margin: 8px 0 2px;
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--accent);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
  }
  .note {
    margin: 0 0 6px 22px;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .note.flush {
    margin-left: 0;
  }
  .muted {
    color: var(--text-muted);
  }
  .path input {
    flex: 1;
    min-width: 0;
    padding: 1px 4px;
    font: inherit;
    font-size: var(--fs-xs);
    color: inherit;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .link {
    padding: 0;
    font: inherit;
    color: var(--accent);
    background: none;
    border: none;
    text-decoration: underline;
    cursor: pointer;
  }
  .small {
    padding: 1px 8px;
    font: inherit;
    font-size: var(--fs-xs);
    color: var(--accent);
    background: var(--chip-bg);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  button:disabled,
  input:disabled {
    opacity: 0.5;
    cursor: default;
  }
  input:focus-visible,
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .error {
    margin: 4px 0 0;
    font-size: var(--fs-xs);
    color: var(--danger);
  }
</style>
