<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { DEFAULT_SETTINGS, TRADE_RANGE_MAX, TRADE_RANGE_MIN, type Settings } from "./types";
  import UpdateCheck from "./UpdateCheck.svelte";

  let settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  let rangeInput = $state<number | null>(DEFAULT_SETTINGS.trade_range_pct);
  let loaded = $state(false);
  let error = $state<string | null>(null);
  let toggle = $state<HTMLInputElement | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    invoke<Settings>("get_settings")
      .then((s) => {
        settings = s;
        rangeInput = s.trade_range_pct;
      })
      .catch((e: unknown) => (error = `Could not load settings: ${errorText(e)}`))
      .finally(() => (loaded = true));
  });

  $effect(() => {
    if (loaded) toggle?.focus();
  });

  async function save(next: Settings) {
    const previous = settings;
    settings = next;
    try {
      settings = await invoke<Settings>("set_settings", { settings: next });
      rangeInput = settings.trade_range_pct;
      error = null;
    } catch (e: unknown) {
      settings = previous;
      rangeInput = previous.trade_range_pct;
      error = `Could not save settings: ${errorText(e)}`;
    }
  }

  function onToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, trade_enabled: e.currentTarget.checked });
  }

  function onRange() {
    // bind:value on a number input yields number | null (null when empty).
    const n = rangeInput === null ? NaN : Math.round(rangeInput);
    if (!Number.isFinite(n)) {
      rangeInput = settings.trade_range_pct;
      return;
    }
    const clamped = Math.min(TRADE_RANGE_MAX, Math.max(TRADE_RANGE_MIN, n));
    rangeInput = clamped;
    if (clamped !== settings.trade_range_pct) save({ ...settings, trade_range_pct: clamped });
  }
</script>

<section id="settings" class="settings" aria-labelledby="settings-title">
  <h2 id="settings-title">Settings</h2>

  <label class="row">
    <input
      type="checkbox"
      bind:this={toggle}
      checked={settings.trade_enabled}
      disabled={!loaded}
      onchange={onToggle}
      aria-describedby="trade-note"
    />
    Price rares with the trade site
  </label>
  <p id="trade-note" class="note">
    The trade site API is unofficial and may be rate-limited. Item searches only happen when you press
    <kbd>Alt</kbd>+<kbd>D</kbd>; the stat list is downloaded once when trade is turned on.
  </p>

  <label class="row">
    Value range ±
    <input
      type="number"
      min={TRADE_RANGE_MIN}
      max={TRADE_RANGE_MAX}
      step="1"
      inputmode="numeric"
      bind:value={rangeInput}
      disabled={!loaded || !settings.trade_enabled}
      onchange={onRange}
    />
    %
  </label>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <UpdateCheck />
</section>

<style>
  .settings {
    margin-bottom: 8px;
    padding: 8px;
    border: 1px solid #3b2f1f;
    border-radius: 6px;
    background: rgba(40, 33, 24, 0.6);
  }
  h2 {
    margin: 0 0 6px;
    font-size: 12px;
    font-weight: 600;
    color: #c8a46a;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
  }
  .note {
    margin: 0 0 6px 22px;
    font-size: 11px;
    color: #9a9080;
  }
  input[type="number"] {
    width: 3.5em;
    padding: 1px 4px;
    font: inherit;
    color: inherit;
    background: #12100e;
    border: 1px solid #5c4a32;
    border-radius: 3px;
  }
  input:disabled {
    opacity: 0.5;
  }
  input:focus-visible {
    outline: 2px solid #c8a46a;
    outline-offset: 1px;
  }
  .error {
    margin: 4px 0 0;
    font-size: 11px;
    color: #e07a6a;
  }
  kbd {
    border: 1px solid #5c4a32;
    border-radius: 3px;
    padding: 0 3px;
  }
</style>
