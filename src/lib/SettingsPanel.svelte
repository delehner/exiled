<script lang="ts">
  import { detectLocale, LOCALE_NAMES, LOCALES, setLocale, t } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { GAME_LANGUAGE_NAMES } from "./i18n/names";
  import { invoke } from "@tauri-apps/api/core";
  import {
    DEFAULT_HOTKEYS,
    DEFAULT_SETTINGS,
    HOTKEY_ACTIONS,
    SETTINGS_EVENT,
    TRADE_RANGE_MAX,
    TRADE_RANGE_MIN,
    TEXT_SIZES,
    UI_SCALES,
    type Hotkeys,
    type LeagueInfo,
    type Settings,
    GAME_LANGUAGES,
    type ClientLanguage,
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
      .catch((e: unknown) => (error = t("settings.loadFailed", { reason: errorText(e) })))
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
      error = t("settings.saveFailed", { reason: errorText(e) });
      return false;
    }
  }

  const saveHotkeys = (hotkeys: Hotkeys) => save({ ...settings, hotkeys });

  function onCopyToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, copy_item: e.currentTarget.checked });
  }

  function onVendorHotkeyToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, vendor_hotkey: e.currentTarget.checked });
  }

  function onToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, trade_enabled: e.currentTarget.checked });
  }

  function onScale(e: Event & { currentTarget: HTMLSelectElement }) {
    save({ ...settings, ui_scale_pct: Number(e.currentTarget.value) });
  }

  function onTextSize(e: Event & { currentTarget: HTMLSelectElement }) {
    save({ ...settings, text_size_pct: Number(e.currentTarget.value) });
  }

  function onUiLanguage(e: Event & { currentTarget: HTMLSelectElement }) {
    const value = e.currentTarget.value;
    const next = value === "" ? null : value;
    // Shown at once; saved with the rest (App and the launcher read it on load and on save).
    setLocale(next);
    save({ ...settings, ui_language: next });
  }

  function onGameLanguage(e: Event & { currentTarget: HTMLSelectElement }) {
    const value = e.currentTarget.value;
    save({ ...settings, game_language: value === "" ? null : (value as ClientLanguage) });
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

  function openSupportPage() {
    invoke("open_support_page").catch(() => {});
  }
</script>

<section id="settings" class="settings" aria-labelledby="settings-title">
  <h2 id="settings-title">{t("settings.title")}</h2>

  <label class="row">
    {t("settings.language")}
    <select value={settings.ui_language ?? ""} disabled={!loaded} onchange={onUiLanguage} aria-describedby="language-note">
      <option value="">{t("settings.language.system", { language: LOCALE_NAMES[detectLocale()] })}</option>
      {#each LOCALES as code (code)}<option value={code} lang={code}>{LOCALE_NAMES[code]}</option>{/each}
    </select>
  </label>
  <p id="language-note" class="note">{t("settings.language.note")}</p>

  <label class="row">
    {t("settings.gameLanguage")}
    <select
      value={settings.game_language ?? ""}
      disabled={!loaded}
      onchange={onGameLanguage}
      aria-describedby="game-language-note"
    >
      <option value="">{t("settings.gameLanguage.auto")}</option>
      {#each GAME_LANGUAGES as code (code)}<option value={code} lang={code}>{GAME_LANGUAGE_NAMES[code]}</option>{/each}
    </select>
  </label>
  <p id="game-language-note" class="note">{t("settings.gameLanguage.note")}</p>

  <label class="row">
    <input
      type="checkbox"
      bind:this={toggle}
      checked={settings.trade_enabled}
      disabled={!loaded}
      onchange={onToggle}
      aria-describedby="trade-note"
    />
    {t("settings.trade")}
  </label>
  <p id="trade-note" class="note">
    <Rich text={t("settings.trade.note")}
      >{#snippet key()}{#if settings.hotkeys.price_check}(<kbd>{settings.hotkeys.price_check}</kbd>){/if}{/snippet}</Rich
    >
  </p>

  <label class="row">
    {t("settings.range")}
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
    {t("settings.league")}
    <input
      type="text"
      list="league-options"
      bind:value={leagueInput}
      disabled={!loaded}
      onchange={onLeague}
      placeholder={currentLeague ? t("settings.league.current", { league: currentLeague }) : t("settings.league.currentUnknown")}
      spellcheck="false"
      aria-describedby="league-note"
    />
  </label>
  <datalist id="league-options">
    {#each leagues as league (league.name)}<option value={league.name}></option>{/each}
  </datalist>
  <p id="league-note" class="note">{t("settings.league.note")}</p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.log_enabled}
      disabled={!loaded}
      onchange={onLogToggle}
      aria-describedby="log-note"
    />
    {t("settings.log")}
  </label>
  <p id="log-note" class="note">{t("settings.log.note")}</p>

  <label class="row path">
    {t("settings.logPath")}
    <input
      type="text"
      bind:value={logPathInput}
      disabled={!loaded || !settings.log_enabled}
      onchange={onLogPath}
      placeholder={t("settings.logPath.auto")}
      spellcheck="false"
      aria-describedby="log-path-note"
    />
  </label>
  <p id="log-path-note" class="note">
    <Rich text={t("settings.logPath.note")}>{#snippet path()}<code>logs\Client.txt</code>{/snippet}</Rich>
  </p>

  <h3 id="hotkeys-title">{t("settings.hotkeys")}</h3>
  <div role="group" aria-labelledby="hotkeys-title">
    {#each HOTKEY_ACTIONS as { action, label } (action)}
      <HotkeyField {action} label={t(label)} hotkeys={settings.hotkeys} disabled={!loaded} onsave={saveHotkeys} />
    {/each}
  </div>
  <p class="note flush">
    {t("settings.hotkeys.note")}
    <button class="link" disabled={!loaded} onclick={() => saveHotkeys({ ...DEFAULT_HOTKEYS })}>{t("settings.hotkeys.reset")}</button>
  </p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.copy_item}
      disabled={!loaded}
      onchange={onCopyToggle}
      aria-describedby="copy-note"
    />
    {t("settings.copyItem")}
  </label>
  <p id="copy-note" class="note">{t("settings.copyItem.note")}</p>

  <fieldset class="hotkey-actions" aria-describedby="hotkey-actions-note">
    <legend>{t("settings.hotkeyActions")}</legend>
    <p id="hotkey-actions-note" class="note flush">{t("settings.hotkeyActions.note")}</p>
    <label class="row">
      <input type="checkbox" checked={settings.hotkey_check_price} disabled={!loaded} onchange={(e) => save({ ...settings, hotkey_check_price: e.currentTarget.checked })} />
      {t("settings.hotkeyActions.price")}
    </label>
    <label class="row">
      <input type="checkbox" checked={settings.hotkey_show_listings} disabled={!loaded} onchange={(e) => save({ ...settings, hotkey_show_listings: e.currentTarget.checked })} />
      {t("settings.hotkeyActions.listings")}
    </label>
    <label class="row">
      <input type="checkbox" checked={settings.hotkey_open_craft} disabled={!loaded} onchange={(e) => save({ ...settings, hotkey_open_craft: e.currentTarget.checked })} />
      {t("settings.hotkeyActions.craft")}
    </label>
    <label class="row">
      <input type="checkbox" checked={settings.hotkey_update_wealth} disabled={!loaded} onchange={(e) => save({ ...settings, hotkey_update_wealth: e.currentTarget.checked })} />
      {t("settings.hotkeyActions.wealth")}
    </label>
    <p class="note flush">{t("settings.hotkeyActions.buy")}</p>
  </fieldset>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.vendor_hotkey}
      disabled={!loaded}
      onchange={onVendorHotkeyToggle}
      aria-describedby="vendor-hotkey-note"
    />
    {t("settings.vendorHotkey")}
  </label>
  <HotkeyField
    action="vendor_search"
    label={t("hotkey.label.vendorSearch")}
    hotkeys={settings.hotkeys}
    disabled={!loaded || !settings.vendor_hotkey}
    onsave={saveHotkeys}
  />
  <p id="vendor-hotkey-note" class="note">{t("settings.vendorHotkey.note")}</p>

  <h3>{t("settings.currency")}</h3>
  <label class="row">
    {t("settings.currency.unit")}
    <select value={settings.currency_units.default_unit} disabled={!loaded} onchange={onDefaultUnit} aria-describedby="unit-note">
      {#each unitChoices as name (name)}<option value={name}>{short(name) === name ? name : `${name} (${short(name)})`}</option>{/each}
    </select>
  </label>
  <p id="unit-note" class="note">{t("settings.currency.note")}</p>

  <h3>{t("settings.window")}</h3>
  <label class="row">
    {t("settings.scale")}
    <select value={settings.ui_scale_pct} disabled={!loaded} onchange={onScale} aria-describedby="scale-note">
      {#each UI_SCALES as pct (pct)}<option value={pct}>{pct}%</option>{/each}
    </select>
  </label>
  <p id="scale-note" class="note">{t("settings.scale.note")}</p>

  <label class="row">
    {t("settings.textSize")}
    <select value={settings.text_size_pct} disabled={!loaded} onchange={onTextSize} aria-describedby="text-size-note">
      {#each TEXT_SIZES as pct (pct)}<option value={pct}>{pct}%{pct === 100 ? ` (${t("settings.textSize.default")})` : ""}</option>{/each}
    </select>
  </label>
  <p id="text-size-note" class="note">{t("settings.textSize.note")}</p>

  <label class="row">
    <input
      type="checkbox"
      checked={settings.launcher_enabled}
      disabled={!loaded}
      onchange={onLauncherToggle}
      aria-describedby="launcher-note"
    />
    {t("settings.launcher")}
  </label>
  <p id="launcher-note" class="note">{t("settings.launcher.note")}</p>

  <AssistantSettings {settings} {loaded} {save} />

  <h3>{t("settings.telemetry")}</h3>
  <TelemetryToggle detailed />

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <UpdateCheck />

  <p class="note flush">
    <button class="link" onclick={openSupportPage}>{t("settings.support")}</button>
  </p>
</section>

<style>
  .settings {
    margin-bottom: 8px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
  .note.flush {
    margin-left: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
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
  .hotkey-actions {
    margin: var(--space-3) 0 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .hotkey-actions legend {
    padding: 0 var(--space-2);
    font-weight: 600;
  }
</style>
