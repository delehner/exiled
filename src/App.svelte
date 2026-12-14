<script lang="ts">
  import { saveSettings } from "./lib/settingsSave";
  import { applyTextSize, followTextSize } from "./lib/textSize";
  import { i18n, setLocale, t, type MessageKey } from "./lib/i18n/index.svelte";
  import IconAction from "./lib/ui/IconAction.svelte";
  import { picker } from "./lib/pickerState.svelte";
  import Hint from "./lib/Hint.svelte";
  import Rich from "./lib/i18n/Rich.svelte";
  import { loadGameNames } from "./lib/i18n/gameNames.svelte";
  import { hotkeyActionName } from "./lib/i18n/names";
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import {
    DEFAULT_SETTINGS,
    type CheckEvent,
    type HotkeyIssue,
    type HudShown,
    type LogStatus,
    type Rarity,
    type Settings,
    SETTINGS_EVENT,
  } from "./lib/types";
  import {
    activeTab,
    back,
    characterTab,
    isSubScreen,
    nav,
    navigate,
    openTab,
    showPriceCheck,
    telemetryView,
    type Tab,
  } from "./lib/nav.svelte";
  import { checkArrived, hub, loadListings, resetHub } from "./lib/itemHubStore.svelte";
  import { gear, listenGear } from "./lib/gear.svelte";
  import { currentHotkeys, setCurrentHotkeys } from "./lib/hotkeys.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";
  import FilterPanel from "./lib/FilterPanel.svelte";
  import CraftPanel from "./lib/CraftPanel.svelte";
  import CraftSources from "./lib/CraftSources.svelte";
  import AgentPanel from "./lib/AgentPanel.svelte";
  import ConsentScreen from "./lib/ConsentScreen.svelte";
  import { trackView, trackVisible } from "./lib/telemetry";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { APP_ICON } from "./lib/appIcon";
  import { summary as hudLine } from "./lib/hud";
  import LucideIcon from "./lib/ui/LucideIcon.svelte";
  import type { LucideName } from "./lib/ui/lucide";
  import UndoToast from "./lib/ui/UndoToast.svelte";
  import { undoState } from "./lib/undo.svelte";
  import CharacterStrip from "./lib/shell/CharacterStrip.svelte";
  import CharacterTab from "./lib/tabs/CharacterTab.svelte";
  import PriceTab from "./lib/tabs/PriceTab.svelte";
  import GuideTab from "./lib/tabs/GuideTab.svelte";
  import WealthTab from "./lib/tabs/WealthTab.svelte";
  import SettingsTab from "./lib/tabs/SettingsTab.svelte";

  let check = $state<CheckEvent | null>(null);
  let clickThrough = $state(false);
  let hotkeyIssues = $state<HotkeyIssue[]>([]);
  // For the hints (price-check keys, copy on or off); kept current by the settings panel.
  let settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  // Dismissed for this session only; the tray menu still lists the issues.
  let hotkeyWarningDismissed = $state(false);
  let logStatus = $state<LogStatus>({ kind: "off" });
  // Plain variable: only read in callbacks, not rendered.
  let logEventSeen = false;

  $effect(() => {
    listenGear();
  });

  // Usage telemetry (only with the "Uso do app" toggle on, enforced in Rust): the view opened and
  // the time in it; time while the overlay is hidden is not counted.
  $effect(() => {
    trackView(telemetryView(nav.route));
  });
  $effect(() => {
    const onVisibility = () => trackVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  });

  /** Personagem shows the running capture (Resumo, Build and Equip. show Equip. while one runs; not the switcher). */
  const onBuildPanel = $derived(nav.route.view === "character" && characterTab(nav.route) !== "upgrades" && !picker.open);
  // A guided gear capture belongs to the Build panel: leaving it ends the walk (the backend also ends it
  // when the overlay hides or sits idle), and while one runs a banner says so on every view.
  $effect(() => {
    if (!onBuildPanel && gear.info?.session) invoke("capture_cancel").catch(() => {});
  });
  // F2 with the full overlay read nothing because the game was not in front, shown briefly.
  // (Mini HUD mode and the vendor search hotkey show their toasts in the mini HUD.)
  type F2Toast = "not_game";
  const TOAST_KEYS: Record<F2Toast, MessageKey> = { not_game: "f2.notGame" };
  let toast = $state<F2Toast | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  // What the mini HUD showed last (src/Hud.svelte), for screen readers once the overlay opens.
  let hudSummary = $state("");

  // Hidden, the overlay keeps the line and says it once the player opens it (on the badge's
  // click or the show/hide hotkey).
  let hudPending: string | null = null;
  function onHud(shown: HudShown) {
    const line = hudLine(shown.view);
    if (document.visibilityState === "visible") hudSummary = line;
    else hudPending = line;
  }
  $effect(() => {
    const onVisible = () => {
      if (document.visibilityState !== "visible" || hudPending === null) return;
      hudSummary = hudPending;
      hudPending = null;
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => document.removeEventListener("visibilitychange", onVisible);
  });

  function showToast(kind: F2Toast) {
    toast = kind;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), 4000);
  }

  /**
   * A press (its first event) shows the item view, whatever view was open, and starts only
   * the actions the player turned on in the settings: by default the press just selects
   * the item. The price and the wealth count are run by the backend on the press; the
   * listings are opened here, once, when the press arrives. A press never opens another
   * view: craft is the item view's "Craftar" button (change f2-item-overview).
   */
  function onCheck(event: CheckEvent) {
    check = event;
    const first = event.status === "parsed" || !("item" in event);
    // An F2 press on an equipment slot saves the item as gear (change gear-equipped-only).
    if (first) gear.press = event.status === "parsed" && !event.stored ? (event.gear ?? null) : null;
    if (first && event.status === "parsed" && event.stored) {
      // A remembered item's stored result (a click on its inventory icon): shown as it was,
      // none of the press's actions run again, so nothing is searched.
      showPriceCheck();
      resetHub(event.pricing, false);
      return;
    }
    if (first) {
      showPriceCheck();
      const pricing = event.status === "parsed" && event.pricing;
      // Listings only exist for the rarities the trade search prices.
      const wantsListings =
        "item" in event && settings.hotkey_show_listings && CRAFTABLE.includes(event.item.rarity);
      resetHub(pricing, wantsListings && pricing);
      if (wantsListings && !pricing) loadListings("listings");
      return;
    }
    if (event.status === "priced" || event.status === "no_price") {
      checkArrived();
      if (hub.autoListings) {
        hub.autoListings = false;
        loadListings("listings");
      }
    }
  }

  $effect(() => {
    const unlisten = [
      listen<CheckEvent>("check", (e) => onCheck(e.payload)),
      // F2 read nothing because the game was not the foreground window (no Ctrl+C was sent).
      listen<F2Toast>("f2-notice", (e) => showToast(e.payload)),
      listen<HudShown>("hud", (e) => onHud(e.payload)),
      listen<boolean>("click-through", (e) => (clickThrough = e.payload)),
      // Tray menu → Settings.
      listen("open-settings", () => navigate({ view: "settings" })),
      // The mini HUD's "see in the guide" (active guide).
      listen("open-guide", () => navigate({ view: "guide" })),
      // A click on an equipped slot's icon priced from the captured gear.
      listen("open-build", () => navigate({ view: "character", tab: "gear" })),
      // The pick_character hotkey (change character-profiles): the overlay shows with the picker open.
      // On the Personagem tab with no character, its "which character?" block already asks.
      // The switcher is a Personagem screen; with no character the chooser already asks there.
      listen("open-character-picker", () => {
        if (nav.route.view !== "character") navigate({ view: "character" });
        picker.open = !!gear.info?.active;
      }),
      // The hotkeys were registered again (settings saved or recording finished).
      listen<HotkeyIssue[]>("hotkey-issues", (e) => {
        hotkeyIssues = e.payload;
        hotkeyWarningDismissed = false;
      }),
      listen<LogStatus>("log-status", (e) => {
        logStatus = e.payload;
        logEventSeen = true;
      }),
    ];
    // An event that arrived first is newer than this reply.
    invoke<LogStatus>("get_log_status")
      .then((s) => {
        if (!logEventSeen) logStatus = s;
      })
      .catch((e) => console.warn("could not read the game log status", e));
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  $effect(followTextSize);
  // Every save on the Settings screen: this copy follows, so a save from here (the notice, the
  // item view's stacks) starts from the saved settings, never from the ones read at start.
  $effect(() => {
    const onSettings = (e: Event) => (settings = (e as CustomEvent<Settings>).detail);
    window.addEventListener(SETTINGS_EVENT, onSettings);
    return () => window.removeEventListener(SETTINGS_EVENT, onSettings);
  });

  // Registered at startup; later changes come with the `hotkey-issues` event.
  $effect(() => {
    invoke<HotkeyIssue[]>("get_hotkey_issues")
      .then((issues) => (hotkeyIssues = issues))
      .catch((e) => console.warn("could not read hotkey issues", e));
    invoke<Settings>("get_settings")
      .then((s) => {
        settings = s;
        setCurrentHotkeys(s.hotkeys);
        setLocale(s.ui_language);
        applyTextSize(s.text_size_pct);
        settingsLoaded = true;
      })
      .catch((e) => console.warn("could not read the settings", e));
  });

  // Game names (currencies, bases) in the overlay's language when a dictionary has them.
  $effect(() => {
    loadGameNames(i18n.locale);
  });

  // The tray menu and tooltip in the overlay's language (English until this runs).
  $effect(() => {
    void i18n.locale;
    invoke("set_tray_labels", {
      labels: {
        show: t("tray.show"),
        guide: t("tray.guide"),
        settings: t("tray.settings"),
        check_updates: t("tray.checkUpdates"),
        log_folder: t("tray.logFolder"),
        quit: t("tray.quit"),
        unavailable: t("tray.unavailable", { keys: "{keys}" }),
        tooltip_unavailable: t("tray.tooltipUnavailable", { keys: "{keys}" }),
        waiting: t("tray.waiting"),
      },
    }).catch((e) => console.warn("could not translate the tray menu", e));
  });

  const priceKey = $derived(settings.hotkeys.price_check);
  const toggleKey = $derived(settings.hotkeys.toggle_overlay);

  /** The corner grip resizes the window (also possible from any edge). */
  function startResize(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    getCurrentWindow()
      .startResizeDragging("SouthEast")
      .catch((err) => console.warn("could not resize the overlay", err));
  }
  // Settings loaded from the backend (not the defaults placeholder) before showing the notice.
  let settingsLoaded = $state(false);

  // A price shown is of the league selected when it was checked: another league in Settings
  // drops it, and the next check prices again.
  let shownLeague: string | null | undefined;
  $effect(() => {
    if (!settingsLoaded) return;
    const league = (settings.league ?? "").toLowerCase();
    if (shownLeague !== undefined && shownLeague !== league) check = null;
    shownLeague = league;
  });

  /** Hides the one-time "Copy the item for me is on" notice for good. */
  async function dismissCopyNotice() {
    const base = settings;
    const next = { ...settings, copy_item_notice_seen: true };
    settings = next;
    try {
      settings = (await saveSettings(base, next)) ?? settings;
    } catch (e) {
      console.warn("could not save the notice as seen", e);
    }
  }

  const hide = () => invoke("hide_overlay");

  /** The five tabs (change overlay-ia-personagem-hub). */
  const TAB_ITEMS: { tab: Tab; label: MessageKey; icon: LucideName }[] = [
    { tab: "character", label: "shell.tab.character", icon: "user-round" },
    { tab: "price", label: "shell.tab.price", icon: "coins" },
    { tab: "guide", label: "shell.tab.guide", icon: "map" },
    { tab: "wealth", label: "shell.tab.wealth", icon: "chart-pie" },
    { tab: "settings", label: "shell.tab.settings", icon: "settings" },
  ];
  const currentTab = $derived(activeTab(nav));
  const subScreen = $derived(isSubScreen(nav.route.view));

  /** The header's "IA": opens the assistant as a sub-screen; again (or "Voltar") goes back. */
  function toggleAgent() {
    if (nav.route.view === "agent") back();
    else navigate({ view: "agent" });
  }

  // Links from the checked item open the craft view on the press when the player asked for it.
  const CRAFTABLE: Rarity[] = ["normal", "magic", "rare"];

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") hide();
  }
</script>

<svelte:window onkeydown={onKey} />

<main data-tauri-drag-region>
  <header data-tauri-drag-region>
    {#if subScreen}
      <button class="icon-btn" onclick={back} aria-label={t("app.back")} title={t("app.back")} data-testid="back"
        ><LucideIcon name="chevron-left" size={24} /></button
      >
    {:else}
      <img class="logo" src={APP_ICON} alt="" width="26" height="26" draggable="false" data-tauri-drag-region />
    {/if}
    <h1 class="brand" data-tauri-drag-region>exiled</h1>
    {#if toggleKey}<span class="hint" data-tauri-drag-region><Rich text={t("app.toggleHint")}>{#snippet key()}<kbd>{toggleKey}</kbd>{/snippet}</Rich></span>{/if}
    {#if clickThrough}<span class="badge"><LucideIcon name="mouse-pointer-2" size={14} />{t("app.clickThrough")}</span>{/if}
    <button
      type="button"
      class="x-chip ai"
      onclick={toggleAgent}
      aria-pressed={nav.route.view === "agent"}
      aria-label={t("shell.ai.label")}
      title={t("shell.ai.label")}
      data-testid="open-agent"><LucideIcon name="bot" size={18} />{t("shell.ai")}</button
    >
    <button class="icon-btn" onclick={hide} aria-label={t("app.hide")} title={t("app.hide")}><LucideIcon name="x" size={24} /></button>
  </header>

  <CharacterStrip {logStatus} />

  <nav class="tabs" aria-label={t("app.views")}>
    {#each TAB_ITEMS as item (item.tab)}
      <button
        type="button"
        onclick={() => openTab(item.tab)}
        aria-current={currentTab === item.tab ? "page" : undefined}
        class:active={currentTab === item.tab}
        data-testid="tab-{item.tab}"><LucideIcon name={item.icon} size={24} stroke={1.75} /><span>{t(item.label)}</span></button
      >
    {/each}
  </nav>

  <div class="content" class:has-toast={undoState.current}>
    {#if hotkeyIssues.length && !hotkeyWarningDismissed}
      <div class="warning" role="alert">
        <ul>
          {#each hotkeyIssues as issue}
            <li>
              <Rich text={t("app.hotkeyTaken", { action: hotkeyActionName(issue.action) })}
                >{#snippet keys()}<kbd>{issue.keys}</kbd>{/snippet}</Rich
              >
            </li>
          {/each}
        </ul>
        <IconAction icon="close" label={t("app.dismissHotkeyWarning")} onclick={() => (hotkeyWarningDismissed = true)} />
      </div>
    {/if}

    <UpdateBanner />

    {#if toast}
      <div class="toast bad" role="status">{t(TOAST_KEYS[toast])}</div>
    {/if}
    <p class="sr-live" aria-live="polite">{hudSummary}</p>

    {#if settingsLoaded && settings.copy_item && !settings.copy_item_notice_seen}
      <div class="notice" role="status">
        <p>
          <Rich text={t("app.copyNotice.short")}
            >{#snippet key()}{#if priceKey}<kbd>{priceKey}</kbd>{:else}{t("app.priceCheckHotkey")}{/if}{/snippet}</Rich
          >
          <Hint name={t("common.moreInfo")}
            ><Rich text={t("app.copyNotice")}
              >{#snippet key()}{#if priceKey}<kbd>{priceKey}</kbd>{:else}{t("app.priceCheckHotkey")}{/if}{/snippet}</Rich
            ></Hint
          >
        </p>
        <IconAction icon="close" label={t("app.dismissCopyNotice")} onclick={dismissCopyNotice} />
      </div>
    {/if}

    {#if gear.info?.session && (!onBuildPanel || clickThrough)}
      <div class="notice" role="status">
        <p>
          {t("gear.banner")}
          {#if clickThrough}
            {#if currentHotkeys.toggle_overlay}<Rich text={t("gear.bannerHide")}>{#snippet key()}<kbd>{currentHotkeys.toggle_overlay}</kbd>{/snippet}</Rich>{/if}
          {/if}
        </p>
        {#if !clickThrough}<IconAction icon="close" tone="danger" label={t("gear.cancel")} onclick={() => invoke("capture_cancel")} />{/if}
      </div>
    {/if}

    {#if nav.route.view === "character"}
      <CharacterTab
        {clickThrough}
        progress={logStatus.kind === "watching" ? logStatus.progress : null}
        onopensettings={() => navigate({ view: "settings" })}
      />
    {:else if nav.route.view === "guide"}
      <GuideTab />
    {:else if nav.route.view === "wealth"}
      <WealthTab {clickThrough} />
    {:else if nav.route.view === "settings"}
      <SettingsTab
        onchange={(s) => {
          settings = s;
          setCurrentHotkeys(s.hotkeys);
        }}
      />
    {:else if nav.route.view === "filter"}
      <FilterPanel />
    {:else if nav.route.view === "craft" && !nav.route.target}
      <CraftSources item={check && "item" in check ? check.item : null} {clickThrough} />
    {:else if nav.route.view === "craft" && nav.route.target}
      {#key nav.route}
        <CraftPanel
          source={nav.route.target}
          {clickThrough}
          tradeEnabled={settings.trade_enabled}
          onopensettings={() => navigate({ view: "settings" })}
        />
      {/key}
    {:else if nav.route.view === "agent"}
      {#key nav.route}
        <AgentPanel prompt={nav.route.prompt} />
      {/key}
    {:else}
      <PriceTab
        {check}
        {settings}
        {clickThrough}
        onsettings={(s) => (settings = s)}
        onopensettings={() => navigate({ view: "settings" })}
      />
    {/if}

    <footer>{t("app.notAffiliated")}</footer>
  </div>
  <UndoToast />
  <!-- Telemetry consent: one click, on the first run and when the terms change (change
       one-click-consent); Ajustes › Privacidade keeps a switch per kind. -->
  <ConsentScreen />
</main>
<div class="grip" aria-hidden="true" title={t("app.dragToResize")} onpointerdown={startResize}></div>

<style>
  /* The panel: site frame (double rule, gold corner marks); header and tabs stay, the content scrolls. */
  main {
    position: relative;
    display: flex;
    flex-direction: column;
    height: calc(100vh - 16px);
    margin: 8px;
    background: radial-gradient(120% 50% at 50% 0%, var(--gold-haze), transparent 70%),
      radial-gradient(90% 40% at 50% 105%, var(--ember-haze), transparent 70%),
      var(--bg);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame), var(--shadow), 0 0 40px -24px var(--glow);
    overflow: hidden;
  }
  main::before {
    content: "";
    position: absolute;
    inset: -1px;
    z-index: 2;
    pointer-events: none;
    --c: var(--primary);
    background: linear-gradient(var(--c), var(--c)) top left / 14px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) top left / 1px 14px no-repeat,
      linear-gradient(var(--c), var(--c)) top right / 14px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) top right / 1px 14px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom left / 14px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom left / 1px 14px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom right / 14px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom right / 1px 14px no-repeat;
  }
  main > header {
    container-type: inline-size;
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--header-h);
    padding: 4px var(--screen-pad);
    background: var(--header-bg);
    border-bottom: 1px solid var(--line);
    cursor: move;
  }
  main > header::after {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: -1px;
    height: 1px;
    background: linear-gradient(90deg, transparent, var(--primary), transparent);
    opacity: 0.5;
  }
  .logo {
    flex: none;
  }
  .brand {
    flex: 1 0 auto;
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--primary-strong);
  }
  .hint {
    flex: 0 100 auto;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  /* Too narrow for the hint at this text size (em of the header = the scaled base): drop it, keep the buttons. */
  @container (max-width: 22em) {
    .hint {
      display: none;
    }
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0 6px;
    font-size: var(--fs-secondary);
    color: var(--warn);
    background: var(--warn-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--radius-sm);
  }
  .ai {
    flex: none;
    min-height: 40px;
  }
  .ai[aria-pressed="true"] {
    color: var(--btn-ink);
    background: var(--btn-bg);
    border-color: var(--btn-border);
  }
  .icon-btn {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
  }
  .icon-btn:hover:not(:disabled) {
    color: var(--primary-strong);
    border-color: var(--line-strong);
    box-shadow: none;
  }
  .tabs {
    flex: none;
    display: flex;
    padding: 0 4px;
    background: linear-gradient(180deg, var(--tabs-bg), transparent);
    border-bottom: 1px solid var(--line);
  }
  .tabs button {
    flex: 1 1 0;
    min-width: 0;
    flex-direction: column;
    gap: 3px;
    min-height: var(--tabbar-h);
    padding: 6px 0 4px;
    font-family: var(--font-display);
    font-size: var(--fs-secondary);
    font-weight: 700;
    letter-spacing: 0;
    color: var(--text-muted);
    background: none;
    border: none;
    border-bottom: 3px solid transparent;
    border-radius: 0;
  }
  .tabs button span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tabs button:hover:not(:disabled) {
    color: var(--primary-strong);
    box-shadow: none;
  }
  .tabs button.active {
    color: var(--primary-strong);
    border-bottom-color: var(--primary);
    background: radial-gradient(80% 90% at 50% 100%, var(--gold-glow), transparent);
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--screen-pad);
  }
  .content.has-toast {
    padding-bottom: calc(var(--screen-pad) + 72px);
    scrollbar-width: thin;
    scrollbar-color: var(--line-strong) transparent;
  }
  .notice,
  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0 0 var(--space-2);
    align-items: center;
    padding: var(--ui-pad-y) var(--ui-pad-x);
    font-size: var(--fs-body);
    border-radius: var(--ui-radius);
  }
  .notice {
    color: var(--text);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
  }
  .toast {
    margin: 0 0 var(--space-2);
    padding: var(--ui-pad-y) var(--ui-pad-x);
    font-size: var(--fs-body);
    color: var(--text);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius);
  }
  .sr-live {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .toast.bad {
    color: var(--warn);
    background: var(--warn-bg);
    border-color: var(--warn-line);
  }
  .notice p {
    flex: 1;
    margin: 0;
  }
  .warning {
    color: var(--warn);
    background: var(--warn-bg);
    border: 1px solid var(--warn-line);
  }
  .warning ul {
    flex: 1;
    list-style: none;
    margin: 0;
    padding: 0;
  }

  footer {
    margin-top: var(--space-3);
    padding-top: var(--space-2);
    font-size: var(--fs-secondary);
    font-style: italic;
    color: var(--text-faint);
    border-top: 1px solid var(--line);
  }
  .grip {
    position: fixed;
    right: 10px;
    bottom: 10px;
    z-index: 3;
    width: 14px;
    height: 14px;
    cursor: se-resize;
    background: linear-gradient(135deg, transparent 50%, var(--line-strong) 50%, var(--line-strong) 60%, transparent 60%, transparent 70%, var(--line-strong) 70%, var(--line-strong) 80%, transparent 80%);
  }
</style>
