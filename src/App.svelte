<script lang="ts">
  import NumberField from "./lib/ui/NumberField.svelte";
  import { applyTextSize, followTextSize } from "./lib/textSize";
  import { i18n, setLocale, t, type MessageKey } from "./lib/i18n/index.svelte";
  import Chip from "./lib/ui/Chip.svelte";
  import IconAction from "./lib/ui/IconAction.svelte";
  import { statusLine, pickCharacter } from "./lib/logCharacter";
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
  import { CLASS_SUGGESTIONS } from "./lib/classes";
  import { gear, listenGear } from "./lib/gear.svelte";
  import { characterSwitch } from "./lib/buildLink";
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

  let picking = $state(false);
  let pickName = $state("");
  let pickClass = $state("");
  let pickLevel = $state<number | null>(null);
  let pickError = $state<string | null>(null);

  function openPicker(p: { class: string | null; level: number | null }) {
    pickName = "";
    pickClass = p.class ?? "";
    pickLevel = p.level;
    pickError = null;
    picking = true;
  }

  // Saving the character (change character-from-log): a known one or a typed name becomes the
  // log's character and its record. "Forget" is confirmed at its button and runs at once
  // (change inputs-monkey-hideout), so nothing is ever pending here.
  const pickDeps = {
    invoke: (cmd: string, args: Record<string, unknown>) => invoke(cmd, args),
  };

  async function pickKnown(c: { name: string }) {
    pickError = null;
    try {
      await pickCharacter({ name: c.name }, pickDeps);
      picking = false;
    } catch (e) {
      pickError = t("app.log.picker.error", { message: String(e) });
    }
  }

  async function answer(yes: boolean) {
    try {
      await invoke("answer_log_character", { yes });
    } catch (e) {
      pickError = t("app.log.picker.error", { message: String(e) });
    }
  }

  $effect(() => {
    listenGear();
  });

  async function savePicker(clear: boolean) {
    pickError = null;
    const level = pickLevel;
    try {
      if (!clear && pickName.trim()) {
        await pickCharacter({ name: pickName, class: pickClass, level }, pickDeps);
        picking = false;
        return;
      }
      await invoke("set_log_character", {
        class: clear ? null : pickClass.trim() || null,
        level: clear ? null : level,
      });
      picking = false;
    } catch (e) {
      pickError = t("app.log.picker.error", { message: String(e) });
    }
  }

  // The log never names the character picked after a login, so a new login asks whether
  // the build should change too. The first value seen is the baseline (history is not news).
  let switchesSeen: number | null = null;
  let switchPrompt = $state(false);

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
  $effect(() => {
    if (logStatus.kind !== "watching") return;
    const n = logStatus.progress.switches;
    if (switchesSeen === null) {
      switchesSeen = n;
      return;
    }
    if (n <= switchesSeen) return;
    switchesSeen = n;
    picking = false;
  });
  // Each character has its own build (change build-per-character): when the active character
  // changes to one without a build, the pill offers to import or pick one; never another's.
  let activeSeen: string | null | undefined = undefined;
  $effect(() => {
    const info = gear.info;
    if (!info) return;
    const next = characterSwitch(activeSeen, info.active, info.has_code);
    activeSeen = next.seen;
    if (next.prompt !== null) switchPrompt = next.prompt;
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

  {#if switchPrompt}
    <div class="switch" role="status" aria-label={t("app.charSwitch")} title={t("app.charSwitch")}>
      <button
        class="go"
        onclick={() => {
          switchPrompt = false;
          navigate({ view: "build" });
        }}><span aria-hidden="true">↻</span> {t("app.charSwitch.short")} · {t("app.charSwitch.open")}</button
      >
      <IconAction icon="close" label={t("app.charSwitch.dismiss")} onclick={() => (switchPrompt = false)} />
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
      {@const line = statusLine(p, gear.info?.characters)}
      <p class="log" title={logStatus.path}>
        <Chip tone="neutral" compact>{line.level ? t("app.log.level", { level: line.level }) : t("app.log.levelUnknown")}</Chip>
        {#if line.class}<span class="fit" title={line.class}><Chip tone="neutral" compact>{line.class}</Chip></span>{/if}
        <span class="fit zone" title={`${p.area ?? t("app.log.zoneUnknown")}${p.area_level ? ` ${t("app.log.areaLevel", { level: p.area_level })}` : ""}`}
          ><Chip tone="neutral" compact>{p.area ?? t("app.log.zoneUnknown")}{#if p.area_level}&nbsp;{t("app.log.areaLevel", { level: p.area_level })}{/if}</Chip></span
        >
        {#if line.name}
          <span class="fit" title={line.guess ? t("app.log.character.guess") : line.name} data-testid="log-character"
            ><Chip tone="neutral" compact>{line.name}{#if line.guess}&nbsp;?{/if}</Chip></span
          >
        {:else}
          <button
            class="chipbtn"
            class:unknown={line.unknown}
            onclick={() => openPicker(p)}
            aria-label={p.manual ? t("app.log.character.edit") : t("app.log.character.set")}
            title={p.manual ? t("app.log.character.manual") : t("app.log.character.set")}
          >
            <Icon name="edit" size={12} />{#if line.unknown}<span>{t("app.log.characterUnknown")}</span>{/if}
          </button>
          {#if line.unknown}<Hint tip={t("app.log.characterUnknown.tip")} />{/if}
        {/if}
      </p>
      {#if line.ask}
        <div class="known" role="group" aria-label={t("app.log.confirm", { name: line.ask.name, class: line.ask.class, level: line.ask.level })}>
          <span>{t("app.log.confirm", { name: line.ask.name, class: line.ask.class, level: line.ask.level })}</span>
          <button type="button" onclick={() => answer(true)}>{t("app.log.confirm.yes")}</button>
          <button type="button" onclick={() => answer(false)}>{t("app.log.confirm.no")}</button>
        </div>
      {/if}
      {#if line.known.length > 0}
        <div class="known" role="group" aria-label={t("app.log.known")}>
          {#each line.known as c (c.name)}
            <button type="button" onclick={() => pickKnown(c)} title={c.name}>
              {c.name} · {c.class}{#if c.level}{" · "}{t("app.log.level", { level: c.level })}{/if}
            </button>
          {/each}
        </div>
        {#if pickError && !picking}<p class="bad">{pickError}</p>{/if}
      {/if}
      {#if picking && p.character === null}
        <form class="picker" onsubmit={(e) => { e.preventDefault(); savePicker(false); }}>
          <label>
            {t("app.log.picker.name")}
            <input type="text" bind:value={pickName} maxlength="40" autocomplete="off" />
          </label>
          <label>
            {t("app.log.picker.class")}
            <input type="text" list="class-suggestions" bind:value={pickClass} maxlength="40" />
          </label>
          <datalist id="class-suggestions">
            {#each CLASS_SUGGESTIONS as c (c)}<option value={c}></option>{/each}
          </datalist>
          <label>
            {t("app.log.picker.level")}
            <NumberField min={1} max={100} size={3} bind:value={pickLevel} />
          </label>
          <span class="picker-acts">
            <IconAction icon="check" tone="ok" type="submit" label={t("app.log.picker.save")} />
            <IconAction icon="trash" tone="danger" label={t("app.log.picker.clear")} onclick={() => savePicker(true)} />
            <IconAction icon="close" label={t("app.log.picker.cancel")} onclick={() => (picking = false)} />
          </span>
          {#if pickError}<span class="bad">{pickError}</span>{/if}
        </form>
      {/if}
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
  .chipbtn,
  .switch {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 22px;
    padding: 1px var(--ui-pad-x) 1px 8px;
    font-size: var(--ui-detail-fs);
    line-height: 1.3;
    border-radius: var(--ui-radius-pill);
  }
  .log .chipbtn {
    min-height: 18px;
    padding: 0 6px;
  }
  .chipbtn {
    color: var(--primary);
    background: transparent;
    border: 1px solid var(--primary);
  }
  .chipbtn.unknown {
    color: var(--caution);
    border-color: var(--caution);
  }
  .switch {
    margin: 0 0 var(--space-2);
    padding: 0 2px 0 0;
    color: var(--text);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
  }
  .switch .go {
    min-height: 22px;
    font-size: var(--ui-detail-fs);
    color: inherit;
    background: none;
    border-color: transparent;
    border-radius: var(--ui-radius-pill);
    box-shadow: none;
  }
  .switch .go {
    padding: 1px 4px 1px 10px;
    color: var(--primary);
  }
  .known {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-3);
    font-size: var(--fs-xs);
  }
  .known button {
    border-radius: var(--ui-radius-pill);
    font-size: var(--ui-detail-fs);
  }
  .picker-acts {
    display: flex;
    gap: 2px;
  }
  .picker {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2);
    margin: 0 0 var(--space-3);
    font-size: var(--fs-xs);
  }
  .picker label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text-muted);
  }
  .picker :global(input.num) {
    width: 5em;
  }
  .picker .bad {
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
</style>
