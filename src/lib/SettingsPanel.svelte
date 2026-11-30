<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import {
    DEFAULT_HOTKEYS,
    DEFAULT_SETTINGS,
    HOTKEY_ACTIONS,
    SETTINGS_EVENT,
    TRADE_RANGE_MAX,
    TRADE_RANGE_MIN,
    UI_SCALES,
    type Hotkeys,
    type LeagueInfo,
    type Settings,
  } from "./types";
  import HotkeyField from "./HotkeyField.svelte";
  import UpdateCheck from "./UpdateCheck.svelte";
  import AssistantSettings from "./AssistantSettings.svelte";
  import TelemetryToggle from "./TelemetryToggle.svelte";
  import { loadMoney, short, unitNames } from "./money.svelte";

  interface Props {
    /** Called with the settings once loaded and after each save. */
    onchange?: (settings: Settings) => void;
  }

  let { onchange }: Props = $props();

  let settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  let rangeInput = $state<number | null>(DEFAULT_SETTINGS.trade_range_pct);
  let logPathInput = $state("");
  let leagueInput = $state("");
  let leagues = $state<LeagueInfo[]>([]);
  let loaded = $state(false);
  let error = $state<string | null>(null);
  let toggle = $state<HTMLInputElement | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    invoke<Settings>("get_settings")
      .then((s) => {
        settings = s;
        rangeInput = s.trade_range_pct;
        logPathInput = s.log_path ?? "";
        leagueInput = s.league ?? "";
        onchange?.(s);
      })
      .catch((e: unknown) => (error = `Could not load settings: ${errorText(e)}`))
      .finally(() => (loaded = true));
  });

  // Suggestions only: without them (poe2scout down) the field still takes any name.
  $effect(() => {
    invoke<LeagueInfo[]>("get_leagues")
      .then((l) => (leagues = l))
      .catch(() => (leagues = []));
  });

  $effect(() => {
    loadMoney();
  });

  const unitChoices = $derived.by(() => {
    const list = unitNames();
    const current = settings.currency_units.default_unit;
    return list.includes(current) ? list : [current, ...list];
  });

  function onDefaultUnit(e: Event) {
    const unit = (e.currentTarget as HTMLSelectElement).value;
    if (unit !== settings.currency_units.default_unit)
      save({ ...settings, currency_units: { ...settings.currency_units, default_unit: unit } });
  }

  const currentLeague = $derived(leagues.find((l) => l.current)?.name ?? null);

  $effect(() => {
    if (loaded) toggle?.focus();
  });

  /** Saves `next`; false (and the previous settings back) when the save failed. */
  async function save(next: Settings): Promise<boolean> {
    const previous = settings;
    settings = next;
    try {
      settings = await invoke<Settings>("set_settings", { settings: next });
      window.dispatchEvent(new CustomEvent<Settings>(SETTINGS_EVENT, { detail: $state.snapshot(settings) }));
      rangeInput = settings.trade_range_pct;
      logPathInput = settings.log_path ?? "";
      leagueInput = settings.league ?? "";
      error = null;
      onchange?.(settings);
      return true;
    } catch (e: unknown) {
      settings = previous;
      rangeInput = previous.trade_range_pct;
      logPathInput = previous.log_path ?? "";
      leagueInput = previous.league ?? "";
      error = `Could not save settings: ${errorText(e)}`;
      return false;
    }
  }

  const saveHotkeys = (hotkeys: Hotkeys) => save({ ...settings, hotkeys });

  function onCopyToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, copy_item: e.currentTarget.checked });
  }

  function onToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, trade_enabled: e.currentTarget.checked });
  }

  function onScale(e: Event & { currentTarget: HTMLSelectElement }) {
    save({ ...settings, ui_scale_pct: Number(e.currentTarget.value) });
  }

  function onLauncherToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, launcher_enabled: e.currentTarget.checked });
  }

  function onLogToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, log_enabled: e.currentTarget.checked });
  }

  function onLogPath() {
    const path = logPathInput.trim();
    const next = path === "" ? null : path;
    if (next !== settings.log_path) save({ ...settings, log_path: next });
  }

  function onLeague() {
    const name = leagueInput.trim();
    const next = name === "" ? null : name;
    if (next !== settings.league) save({ ...settings, league: next });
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
    The trade site API is unofficial and may be rate-limited. Item searches only happen when you press the
    price-check hotkey{#if settings.hotkeys.price_check} (<kbd>{settings.hotkeys.price_check}</kbd>){/if} or click
    Search again; the stat list is downloaded once when trade is turned on.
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

  <label class="row path">
    League
    <input
      type="text"
      list="league-options"
      bind:value={leagueInput}
      disabled={!loaded}
      onchange={onLeague}
      placeholder={currentLeague ? `Current (${currentLeague})` : "Current league (from poe2scout)"}
      spellcheck="false"
      aria-describedby="league-note"
    />
  </label>
  <datalist id="league-options">
    {#each leagues as league (league.name)}<option value={league.name}></option>{/each}
  </datalist>
  <p id="league-note" class="note">
    Leave empty to follow poe2scout's current league. On a league start, before poe2scout lists the new league,
    type its name as the trade site shows it.
  </p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.log_enabled}
      disabled={!loaded}
      onchange={onLogToggle}
      aria-describedby="log-note"
    />
    Read game log (Client.txt)
  </label>
  <p id="log-note" class="note">
    Off by default. When on, exiled reads the game's log file once a second, read-only, to show your
    character's level and the current zone. Only those lines are used; the file is never changed and nothing
    is sent anywhere.
  </p>

  <label class="row path">
    Client.txt path
    <input
      type="text"
      bind:value={logPathInput}
      disabled={!loaded || !settings.log_enabled}
      onchange={onLogPath}
      placeholder="Auto (Steam or standalone)"
      spellcheck="false"
      aria-describedby="log-path-note"
    />
  </label>
  <p id="log-path-note" class="note">
    Leave empty to look in the default Steam and standalone folders, or paste the full path to
    <code>logs\Client.txt</code> in the game folder.
  </p>

  <h3 id="hotkeys-title">Hotkeys</h3>
  <div role="group" aria-labelledby="hotkeys-title">
    {#each HOTKEY_ACTIONS as { action, label } (action)}
      <HotkeyField {action} {label} hotkeys={settings.hotkeys} disabled={!loaded} onsave={saveHotkeys} />
    {/each}
  </div>
  <p class="note flush">
    Click a hotkey and press the new keys. × turns a hotkey off.
    <button class="link" disabled={!loaded} onclick={() => saveHotkeys({ ...DEFAULT_HOTKEYS })}>Reset to defaults</button>
  </p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.copy_item}
      disabled={!loaded}
      onchange={onCopyToggle}
      aria-describedby="copy-note"
    />
    Copy the item for me
  </label>
  <p id="copy-note" class="note">
    On: with the mouse over an item in Path of Exile 2, the price-check hotkey makes exiled press Ctrl+C once
    in the game, then read the clipboard once. Only when the game window is in front, only on your key press,
    and nothing else is sent. Off: copy the item with Ctrl+C yourself, then press the hotkey. Windows only.
  </p>

  <h3>Currency</h3>
  <label class="row">
    Default unit
    <select value={settings.currency_units.default_unit} disabled={!loaded} onchange={onDefaultUnit} aria-describedby="unit-note">
      {#each unitChoices as name (name)}<option value={name}>{short(name) === name ? name : `${name} (${short(name)})`}</option>{/each}
    </select>
  </label>
  <p id="unit-note" class="note">
    Money and budgets in the Build, Craft, Upgrades and Wealth views use this unit until you pick another one there
    (each view remembers its own). Amounts are converted with poe2scout's current prices.
  </p>

  <h3>Window</h3>
  <label class="row">
    UI scale
    <select value={settings.ui_scale_pct} disabled={!loaded} onchange={onScale} aria-describedby="scale-note">
      {#each UI_SCALES as pct (pct)}<option value={pct}>{pct}%</option>{/each}
    </select>
  </label>
  <p id="scale-note" class="note">
    Makes the overlay's text and controls bigger or smaller (larger helps on 1440p and 4K screens). Drag an edge or
    the bottom-right corner to resize the window; its size and place are remembered.
  </p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.launcher_enabled}
      disabled={!loaded}
      onchange={onLauncherToggle}
      aria-describedby="launcher-note"
    />
    Show the launcher button
  </label>
  <p id="launcher-note" class="note">
    A small exiled button that stays on top of the game: click it to show or hide the overlay, drag it to move it.
    It glows when a price check result arrives. Clicking it sends nothing to the game.
  </p>

  <AssistantSettings {settings} {loaded} {save} />

  <h3>Telemetry</h3>
  <TelemetryToggle detailed />

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <UpdateCheck />
</section>

<style>
  .settings {
    margin-bottom: 8px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  h3 {
    margin: 8px 0 2px;
    font-size: var(--fs-xs);
    font-weight: 600;
    color: var(--accent);
  }
  .note.flush {
    margin-left: 0;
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
  .link:disabled {
    opacity: 0.5;
    cursor: default;
  }
  h2 {
    margin: 0 0 6px;
    font-size: var(--fs-sm);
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
  select {
    padding: 1px 4px;
    font: inherit;
    color: inherit;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  select:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  input[type="number"] {
    width: 3.5em;
    padding: 1px 4px;
    font: inherit;
    color: inherit;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  input:disabled {
    opacity: 0.5;
  }
  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .error {
    margin: 4px 0 0;
    font-size: var(--fs-xs);
    color: var(--danger);
  }
  kbd {
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    padding: 0 3px;
  }
</style>
