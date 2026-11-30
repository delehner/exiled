<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import {
    DEFAULT_SETTINGS,
    SETTINGS_EVENT,
    TRADE_RANGE_MAX,
    TRADE_RANGE_MIN,
    type LeagueInfo,
    type Settings,
  } from "./types";
  import UpdateCheck from "./UpdateCheck.svelte";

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

  const currentLeague = $derived(leagues.find((l) => l.current)?.name ?? null);

  $effect(() => {
    if (loaded) toggle?.focus();
  });

  async function save(next: Settings) {
    const previous = settings;
    settings = next;
    try {
      settings = await invoke<Settings>("set_settings", { settings: next });
      window.dispatchEvent(new CustomEvent<Settings>(SETTINGS_EVENT, { detail: $state.snapshot(settings) }));
      rangeInput = settings.trade_range_pct;
      logPathInput = settings.log_path ?? "";
      leagueInput = settings.league ?? "";
      error = null;
    } catch (e: unknown) {
      settings = previous;
      rangeInput = previous.trade_range_pct;
      logPathInput = previous.log_path ?? "";
      leagueInput = previous.league ?? "";
      error = `Could not save settings: ${errorText(e)}`;
    }
  }

  function onToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, trade_enabled: e.currentTarget.checked });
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
  .path input {
    flex: 1;
    min-width: 0;
    padding: 1px 4px;
    font: inherit;
    font-size: 11px;
    color: inherit;
    background: #12100e;
    border: 1px solid #5c4a32;
    border-radius: 3px;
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
