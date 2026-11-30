<script lang="ts">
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
  import WealthPanel from "./lib/WealthPanel.svelte";
  import CraftPanel from "./lib/CraftPanel.svelte";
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

  $effect(() => {
    const unlisten = [
      listen<CheckEvent>("check", (e) => {
        check = e.payload;
        // A new check (its first event) shows the price view, whatever view was open.
        if (e.payload.status === "parsed" || e.payload.status === "not_an_item") showPriceCheck();
      }),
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

  // Registered at startup; later changes come with the `hotkey-issues` event.
  $effect(() => {
    invoke<HotkeyIssue[]>("get_hotkey_issues")
      .then((issues) => (hotkeyIssues = issues))
      .catch((e) => console.warn("could not read hotkey issues", e));
    invoke<Settings>("get_settings")
      .then((s) => {
        settings = s;
        setCurrentHotkeys(s.hotkeys);
        settingsLoaded = true;
      })
      .catch((e) => console.warn("could not read the settings", e));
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

  /** Views reachable from the tab row; craft needs a target, so it opens only from links. */
  const TABS: { view: "price" | "build" | "guide" | "upgrades" | "wealth" | "agent"; label: string; icon: IconName }[] = [
    { view: "price", label: "Price", icon: "price" },
    { view: "build", label: "Build", icon: "build" },
    { view: "guide", label: "Guide", icon: "guide" },
    { view: "upgrades", label: "Upgrades", icon: "upgrades" },
    { view: "wealth", label: "Wealth", icon: "wealth" },
    { view: "agent", label: "Assistant", icon: "agent" },
  ];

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

  const checkedClass = $derived(check && check.status !== "not_an_item" ? check.item.item_class : null);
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
    return `I just price-checked ${name} (the last checked item). What is it worth, and is it an upgrade for my build?`;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") hide();
  }
</script>

<svelte:window onkeydown={onKey} />

<main data-tauri-drag-region>
  <header data-tauri-drag-region>
    <img class="logo" src={APP_ICON} alt="" width="22" height="22" draggable="false" data-tauri-drag-region />
    <h1 class="brand" data-tauri-drag-region>exiled</h1>
    {#if toggleKey}<span class="hint" data-tauri-drag-region><kbd>{toggleKey}</kbd> show/hide</span>{/if}
    {#if clickThrough}<span class="badge"><Icon name="pointer" size={12} />click-through</span>{/if}
    {#if canGoBack()}<button class="icon-btn" onclick={back} aria-label="Back" title="Back"><Icon name="back" /></button>{/if}
    <button
      class="icon-btn"
      onclick={toggleSettings}
      aria-label="Settings"
      title="Settings"
      aria-pressed={nav.route.view === "settings"}
      class:active={nav.route.view === "settings"}><Icon name="settings" /></button
    >
    <button class="icon-btn" onclick={hide} aria-label="Hide" title="Hide"><Icon name="close" /></button>
  </header>

  <nav class="tabs" aria-label="Views">
    {#each TABS as tab (tab.view)}
      <button
        onclick={() => navigate({ view: tab.view })}
        aria-current={nav.route.view === tab.view ? "page" : undefined}
        class:active={nav.route.view === tab.view}><Icon name={tab.icon} size={15} /><span>{tab.label}</span></button
      >
    {/each}
  </nav>

  {#if hotkeyIssues.length && !hotkeyWarningDismissed}
    <div class="warning" role="alert">
      <ul>
        {#each hotkeyIssues as issue}
          <li>
            <kbd>{issue.keys}</kbd> ({issue.action}) is unavailable: another app uses it. Pick another key in the settings,
            or close that app and restart exiled.
          </li>
        {/each}
      </ul>
      <button onclick={() => (hotkeyWarningDismissed = true)} aria-label="Dismiss hotkey warning">×</button>
    </div>
  {/if}

  <UpdateBanner />

  {#if settingsLoaded && settings.copy_item && !settings.copy_item_notice_seen}
    <div class="notice" role="status">
      <p>
        New: with the mouse over an item in the game, {#if priceKey}<kbd>{priceKey}</kbd>{:else}the price-check hotkey{/if}
        now copies it for you. exiled presses Ctrl+C once in the game, only when you press the hotkey and the game is in
        front. Turn off "Copy the item for me" in the settings to copy items yourself.
      </p>
      <button onclick={dismissCopyNotice} aria-label="Dismiss the copy notice">×</button>
    </div>
  {/if}

  {#if logStatus.kind === "not_found"}
    <p class="log missing">Game log not found. Set the path to Client.txt in the settings.</p>
  {:else if logStatus.kind === "watching"}
    {@const p = logStatus.progress}
    {#if logStatus.status.state === "file_missing"}
      <p class="log missing" title={logStatus.path}>Waiting for the game log (Client.txt)…</p>
    {:else if logStatus.status.state === "error"}
      <p class="log missing" title={logStatus.path}>Cannot read the game log: {logStatus.status.message}</p>
    {:else}
      <p class="log" title={logStatus.path}>
        <span class="lvl">{p.level ? `Level ${p.level}` : "Level ?"}</span>{#if p.class}<span>{p.class}</span>{/if}
        <span>{p.area ?? "zone ?"}{#if p.area_level}&nbsp;(area level {p.area_level}){/if}</span>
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
  {:else if nav.route.view === "craft"}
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
      <p class="muted">The price-check hotkey is off. Set one in the settings.</p>
    {:else if settings.copy_item}
      <p class="muted">Hover an item in game and press <kbd>{priceKey}</kbd>.</p>
    {:else}
      <p class="muted">Copy an item in game (Ctrl+C), then press <kbd>{priceKey}</kbd>.</p>
    {/if}
  {:else if check.status === "not_an_item"}
    {#if settings.copy_item}
      <p class="muted">
        No Path of Exile item found. Hover an item in the game window and press the price-check hotkey again.
      </p>
    {:else}
      <p class="muted">The clipboard does not hold a Path of Exile item. Copy one with Ctrl+C first.</p>
    {/if}
  {:else}
    {@const item = check.item}
    <section class="result {item.rarity}" aria-label="Price check">
      <header class="item">
        <h2 class="name">{item.name ?? item.base_type}</h2>
        <p class="meta">
          {#if item.name}<span>{item.base_type}</span>{/if}
          {#if item.item_level}<span>ilvl {item.item_level}</span>{/if}
          {#if item.stack_size}<span>stack {item.stack_size.current}/{item.stack_size.max}</span>{/if}
          {#if item.corrupted}<span class="corrupted">corrupted</span>{/if}
        </p>
      </header>
      {#if check.status === "parsed"}
        <p class="muted">Looking up price…</p>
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
        <p class="muted">Rare, magic and normal items are priced with the trade site, which is off.</p>
        <button class="link" onclick={() => navigate({ view: "settings" })}>Open settings</button>
      {:else if check.search}
        <!-- A trade search was built but found no price: offer it for editing. -->
        {#key check}
          <QuoteView
            filters={check.search.filters}
            skippedMods={check.search.skipped_mods}
            reason={check.reason}
            {clickThrough}
          />
        {/key}
      {:else}
        <p class="muted">{check.reason}</p>
      {/if}
    </section>

    <!-- Memory only: the build and this check; no request, no clipboard read. -->
    <BuildVerdictLine {check} />

    <nav class="links" aria-label="Item actions">
      {#if compareSlots.length === 1}
        <button
          class="link"
          onclick={() => navigate({ view: "upgrades", slot: compareSlots[0], compare: { kind: "last_checked" } })}
          ><Icon name="compare" size={14} />Compare to my {compareSlots[0]}</button
        >
      {:else if compareSlots.length}
        <span class="muted">Compare to my</span>
        {#each compareSlots as slot (slot)}
          <button class="link" onclick={() => navigate({ view: "upgrades", slot, compare: { kind: "last_checked" } })}
            >{slot}</button
          >
        {/each}
      {/if}
      {#if CRAFTABLE.includes(item.rarity)}
        <button class="link" onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}
          ><Icon name="craft" size={14} />Craft this</button
        >
      {/if}
      <!-- Pre-fills the question; the assistant runs only when the player clicks Send. -->
      <button class="link" onclick={() => navigate({ view: "agent", prompt: askPrompt(item.name ?? item.base_type) })}
        ><Icon name="agent" size={14} />Ask the assistant</button
      >
    </nav>

    {#if item.modifiers.length}
      <ul class="mods" aria-label="Modifiers">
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

  <footer>Not affiliated with or endorsed by Grinding Gear Games.</footer>
</main>
<div class="grip" aria-hidden="true" title="Drag to resize" onpointerdown={startResize}></div>

<style>
  main {
    position: relative;
    box-sizing: border-box;
    height: calc(100vh - 16px);
    margin: 8px;
    padding: var(--pad-y) var(--pad-x);
    background: var(--bg);
    border: var(--panel-border);
    border-radius: var(--radius-panel);
    box-shadow: var(--panel-shadow);
    backdrop-filter: var(--panel-blur);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--line-strong) transparent;
  }
  main > header {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 calc(-1 * var(--pad-x)) var(--space-2);
    padding: 0 var(--pad-x) var(--space-2);
    border-bottom: 1px solid var(--line);
    background: var(--header-bg);
    cursor: move;
  }
  .logo {
    flex: none;
    border-radius: var(--radius-sm);
  }
  .brand {
    margin: 0;
    flex: 1;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: var(--display-weight);
    letter-spacing: var(--brand-tracking);
    text-transform: var(--brand-transform);
    color: var(--brand);
  }
  .hint {
    font-size: var(--fs-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--fs-xs);
    padding: 1px 6px;
    color: var(--warn);
    border: 1px solid var(--warn-line);
    border-radius: var(--radius-sm);
    background: var(--warn-bg);
  }
  .icon-btn {
    display: inline-grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    color: var(--text-muted);
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius);
    cursor: pointer;
    transition: color var(--dur) ease, background var(--dur) ease;
  }
  .icon-btn:hover {
    color: var(--text);
    background: var(--hover-bg);
  }
  .icon-btn.active {
    color: var(--accent);
    border-color: var(--line-strong);
  }
  .tabs {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: var(--tab-gap);
    margin: 0 0 var(--space-3);
    padding: var(--tabs-pad);
    background: var(--tabs-bg);
    border: var(--tabs-border);
    border-radius: var(--radius);
  }
  .tabs button {
    display: flex;
    flex-direction: var(--tab-direction);
    align-items: center;
    justify-content: center;
    gap: var(--tab-icon-gap);
    min-height: 30px;
    padding: var(--tab-pad);
    font: inherit;
    font-size: var(--fs-xs);
    letter-spacing: var(--label-tracking);
    text-transform: var(--label-transform);
    color: var(--text-muted);
    background: none;
    border: none;
    border-bottom: var(--tab-indicator-size) solid transparent;
    border-radius: var(--tab-radius);
    cursor: pointer;
    transition: color var(--dur) ease, background var(--dur) ease;
  }
  .tabs button:hover {
    color: var(--text);
    background: var(--hover-bg);
  }
  .tabs button.active {
    color: var(--tab-active-fg);
    background: var(--tab-active-bg);
    border-bottom-color: var(--tab-indicator);
    box-shadow: var(--tab-active-shadow);
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-3);
  }
  .links .muted {
    margin: 0;
    font-size: var(--fs-sm);
  }
  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .notice,
  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0 0 var(--space-2);
    padding: 6px 8px;
    border-radius: var(--radius);
  }
  .notice {
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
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
    background: none;
    border: none;
    color: inherit;
    font-size: var(--fs-lg);
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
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
    content: "·";
    margin-right: var(--space-2);
    color: var(--text-faint);
  }
  .log .lvl {
    color: var(--text-2);
  }
  .log.missing {
    color: var(--warn);
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--link-fg);
    background: var(--chip-bg);
    border: 1px solid var(--chip-line);
    border-radius: var(--radius);
    cursor: pointer;
    transition: background var(--dur) ease, border-color var(--dur) ease;
  }
  .link:hover {
    background: var(--hover-bg);
    border-color: var(--accent);
  }
  .result {
    margin: 0 0 var(--space-3);
    padding: var(--space-3);
    background: var(--result-bg);
    border: var(--result-border);
    border-left: var(--result-accent-size) solid var(--rarity, var(--accent));
    border-radius: var(--radius-lg);
    box-shadow: var(--result-shadow);
  }
  .result.rare { --rarity: var(--r-rare); }
  .result.unique { --rarity: var(--r-unique); }
  .result.magic { --rarity: var(--r-magic); }
  .result.currency { --rarity: var(--r-currency); }
  .result.normal { --rarity: var(--text-2); }
  .item {
    margin: 0 0 var(--space-2);
  }
  .item .name {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: var(--display-weight);
    letter-spacing: var(--display-tracking);
    color: var(--rarity, var(--text));
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-2);
    margin: 2px 0 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .meta span + span::before {
    content: "·";
    margin-right: var(--space-2);
    color: var(--text-faint);
  }
  .muted {
    color: var(--text-muted);
    margin: 4px 0;
  }
  .corrupted {
    color: var(--danger);
  }
  .mods {
    list-style: none;
    padding: var(--space-2) 0 0;
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--r-magic);
    border-top: 1px solid var(--line);
  }
  .mods li {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
    margin: 3px 0;
  }
  .mods .implicit,
  .mods .rune,
  .mods .enchant {
    color: var(--text-2);
  }
  .tier {
    flex: none;
    min-width: 22px;
    text-align: center;
    font-family: var(--font-num);
    font-size: var(--fs-2xs);
    color: var(--text-muted);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  kbd {
    font-family: var(--font-num);
    font-size: 0.92em;
    border: 1px solid var(--line-strong);
    border-bottom-width: 2px;
    border-radius: var(--radius-sm);
    padding: 0 4px;
    color: var(--text);
  }
  footer {
    margin-top: var(--space-3);
    font-size: var(--fs-2xs);
    color: var(--text-faint);
  }
  .grip {
    position: fixed;
    right: 9px;
    bottom: 9px;
    width: 14px;
    height: 14px;
    cursor: se-resize;
    background: linear-gradient(135deg, transparent 50%, var(--line-strong) 50%, var(--line-strong) 60%, transparent 60%, transparent 70%, var(--line-strong) 70%, var(--line-strong) 80%, transparent 80%);
  }
</style>
