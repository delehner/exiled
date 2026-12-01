<script lang="ts">
  import { applyTextSize, followTextSize } from "./lib/textSize";
  import { i18n, setLocale, t, type MessageKey } from "./lib/i18n/index.svelte";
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
    type LogStatus,
    type Rarity,
    type Settings,
  } from "./lib/types";
  import { back, canGoBack, nav, navigate, showPriceCheck } from "./lib/nav.svelte";
  import QuoteView from "./lib/QuoteView.svelte";
  import { setCurrentHotkeys } from "./lib/hotkeys.svelte";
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
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { APP_ICON } from "./lib/appIcon";
  import BuildVerdictLine from "./lib/BuildVerdictLine.svelte";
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

  // The result of a vendor search hotkey press, shown briefly.
  type VendorToast = "filled" | "no_build" | "empty" | "failed" | "busy";
  const TOAST_KEYS: Record<VendorToast, MessageKey> = {
    filled: "vendor.hotkey.filled",
    no_build: "vendor.hotkey.noBuild",
    empty: "vendor.hotkey.empty",
    failed: "vendor.hotkey.failed",
    busy: "vendor.hotkey.busy",
  };
  let toast = $state<VendorToast | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  function showToast(kind: VendorToast) {
    toast = kind;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), 4000);
  }

  $effect(() => {
    const unlisten = [
      listen<CheckEvent>("check", (e) => {
        check = e.payload;
        // A new check (its first event) shows the price view, whatever view was open.
        if (e.payload.status === "parsed" || !("item" in e.payload)) showPriceCheck();
      }),
      listen<VendorToast>("vendor-hotkey", (e) => showToast(e.payload)),
      listen<boolean>("click-through", (e) => (clickThrough = e.payload)),
      // Tray menu → Settings.
      listen("open-settings", () => navigate({ view: "settings" })),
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
        settings: t("tray.settings"),
        check_updates: t("tray.checkUpdates"),
        log_folder: t("tray.logFolder"),
        quit: t("tray.quit"),
        unavailable: t("tray.unavailable", { keys: "{keys}" }),
        tooltip_unavailable: t("tray.tooltipUnavailable", { keys: "{keys}" }),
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
        if (!stale) buildSlots = b ? b.equipment.flatMap((eq) => eq.slots) : null;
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
      <button onclick={() => (hotkeyWarningDismissed = true)} aria-label={t("app.dismissHotkeyWarning")}>×</button>
    </div>
  {/if}

  <UpdateBanner />

  {#if toast}
    <div class="toast" class:bad={toast !== "filled"} role="status">{t(TOAST_KEYS[toast])}</div>
  {/if}

  {#if settingsLoaded && settings.copy_item && !settings.copy_item_notice_seen}
    <div class="notice" role="status">
      <p>
        <Rich text={t("app.copyNotice")}
          >{#snippet key()}{#if priceKey}<kbd>{priceKey}</kbd>{:else}{t("app.priceCheckHotkey")}{/if}{/snippet}</Rich
        >
      </p>
      <button onclick={dismissCopyNotice} aria-label={t("app.dismissCopyNotice")}>×</button>
    </div>
  {/if}

  {#if logStatus.kind === "not_found"}
    <p class="log missing">{t("app.log.notFound")}</p>
  {:else if logStatus.kind === "watching"}
    {@const p = logStatus.progress}
    {#if logStatus.status.state === "file_missing"}
      <p class="log missing" title={logStatus.path}>{t("app.log.waiting")}</p>
    {:else if logStatus.status.state === "error"}
      <p class="log missing" title={logStatus.path}>{t("app.log.error", { message: logStatus.status.message })}</p>
    {:else}
      <p class="log" title={logStatus.path}>
        <span class="lvl">{p.level ? t("app.log.level", { level: p.level }) : t("app.log.levelUnknown")}</span>{#if p.class}<span>{p.class}</span>{/if}
        <span>{p.area ?? t("app.log.zoneUnknown")}{#if p.area_level}&nbsp;{t("app.log.areaLevel", { level: p.area_level })}{/if}</span>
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
    <BuildPanel {clickThrough} onopensettings={() => navigate({ view: "settings" })} />
  {:else if nav.route.view === "guide"}
    <GuidePanel />
  {:else if nav.route.view === "upgrades"}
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
    <WealthPanel {clickThrough} onopenbuild={() => navigate({ view: "build" })} />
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
      <p class="muted">{t("app.price.notAnItem")}</p>
    {:else}
      <p class="muted">{t("app.price.notAnItemClipboard")}</p>
    {/if}
  {:else if check.status === "unsupported_language"}
    <p class="muted">{t("app.price.unsupportedLanguage")}</p>
  {:else if check.status === "unknown_language"}
    <p class="muted">{t("app.price.unknownLanguage")}</p>
  {:else}
    {@const item = check.item}
    <section class="result {item.rarity}" aria-label={t("app.price.section")}>
      <header class="item">
        <h2 class="name">{item.name ?? item.base_type}</h2>
        <p class="meta">
          {#if item.name}<span>{item.base_type}</span>{/if}
          {#if item.item_class}<span>{item.item_class}</span>{/if}
          {#if item.item_level}<span>{t("app.item.ilvl", { level: item.item_level })}</span>{/if}
          {#if item.stack_size}<span>{t("app.item.stack", { current: item.stack_size.current, max: item.stack_size.max })}</span>{/if}
          {#if item.corrupted}<span class="corrupted">{t("app.item.corrupted")}</span>{/if}
          {#if item.language && item.language !== "en"}<span title={t("app.item.languageHint")}>{t("app.item.language", { language: GAME_LANGUAGE_NAMES[item.language] })}</span>{/if}
        </p>
      </header>
      {#if check.status === "parsed"}
        <p class="muted">{t("app.price.lookingUp")}</p>
      {:else if check.status === "priced"}
        {#key check}
          <QuoteView
            quote={check.quote}
            filters={check.quote.filters}
            skippedMods={check.quote.skipped_mods}
            {clickThrough}
          />
        {/key}
      {:else if check.reason === "trade_disabled"}
        <p class="muted">{t("app.price.tradeOff")}</p>
        <button class="link" onclick={() => navigate({ view: "settings" })}>{t("app.openSettings")}</button>
      {:else if check.search}
        <!-- A trade search was built but found no price: offer it for editing. -->
        {#key check}
          <QuoteView
            filters={check.search.filters}
            skippedMods={check.search.skipped_mods}
            reason={reasonText(check.reason, check.code)}
            {clickThrough}
          />
        {/key}
      {:else}
        <p class="muted">{reasonText(check.reason, check.code)}</p>
      {/if}
    </section>

    <!-- Memory only: the build and this check; no request, no clipboard read. -->
    <BuildVerdictLine {check} />

    <nav class="links" aria-label={t("app.itemActions")}>
      {#if compareSlots.length === 1}
        <button
          class="link"
          onclick={() => navigate({ view: "upgrades", slot: compareSlots[0], compare: { kind: "last_checked" } })}
          ><Icon name="compare" size={14} />{t("app.compareTo", { slot: slotName(compareSlots[0]) })}</button
        >
      {:else if compareSlots.length}
        <span class="muted">{t("app.compareToMy")}</span>
        {#each compareSlots as slot (slot)}
          <button class="link" onclick={() => navigate({ view: "upgrades", slot, compare: { kind: "last_checked" } })}
            >{slotName(slot)}</button
          >
        {/each}
      {/if}
      {#if CRAFTABLE.includes(item.rarity)}
        <button class="link" onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}
          ><Icon name="craft" size={14} />{t("app.craftThis")}</button
        >
      {/if}
      <!-- Pre-fills the question; the assistant runs only when the player clicks Send. -->
      <button class="link" onclick={() => navigate({ view: "agent", prompt: askPrompt(item.name ?? item.base_type) })}
        ><Icon name="agent" size={14} />{t("app.askAssistant")}</button
      >
    </nav>

    {#if item.modifiers.length}
      <ul class="mods" aria-label={t("app.modifiers")}>
        {#each item.modifiers as mod}
          {#each mod.lines as line}
            <li class={mod.kind}>
              {line.text}
              {#if mod.tier}<span class="tier">T{mod.tier}</span>{/if}
            </li>
          {/each}
        {/each}
      </ul>
    {/if}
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
  .links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 0 0 var(--space-3);
  }
  .links .muted {
    margin: 0;
  }
  .links button {
    font-size: var(--fs-xs);
  }
  .notice,
  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0 0 var(--space-2);
    padding: 6px 8px;
    font-size: var(--fs-sm);
    border-radius: var(--radius-sm);
  }
  .notice {
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
  }
  .toast {
    margin: 0 0 var(--space-2);
    padding: 6px 8px;
    font-size: var(--fs-sm);
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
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
  .warning button,
  .notice button {
    padding: 0 4px;
    color: inherit;
    background: none;
    border-color: transparent;
  }
  .log {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-2);
    margin: 0 0 var(--space-3);
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .log span + span::before {
    content: "◆";
    margin-right: var(--space-2);
    font-size: 0.6em;
    vertical-align: 0.2em;
    color: var(--primary);
  }
  .log .lvl {
    color: var(--text-2);
  }
  .log.missing {
    color: var(--warn);
  }
  /* The price check: framed like the site's panels (item-tooltip frame). */
  .result {
    position: relative;
    margin: 0 0 var(--space-3);
    padding: var(--space-3) var(--space-3) 10px;
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame);
  }
  .result::before {
    content: "";
    position: absolute;
    inset: -1px;
    pointer-events: none;
    --c: var(--rarity, var(--primary));
    background: linear-gradient(var(--c), var(--c)) top left / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) top left / 1px 12px no-repeat,
      linear-gradient(var(--c), var(--c)) top right / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) top right / 1px 12px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom left / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom left / 1px 12px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom right / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom right / 1px 12px no-repeat;
  }
  .result.rare { --rarity: var(--r-rare); }
  .result.unique { --rarity: var(--r-unique); }
  .result.magic { --rarity: var(--r-magic); }
  .result.currency { --rarity: var(--r-currency); }
  .item {
    margin: 0 0 var(--space-2);
    padding-bottom: var(--space-2);
    text-align: center;
    background: linear-gradient(90deg, transparent, var(--line-strong), transparent) bottom / 100% 1px no-repeat;
  }
  .item .name {
    margin: 0;
    padding: 0;
    font-size: var(--fs-lg);
    letter-spacing: 0.05em;
    color: var(--rarity, var(--text));
    background: none;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0 var(--space-2);
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .meta span + span::before {
    content: "·";
    margin-right: var(--space-2);
  }
  .corrupted {
    color: var(--danger);
  }
  .mods {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: var(--fs-sm);
    color: var(--r-magic);
  }
  .mods li {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 3px 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .mods .implicit,
  .mods .rune,
  .mods .enchant {
    color: var(--text-2);
  }
  .tier {
    flex: none;
    min-width: 24px;
    font-family: var(--font-display);
    font-size: var(--fs-2xs);
    font-weight: 700;
    text-align: center;
    color: var(--text-muted);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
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
</style>
