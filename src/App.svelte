<script lang="ts">
  import { applyTextSize, followTextSize } from "./lib/textSize";
  import { i18n, setLocale, t, type MessageKey } from "./lib/i18n/index.svelte";
  import Chip from "./lib/ui/Chip.svelte";
  import IconAction from "./lib/ui/IconAction.svelte";
  import { statusLine } from "./lib/logCharacter";
  import CharacterPicker from "./lib/CharacterPicker.svelte";
  import { buildForActive } from "./lib/buildLink";
  import { picker } from "./lib/pickerState.svelte";
  import Hint from "./lib/Hint.svelte";
  import Rich from "./lib/i18n/Rich.svelte";
  import { loadGameNames } from "./lib/i18n/gameNames.svelte";
  import { reasonText } from "./lib/i18n/errors";
  import { GAME_LANGUAGE_NAMES, hotkeyActionName, slotName } from "./lib/i18n/names";
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import {
    DEFAULT_SETTINGS,
    type BuildSummary,
    type CheckEvent,
    type HotkeyIssue,
    type HudShown,
    type LogStatus,
    type Rarity,
    type Settings,
  } from "./lib/types";
  import { back, canGoBack, nav, navigate, showPriceCheck } from "./lib/nav.svelte";
  import ItemHub from "./lib/ItemHub.svelte";
  import { checkArrived, hub, loadListings, resetHub } from "./lib/itemHubStore.svelte";
  import { gear, listenGear } from "./lib/gear.svelte";
  import { currentHotkeys, setCurrentHotkeys } from "./lib/hotkeys.svelte";
  import SettingsPanel from "./lib/SettingsPanel.svelte";
  import BuildPanel from "./lib/BuildPanel.svelte";
  import GuidePanel from "./lib/GuidePanel.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";
  import UpgradesPanel from "./lib/UpgradesPanel.svelte";
  import FilterPanel from "./lib/FilterPanel.svelte";
  import WealthPanel from "./lib/WealthPanel.svelte";
  import CraftPanel from "./lib/CraftPanel.svelte";
  import CraftSources from "./lib/CraftSources.svelte";
  import AgentPanel from "./lib/AgentPanel.svelte";
  import TelemetryToggle from "./lib/TelemetryToggle.svelte";
  import { trackView, trackVisible } from "./lib/telemetry";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { APP_ICON } from "./lib/appIcon";
  import { summary as hudLine } from "./lib/hud";
  import Icon, { type IconName } from "./lib/Icon.svelte";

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
    trackView(nav.route.view);
  });
  $effect(() => {
    const onVisibility = () => trackVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  });

  // A guided gear capture belongs to the Build view: leaving it ends the walk (the backend also ends it
  // when the overlay hides or sits idle), and while one runs a banner says so on every view.
  $effect(() => {
    if (nav.route.view !== "build" && gear.info?.session) invoke("capture_cancel").catch(() => {});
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
   * listings and the craft view are opened here, once, when the press arrives.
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
      if ("item" in event && settings.hotkey_open_craft && CRAFTABLE.includes(event.item.rarity)) {
        navigate({ view: "craft", target: { kind: "last_checked" } });
      }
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
      listen("open-build", () => navigate({ view: "build" })),
      // The pick_character hotkey (change character-profiles): the overlay shows with the picker open.
      // On the Character tab with no character, its "which character?" block already asks.
      listen("open-character-picker", () => {
        if (nav.route.view !== "build" || gear.info?.active) picker.open = true;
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
    const next = { ...settings, copy_item_notice_seen: true };
    settings = next;
    try {
      settings = await invoke<Settings>("set_settings", { settings: next });
    } catch (e) {
      console.warn("could not save the notice as seen", e);
    }
  }

  const hide = () => invoke("hide_overlay");

  /** Views reachable from the tab row. */
  const TABS: { view: "price" | "build" | "guide" | "upgrades" | "craft" | "wealth" | "agent"; label: MessageKey; icon: IconName }[] = [
    { view: "price", label: "app.tab.price", icon: "price" },
    { view: "build", label: "app.tab.build", icon: "build" },
    { view: "guide", label: "app.tab.guide", icon: "guide" },
    { view: "upgrades", label: "app.tab.upgrades", icon: "upgrades" },
    { view: "craft", label: "app.tab.craft", icon: "craft" },
    { view: "wealth", label: "app.tab.wealth", icon: "wealth" },
    { view: "agent", label: "app.tab.agent", icon: "agent" },
  ];

  /** The loot filter is a sub-view of Upgrades: that tab stays lit while it is open. */
  const isActive = (view: string) =>
    nav.route.view === view || (view === "upgrades" && nav.route.view === "filter");

  function toggleSettings() {
    if (nav.route.view === "settings") back();
    else navigate({ view: "settings" });
  }

  // Links from the checked item (docs/architecture.md, "UI navigation"). Local data only:
  // the build from `get_build` and the slot list from `item_slots`; no trade search, no
  // clipboard read.
  const CRAFTABLE: Rarity[] = ["normal", "magic", "rare"];
  /** Every slot name of the imported build (swaps included), or null without a build. */
  let buildSlots = $state<string[] | null>(null);
  /** Slots the checked item's class fits. */
  let itemSlots = $state<string[]>([]);

  // Read again each time the price view shows, so a build imported meanwhile counts.
  $effect(() => {
    if (nav.route.view !== "price") return;
    let stale = false;
    invoke<BuildSummary | null>("get_build")
      .then((b) => {
        const own = buildForActive(b, gear.info?.active);
        if (!stale) buildSlots = own ? own.equipment.flatMap((eq) => eq.slots) : null;
      })
      .catch((e) => console.warn("could not read the build", e));
    return () => (stale = true);
  });

  const checkedClass = $derived(check && "item" in check ? check.item.item_class : null);
  $effect(() => {
    const itemClass = checkedClass;
    itemSlots = [];
    if (!itemClass) return;
    let stale = false;
    invoke<string[]>("item_slots", { itemClass })
      .then((slots) => {
        if (!stale) itemSlots = slots;
      })
      .catch((e) => console.warn("could not read the item's slots", e));
    return () => (stale = true);
  });

  /** "Compare to my slot" choices: the item's slots the build has (all of them when it
   * has none, e.g. no ring equipped); empty without a build. */
  const compareSlots = $derived.by(() => {
    if (!buildSlots || !itemSlots.length) return [];
    const have = buildSlots;
    const equipped = itemSlots.filter((s) => have.includes(s));
    return equipped.length ? equipped : itemSlots;
  });


  /** The question "Ask the assistant" pre-fills for the checked item (never sent by itself). */
  function askPrompt(name: string): string {
    return t("app.askPrompt", { name });
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") hide();
  }
</script>

<svelte:window onkeydown={onKey} />

<main data-tauri-drag-region>
  <header data-tauri-drag-region>
    <img class="logo" src={APP_ICON} alt="" width="26" height="26" draggable="false" data-tauri-drag-region />
    <h1 class="brand" data-tauri-drag-region>exiled</h1>
    {#if toggleKey}<span class="hint" data-tauri-drag-region><Rich text={t("app.toggleHint")}>{#snippet key()}<kbd>{toggleKey}</kbd>{/snippet}</Rich></span>{/if}
    {#if clickThrough}<span class="badge"><Icon name="pointer" size={12} />{t("app.clickThrough")}</span>{/if}
    {#if canGoBack()}<button class="icon-btn" onclick={back} aria-label={t("app.back")} title={t("app.back")}><Icon name="back" /></button>{/if}
    <button
      class="icon-btn"
      onclick={toggleSettings}
      aria-label={t("app.settings")}
      title={t("app.settings")}
      aria-pressed={nav.route.view === "settings"}
      class:active={nav.route.view === "settings"}><Icon name="settings" /></button
    >
    <button class="icon-btn" onclick={hide} aria-label={t("app.hide")} title={t("app.hide")}><Icon name="close" /></button>
  </header>

  <nav class="tabs" aria-label={t("app.views")}>
    {#each TABS as tab (tab.view)}
      <button
        onclick={() => {
          // Already in the Craft tab (a plan open): the tab keeps it; "Change item" leaves it.
          if (tab.view === "craft" && nav.route.view === "craft") return;
          navigate({ view: tab.view });
        }}
        aria-current={isActive(tab.view) ? "page" : undefined}
        class:active={isActive(tab.view)}><Icon name={tab.icon} size={20} /><span>{t(tab.label)}</span></button
      >
    {/each}
  </nav>

  <div class="content">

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

  {#if gear.info?.session && (nav.route.view !== "build" || clickThrough)}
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

  {#snippet needCharacter()}
    <!-- Views that need a character point to the Character tab while none is confirmed. -->
    {#if gear.info && !gear.info.active}
      <p class="need-char" role="status" data-testid="need-character">
        <button class="link" onclick={() => navigate({ view: "build" })}>{t("app.char.pointer")}</button>
      </p>
    {/if}
  {/snippet}

  <CharacterPicker progress={logStatus.kind === "watching" ? logStatus.progress : null} />

  {#if logStatus.kind === "not_found"}
    <p class="log missing">{t("app.log.notFound")}</p>
  {:else if logStatus.kind === "watching"}
    {@const p = logStatus.progress}
    {#if logStatus.status.state === "file_missing"}
      <p class="log missing" title={logStatus.path}>{t("app.log.waiting")}</p>
    {:else if logStatus.status.state === "error"}
      <p class="log missing" title={logStatus.path}>{t("app.log.error", { message: logStatus.status.message })}</p>
    {:else}
      {@const line = statusLine(p)}
      <p class="log" title={logStatus.path}>
        {#if !line.unsure}
          <Chip tone="neutral" compact>{line.level ? t("app.log.level", { level: line.level }) : t("app.log.levelUnknown")}</Chip>
          {#if line.class}<span class="fit" title={line.class}><Chip tone="neutral" compact>{line.class}</Chip></span>{/if}
        {/if}
        <span class="fit zone" title={`${p.area ?? t("app.log.zoneUnknown")}${p.area_level ? ` ${t("app.log.areaLevel", { level: p.area_level })}` : ""}`}
          ><Chip tone="neutral" compact>{p.area ?? t("app.log.zoneUnknown")}{#if p.area_level}&nbsp;{t("app.log.areaLevel", { level: p.area_level })}{/if}</Chip></span
        >
        {#if line.name}
          <span class="fit" title={line.name} data-testid="log-character"><Chip tone="neutral" compact>{line.name}</Chip></span>
        {/if}
      </p>
    {/if}
  {/if}

  {#if nav.route.view === "settings"}
    <SettingsPanel
      onchange={(s) => {
        settings = s;
        setCurrentHotkeys(s.hotkeys);
      }}
    />
  {:else if nav.route.view === "build"}
    <BuildPanel
      {clickThrough}
      onopensettings={() => navigate({ view: "settings" })}
      progress={logStatus.kind === "watching" ? logStatus.progress : null}
    />
  {:else if nav.route.view === "guide"}
    {@render needCharacter()}
    <GuidePanel />
  {:else if nav.route.view === "upgrades"}
    {@render needCharacter()}
    {#key nav.route}
      <UpgradesPanel slot={nav.route.slot} compare={nav.route.compare} onopenbuild={() => navigate({ view: "build" })} />
    {/key}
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
  {:else if nav.route.view === "wealth"}
    <WealthPanel
      {clickThrough}
      onopenbuild={() => navigate({ view: "build" })}
      onopensettings={() => navigate({ view: "settings" })}
    />
  {:else if nav.route.view === "agent"}
    {#key nav.route}
      <AgentPanel prompt={nav.route.prompt} onopensettings={() => navigate({ view: "settings" })} />
    {/key}
  {:else if !check}
    {#if !priceKey}
      <p class="muted">{t("app.price.hotkeyOff")}</p>
    {:else if settings.copy_item}
      <p class="muted"><Rich text={t("app.price.hover")}>{#snippet key()}<kbd>{priceKey}</kbd>{/snippet}</Rich></p>
    {:else}
      <p class="muted"><Rich text={t("app.price.copyFirst")}>{#snippet key()}<kbd>{priceKey}</kbd>{/snippet}</Rich></p>
    {/if}
  {:else if check.status === "not_an_item"}
    {#if settings.copy_item}
      <p class="muted">{t("app.price.notAnItem.short")} <Hint tip={t("app.price.notAnItem")} /></p>
    {:else}
      <p class="muted">{t("app.price.notAnItemClipboard")}</p>
    {/if}
  {:else if check.status === "unsupported_language"}
    <p class="muted">{t("app.price.unsupportedLanguage.short")} <Hint tip={t("app.price.unsupportedLanguage")} /></p>
  {:else if check.status === "unknown_language"}
    <p class="muted">{t("app.price.unknownLanguage.short")} <Hint tip={t("app.price.unknownLanguage")} /></p>
  {:else}
    {#key hub.seq}
      <ItemHub
        {check}
        {settings}
        {clickThrough}
        {compareSlots}
        onsettings={(s) => (settings = s)}
        onopensettings={() => navigate({ view: "settings" })}
        askPrompt={askPrompt(check.item.name ?? check.item.base_type)}
      />
    {/key}
  {/if}

  {#if nav.route.view !== "settings"}<TelemetryToggle />{/if}

    <footer>{t("app.notAffiliated")}</footer>
  </div>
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
    gap: var(--space-2);
    min-height: 44px;
    padding: 6px var(--pad-x);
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
    font-size: var(--fs-lg);
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--primary-strong);
  }
  .hint {
    flex: 0 100 auto;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: var(--fs-xs);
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
    font-size: var(--fs-2xs);
    color: var(--warn);
    background: var(--warn-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--radius-sm);
  }
  .icon-btn {
    flex: none;
    width: 1.75rem;
    height: 1.75rem;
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
  .icon-btn.active {
    color: var(--primary-strong);
    border-color: var(--primary);
    background: var(--primary-faint);
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    padding: 0 6px;
    background: linear-gradient(180deg, var(--tabs-bg), transparent);
    border-bottom: 1px solid var(--line);
  }
  .tabs button {
    flex: 1 1 auto;
    flex-direction: column;
    gap: 2px;
    min-height: 44px;
    padding: 5px 2px 4px;
    font-family: var(--font-display);
    font-size: var(--fs-2xs);
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0;
  }
  .tabs button:hover:not(:disabled) {
    color: var(--primary-strong);
    box-shadow: none;
  }
  .tabs button.active {
    color: var(--primary-strong);
    border-bottom-color: var(--primary);
    background: radial-gradient(80% 90% at 50% 100%, var(--primary-faint), transparent);
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: var(--space-3) var(--pad-x) var(--space-3);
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
    font-size: var(--ui-title-fs);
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
    font-size: var(--ui-title-fs);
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

  /* The status line stays on one line at any width and in any language: level, class and the
     character button keep their size, and the class and zone end in an ellipsis (full text in
     the tooltip) when the row runs out of room. */
  .log {
    display: flex;
    flex-wrap: nowrap;
    white-space: nowrap;
    min-width: 0;
    align-items: center;
    gap: var(--space-1, 4px) var(--space-2);
    margin: 0 0 var(--space-3);
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .log > :global(*) {
    flex: none;
  }
  .log > .fit {
    display: flex;
    flex: 0 1 auto;
    min-width: 2.5em;
  }
  .log > .zone {
    min-width: 4em;
  }
  .log.missing {
    white-space: normal;
    flex-wrap: wrap;
    color: var(--warn);
  }
  footer {
    margin-top: var(--space-3);
    padding-top: var(--space-2);
    font-size: var(--fs-2xs);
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
  .need-char {
    margin: 0 0 var(--space-2);
    font-size: var(--fs-xs);
    color: var(--caution);
  }
  .need-char .link {
    color: inherit;
  }
</style>
