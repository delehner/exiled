<script lang="ts">
  import Hint from "./Hint.svelte";
  import { detectLocale, LOCALE_NAMES, LOCALES, setLocale, t, type MessageKey } from "./i18n/index.svelte";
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
    type LeagueList,
    type Settings,
    GAME_LANGUAGES,
    type ClientLanguage,
    type F2Opens,
    type GuideLayout,
  } from "./types";
  import HotkeyField from "./HotkeyField.svelte";
  import InventoryKeyField from "./InventoryKeyField.svelte";
  import Setting from "./Setting.svelte";
  import Chip from "./ui/Chip.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Section from "./ui/Section.svelte";
  import type { IconName } from "./Icon.svelte";
  import UpdateCheck from "./UpdateCheck.svelte";
  import AssistantSettings from "./AssistantSettings.svelte";
  import TelemetryToggle from "./TelemetryToggle.svelte";
  import { trackSettingsChange } from "./telemetry";
  import { loadMoney, short, unitNames } from "./moneyStore.svelte";
  import NumberField from "./ui/NumberField.svelte";
  import ConfirmAction from "./ui/ConfirmAction.svelte";
  import { isHardcoreLeague } from "./leagues";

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
  /** The league set here until the trade site stopped listing it (it ended). */
  let endedLeague = $state<string | null>(null);
  let loaded = $state(false);
  let error = $state<string | null>(null);
  let toggle = $state<HTMLInputElement | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    invoke<Settings>("get_settings")
      .then((s) => {
        // The backend moved an ended league back to automatic (either reply may come first).
        settings = endedLeague && s.league?.toLowerCase() === endedLeague.toLowerCase() ? { ...s, league: null } : s;
        rangeInput = s.trade_range_pct;
        logPathInput = s.log_path ?? "";
        leagueInput = settings.league ?? "";
        onchange?.(settings);
      })
      .catch((e: unknown) => (error = t("settings.loadFailed", { reason: errorText(e) })))
      .finally(() => (loaded = true));
  });

  // Suggestions only: without them (poe2scout down) the field still takes any name.
  $effect(() => {
    invoke<LeagueList>("get_leagues")
      .then((l) => {
        leagues = l.leagues;
        endedLeague = l.ended;
        // The backend moved an ended league back to automatic.
        if (l.ended && settings.league?.toLowerCase() === l.ended.toLowerCase()) settings = { ...settings, league: null };
      })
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
      trackSettingsChange(previous as unknown as Record<string, unknown>, settings as unknown as Record<string, unknown>);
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

  // Inventory icons (src-tauri/src/inventory.rs): remembered items and the calibration.
  let inventoryCount = $state(0);
  $effect(() => {
    invoke<number>("inventory_count")
      .then((n) => (inventoryCount = n))
      .catch(() => {});
  });

  function clearInventory() {
    invoke("inventory_clear")
      .then(() => (inventoryCount = 0))
      .catch((e) => console.warn("could not clear the inventory icons", e));
  }

  function calibrateInventory() {
    invoke("inventory_calibrate_start").catch((e) => console.warn("could not start the calibration", e));
  }

  function resetCalibration() {
    invoke("inventory_calibration_reset")
      .then(() => (settings = { ...settings, inventory_calibration: [] }))
      .catch((e) => console.warn("could not reset the calibration", e));
  }

  function onLauncherToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, launcher_enabled: e.currentTarget.checked });
  }

  function onStartWithWindowsToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, start_with_windows: e.currentTarget.checked });
  }

  function onLogToggle(e: Event & { currentTarget: HTMLInputElement }) {
    save({ ...settings, log_enabled: e.currentTarget.checked });
  }

  function onLogPath() {
    const path = logPathInput.trim();
    const next = path === "" ? null : path;
    if (next !== settings.log_path) save({ ...settings, log_path: next });
  }

  /** The picker's "Other…" entry: shows the field where any league name can be typed. */
  const OTHER_LEAGUE = "\u0000other";
  let typingLeague = $state(false);

  /** Every listed league, plus the one set when no source lists it (typed by hand). */
  const leagueChoices = $derived.by(() => {
    const names = leagues.map((l) => l.name);
    const set = settings.league;
    return set && !names.some((n) => n.toLowerCase() === set.toLowerCase()) ? [set, ...names] : names;
  });

  const leagueSelected = $derived.by(() => {
    if (typingLeague) return OTHER_LEAGUE;
    const set = settings.league;
    if (!set) return "";
    return leagueChoices.find((n) => n.toLowerCase() === set.toLowerCase()) ?? set;
  });

  function onLeaguePick(e: Event & { currentTarget: HTMLSelectElement }) {
    const value = e.currentTarget.value;
    if (value === OTHER_LEAGUE) {
      leagueInput = settings.league ?? "";
      typingLeague = true;
      return;
    }
    typingLeague = false;
    const next = value === "" ? null : value;
    if (next !== settings.league) save({ ...settings, league: next });
  }

  async function onLeague() {
    const name = leagueInput.trim();
    const next = name === "" ? null : name;
    if (next !== settings.league && !(await save({ ...settings, league: next }))) return;
    typingLeague = false;
  }

  function onRange() {
    // NumberField commits a whole number in range, or the previous value when emptied.
    const n = rangeInput === null ? NaN : Math.round(rangeInput);
    if (!Number.isFinite(n)) {
      rangeInput = settings.trade_range_pct;
      return;
    }
    const clamped = Math.min(TRADE_RANGE_MAX, Math.max(TRADE_RANGE_MIN, n));
    rangeInput = clamped;
    if (clamped !== settings.trade_range_pct) save({ ...settings, trade_range_pct: clamped });
  }

  const SECTIONS: { id: string; icon: IconName; label: MessageKey }[] = [
    { id: "settings-general", icon: "settings", label: "settings.section.general" },
    { id: "hotkeys-title", icon: "pointer", label: "settings.hotkeys" },
    { id: "settings-currency", icon: "price", label: "settings.currency" },
    { id: "settings-assistant", icon: "agent", label: "settings.section.assistant" },
    { id: "settings-privacy", icon: "build", label: "settings.section.privacy" },
    { id: "settings-updates", icon: "upgrades", label: "settings.section.updates" },
  ];
  function jump(id: string) {
    const el = document.getElementById(id);
    el?.scrollIntoView({ block: "start", behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
    el?.focus?.({ preventScroll: true });
  }

  function openSupportPage() {
    invoke("open_support_page").catch(() => {});
  }

  // The active guide's categories and cooldown steps (settings::ActiveGuideSettings).
  const GUIDE_CATEGORIES: { key: "zone" | "level" | "reminders" | "maps"; label: MessageKey }[] = [
    { key: "zone", label: "settings.activeGuide.zone" },
    { key: "level", label: "settings.activeGuide.level" },
    { key: "reminders", label: "settings.activeGuide.reminders" },
    { key: "maps", label: "settings.activeGuide.maps" },
  ];
  const GUIDE_COOLDOWNS = [30, 60, 90, 180, 300, 600, 900];
</script>

<section id="settings" class="settings" aria-labelledby="settings-title">
  <h2 id="settings-title">{t("settings.title")}</h2>
  <nav class="jump" aria-label={t("settings.jump")}>
    {#each SECTIONS as sec (sec.id)}
      <IconAction icon={sec.icon} size={16} label={t(sec.label)} onclick={() => jump(sec.id)} />
    {/each}
  </nav>

  <div id="settings-general" tabindex="-1"></div>
  <Setting>
    <label class="row">
      {t("settings.language")}
      <select value={settings.ui_language ?? ""} disabled={!loaded} onchange={onUiLanguage}>
        <option value="">{t("settings.language.system", { language: LOCALE_NAMES[detectLocale()] })}</option>
        {#each LOCALES as code (code)}<option value={code} lang={code}>{LOCALE_NAMES[code]}</option>{/each}
      </select>
    </label>
    {#snippet note()}{t("settings.language.note")}{/snippet}
  </Setting>

  <Setting>
    <label class="row">
      {t("settings.gameLanguage")}
      <select
        value={settings.game_language ?? ""}
        disabled={!loaded}
        onchange={onGameLanguage}
      >
        <option value="">{t("settings.gameLanguage.auto")}</option>
        {#each GAME_LANGUAGES as code (code)}<option value={code} lang={code}>{GAME_LANGUAGE_NAMES[code]}</option>{/each}
      </select>
    </label>
    {#snippet note()}{t("settings.gameLanguage.note")}{/snippet}
  </Setting>

  <Setting visible id="trade-note" short={t("settings.trade.short")}>
    <label class="row">
      <input aria-describedby="trade-note"
        type="checkbox"
        bind:this={toggle}
        checked={settings.trade_enabled}
        disabled={!loaded}
        onchange={onToggle}
      />
      {t("settings.trade")}
      <Chip tone="warn" glyph="▲">{t("settings.tag.sends")}</Chip>
    </label>
    {#snippet note()}
    <Rich text={t("settings.trade.note")}
      >{#snippet key()}{#if settings.hotkeys.price_check}(<kbd>{settings.hotkeys.price_check}</kbd>){/if}{/snippet}</Rich
    >
  {/snippet}
  </Setting>

  <label class="row">
    {t("settings.range")}
    <NumberField
      min={TRADE_RANGE_MIN}
      max={TRADE_RANGE_MAX}
      empty="previous"
      size={4}
      bind:value={rangeInput}
      disabled={!loaded || !settings.trade_enabled}
      oncommit={onRange}
    />
    %
  </label>

  <Setting>
    <label class="row path">
      {t("settings.league")}
      <select value={leagueSelected} disabled={!loaded} onchange={onLeaguePick}>
        <option value="">{currentLeague ? t("settings.league.current", { league: currentLeague }) : t("settings.league.currentUnknown")}</option>
        {#each leagueChoices as name (name)}<option value={name}>{name}</option>{/each}
        <option value={OTHER_LEAGUE}>{t("settings.league.other")}</option>
      </select>
      {#if typingLeague}
        <input
          type="text"
          bind:value={leagueInput}
          disabled={!loaded}
          onchange={onLeague}
          aria-label={t("settings.league.other")}
          spellcheck="false"
        />
      {/if}
    </label>
    {#if !settings.league && endedLeague && currentLeague}
      <p class="league-hc" role="status">{t("settings.league.ended", { ended: endedLeague, league: currentLeague })}</p>
    {/if}
    {#if !settings.league && currentLeague && isHardcoreLeague(currentLeague)}
      <!-- Never a silent hardcore fallback: only hardcore leagues are listed (no Standard). -->
      <p class="league-hc" role="status">{t("settings.league.hardcore", { league: currentLeague })}</p>
    {/if}
    {#snippet note()}{t("settings.league.note")}{/snippet}
  </Setting>

  <Setting visible id="log-note" short={t("settings.log.short")}>
    <label class="row">
      <input aria-describedby="log-note"
        type="checkbox"
        checked={settings.log_enabled}
        disabled={!loaded}
        onchange={onLogToggle}
      />
      {t("settings.log")}
      <Chip tone="ok" glyph="●">{t("settings.tag.local")}</Chip>
    </label>
    {#snippet note()}{t("settings.log.note")}{/snippet}
  </Setting>

  <Setting>
    <label class="row path">
      {t("settings.logPath")}
      <input
        type="text"
        bind:value={logPathInput}
        disabled={!loaded || !settings.log_enabled}
        onchange={onLogPath}
        placeholder={t("settings.logPath.auto")}
        spellcheck="false"
      />
    </label>
    {#snippet note()}
    <Rich text={t("settings.logPath.note")}>{#snippet path()}<code>logs\Client.txt</code>{/snippet}</Rich>
  {/snippet}
  </Setting>

  <Section id="hotkeys-title" title={t("settings.hotkeys")}>
    {#snippet actions()}<IconAction icon="reset" label={t("settings.hotkeys.reset")} tip={`${t("settings.hotkeys.reset")}: ${t("settings.hotkeys.note")}`} disabled={!loaded} onclick={() => saveHotkeys({ ...DEFAULT_HOTKEYS })} />{/snippet}
  </Section>
  <div role="group" aria-labelledby="hotkeys-title">
    {#each HOTKEY_ACTIONS as { action, label } (action)}
      <HotkeyField {action} label={t(label)} hotkeys={settings.hotkeys} disabled={!loaded} onsave={saveHotkeys} />
    {/each}
  </div>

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
  <p id="copy-note" class="note">{t("settings.copyItem.short")} <Hint tip={t("settings.copyItem.note")} name={t("common.moreInfo")} /></p>

  <Setting>
    <label class="row">
      {t("settings.f2Opens", { key: settings.hotkeys.price_check ?? t("hotkey.label.priceCheck") })}
      <select
        value={settings.f2_opens}
        disabled={!loaded}
        onchange={(e) => save({ ...settings, f2_opens: e.currentTarget.value as F2Opens })}
      >
        <option value="mini">{t("settings.f2Opens.mini")}</option>
        <option value="overlay">{t("settings.f2Opens.overlay")}</option>
      </select>
    </label>
    {#snippet note()}{t("settings.f2Opens.note")}{/snippet}
  </Setting>

  <Setting>
    <label class="row">
      <input
        type="checkbox"
        checked={settings.inventory_icons}
        disabled={!loaded}
        onchange={(e) => save({ ...settings, inventory_icons: e.currentTarget.checked })}
      />
      {t("settings.inventoryIcons")}
    </label>
    {#snippet note()}{t("settings.inventoryIcons.note")}{/snippet}
  </Setting>
  <Setting>
    <label class="row">
      <input
        type="checkbox"
        checked={settings.active_guide.enabled}
        disabled={!loaded}
        onchange={(e) => save({ ...settings, active_guide: { ...settings.active_guide, enabled: e.currentTarget.checked } })}
      />
      {t("settings.activeGuide")}
    </label>
    {#snippet note()}{t("settings.activeGuide.note")}{/snippet}
  </Setting>
  <div class="guide-row" role="group" aria-label={t("settings.activeGuide")}>
    {#each GUIDE_CATEGORIES as { key, label } (key)}
      <label class="row">
        <input
          type="checkbox"
          checked={settings.active_guide[key]}
          disabled={!loaded || !settings.active_guide.enabled}
          onchange={(e) => save({ ...settings, active_guide: { ...settings.active_guide, [key]: e.currentTarget.checked } })}
        />
        {t(label)}
      </label>
    {/each}
    <label class="row">
      {t("settings.activeGuide.cooldown")}
      <select
        value={String(settings.active_guide.cooldown_secs)}
        disabled={!loaded || !settings.active_guide.enabled}
        onchange={(e) => save({ ...settings, active_guide: { ...settings.active_guide, cooldown_secs: Number(e.currentTarget.value) } })}
      >
        {#each GUIDE_COOLDOWNS as secs (secs)}
          <option value={String(secs)}>{secs}</option>
        {/each}
      </select>
    </label>
  </div>
  <!-- The zone guide window (change `guide-window`): its own commands save it, never `save`. -->
  <Setting>
    <div class="row guide-window" role="group" aria-label={t("settings.guideWindow")}>
      <span>{t("settings.guideWindow")}</span>
      <select
        value={settings.guide_window?.layout ?? "horizontal"}
        disabled={!loaded || !settings.active_guide.enabled}
        aria-label={t("settings.guideWindow")}
        onchange={(e) => {
          const layout = e.currentTarget.value as GuideLayout;
          invoke<boolean>("hud_guide_layout", { layout })
            .then((ok) => {
              if (ok) settings = { ...settings, guide_window: { ...settings.guide_window, layout } };
            })
            .catch((err) => console.warn("could not change the guide layout", err));
        }}
      >
        <option value="horizontal">{t("settings.guideWindow.horizontal")}</option>
        <option value="vertical">{t("settings.guideWindow.vertical")}</option>
      </select>
      <button
        type="button"
        disabled={!loaded}
        onclick={() => invoke("guide_window_reset").catch((err) => console.warn("could not reset the guide window", err))}
      >
        {t("settings.guideWindow.reset")}
      </button>
    </div>
    {#snippet note()}{t("settings.guideWindow.note")}{/snippet}
  </Setting>
  {#if settings.active_guide.enabled && !settings.log_enabled}
    <p class="note flush">{t("settings.activeGuide.needsLog")}</p>
  {/if}

  <div class="inventory-row">
    <InventoryKeyField
      label={t("settings.inventoryKey")}
      value={settings.inventory_key}
      disabled={!loaded || !settings.inventory_icons}
      onsave={(key) => save({ ...settings, inventory_key: key })}
    />
    <span class="acts">
      <IconAction icon="target" label={t("settings.inventoryCalibrate")} disabled={!loaded || !settings.inventory_icons} onclick={calibrateInventory} />
      {#if settings.inventory_calibration.length > 0}
        <IconAction icon="undo" label={t("settings.inventoryCalibrate.reset")} onclick={resetCalibration} />
      {/if}
      <ConfirmAction
        label={inventoryCount > 0 ? `${t("settings.inventoryClear")} (${inventoryCount})` : t("settings.inventoryClear")}
        tip={`${t("settings.inventoryClear")}: ${t("settings.inventoryCount", { count: inventoryCount })}`}
        disabled={inventoryCount === 0}
        testid="clear-inventory"
        onconfirm={clearInventory}
      />
      <Hint tip={t("settings.inventoryCalibrate.note")} name={t("common.moreInfo")} />
    </span>
  </div>

  <fieldset class="hotkey-actions">
    <legend>{t("settings.hotkeyActions")} <Hint name={t("common.moreInfo")}><p>{t("settings.hotkeyActions.note")}</p><p>{t("settings.hotkeyActions.buy")}</p></Hint></legend>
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
  <p id="vendor-hotkey-note" class="note">{t("settings.vendorHotkey.short")} <Hint tip={t("settings.vendorHotkey.note")} name={t("common.moreInfo")} /></p>

  <Section id="settings-currency" tabindex={-1} title={t("settings.currency")} />
  <Setting>
    <label class="row">
      {t("settings.currency.unit")}
      <select value={settings.currency_units.default_unit} disabled={!loaded} onchange={onDefaultUnit}>
        {#each unitChoices as name (name)}<option value={name}>{short(name) === name ? name : `${name} (${short(name)})`}</option>{/each}
      </select>
    </label>
    {#snippet note()}{t("settings.currency.note")}{/snippet}
  </Setting>

  <Section title={t("settings.window")} />
  <Setting>
    <label class="row">
      {t("settings.scale")}
      <select value={settings.ui_scale_pct} disabled={!loaded} onchange={onScale}>
        {#each UI_SCALES as pct (pct)}<option value={pct}>{pct}%</option>{/each}
      </select>
    </label>
    {#snippet note()}{t("settings.scale.note")}{/snippet}
  </Setting>

  <Setting>
    <label class="row">
      {t("settings.textSize")}
      <select value={settings.text_size_pct} disabled={!loaded} onchange={onTextSize}>
        {#each TEXT_SIZES as pct (pct)}<option value={pct}>{pct}%{pct === 100 ? ` (${t("settings.textSize.default")})` : ""}</option>{/each}
      </select>
      <span class="aa" style:font-size="{settings.text_size_pct}%" aria-hidden="true">Aa</span>
    </label>
    {#snippet note()}{t("settings.textSize.note")}{/snippet}
  </Setting>

  <Setting>
    <label class="row">
      <input
        type="checkbox"
        checked={settings.launcher_enabled}
        disabled={!loaded}
        onchange={onLauncherToggle}
      />
      {t("settings.launcher")}
    </label>
    {#snippet note()}{t("settings.launcher.note")}{/snippet}
  </Setting>

  <Setting>
    <label class="row">
      <input
        type="checkbox"
        checked={settings.start_with_windows}
        disabled={!loaded}
        onchange={onStartWithWindowsToggle}
      />
      {t("settings.startWithWindows")}
    </label>
    {#snippet note()}{t("settings.startWithWindows.note")}{/snippet}
  </Setting>

  <div id="settings-assistant" tabindex="-1"><AssistantSettings {settings} {loaded} {save} /></div>

  <Section id="settings-privacy" tabindex={-1} title={t("settings.telemetry")} />
  <TelemetryToggle detailed />
  <p class="note">{t("settings.prices.disclosure")}</p>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div id="settings-updates" tabindex="-1"><UpdateCheck /></div>

  <p class="note flush">
    <button class="link" onclick={openSupportPage}>{t("settings.support")}</button>
  </p>
</section>

<style>
  .settings {
    margin-bottom: 8px;
    padding: var(--ui-pad-x);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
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
  .jump {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 0 0 var(--space-2);
    padding: 4px 0;
    background: var(--surface);
  }
  .settings :global([id][tabindex="-1"]),
  .settings :global(#hotkeys-title) {
    scroll-margin-top: 44px;
  }
  .jump {
    gap: 2px;
    border-bottom: 1px solid var(--ui-border-soft);
  }
  .acts {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  .aa {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--heading-fg);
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
    padding: var(--ui-pad-y) var(--ui-pad-x);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
  }
  .hotkey-actions legend {
    padding: 0 var(--space-2);
    font-weight: 600;
  }
  .guide-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    margin: 0 0 var(--space-2) var(--space-4);
  }
  .inventory-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-2);
  }
  .league-hc {
    margin: var(--space-1) 0 0;
    color: var(--warning, var(--text-muted));
    font-size: var(--fs-sm);
  }
</style>
