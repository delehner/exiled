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
  const TABS: { view: "price" | "build" | "guide" | "upgrades" | "wealth" | "agent"; label: string }[] = [
    { view: "price", label: "Price" },
    { view: "build", label: "Build" },
    { view: "guide", label: "Guide" },
    { view: "upgrades", label: "Upgrades" },
    { view: "wealth", label: "Wealth" },
    { view: "agent", label: "Assistant" },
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
    {#if clickThrough}<span class="badge">click-through</span>{/if}
    {#if canGoBack()}<button class="text" onclick={back}>← Back</button>{/if}
    <button
      onclick={toggleSettings}
      aria-label="Settings"
      aria-pressed={nav.route.view === "settings"}
      class:active={nav.route.view === "settings"}>⚙︎</button
    >
    <button onclick={hide} aria-label="Hide">×</button>
  </header>

  <nav class="tabs" aria-label="Views">
    {#each TABS as tab (tab.view)}
      <button
        onclick={() => navigate({ view: tab.view })}
        aria-current={nav.route.view === tab.view ? "page" : undefined}
        class:active={nav.route.view === tab.view}>{tab.label}</button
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
        {#if p.level}Level {p.level}{#if p.class} {p.class}{/if}{:else}Level ?{/if}
        · {p.area ?? "zone ?"}{#if p.area_level} (area level {p.area_level}){/if}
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
    <section class="item {item.rarity}">
      {#if item.name}<h1>{item.name}</h1>{/if}
      <h2>{item.base_type}</h2>
      <p class="meta">
        {item.item_class ?? ""}
        {#if item.item_level} · ilvl {item.item_level}{/if}
        {#if item.stack_size} · stack {item.stack_size.current}/{item.stack_size.max}{/if}
        {#if item.corrupted} · <span class="corrupted">corrupted</span>{/if}
      </p>
    </section>

    <!-- Memory only: the build and this check; no request, no clipboard read. -->
    <BuildVerdictLine {check} />

    <section class="price">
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

    <nav class="links" aria-label="Item actions">
      {#if compareSlots.length === 1}
        <button
          class="link"
          onclick={() => navigate({ view: "upgrades", slot: compareSlots[0], compare: { kind: "last_checked" } })}
          >Compare to my {compareSlots[0]}</button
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
          >Craft this</button
        >
      {/if}
      <!-- Pre-fills the question; the assistant runs only when the player clicks Send. -->
      <button class="link" onclick={() => navigate({ view: "agent", prompt: askPrompt(item.name ?? item.base_type) })}
        >Ask the assistant</button
      >
    </nav>

    {#if item.modifiers.length}
      <ul class="mods">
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
  :global(html, body) {
    margin: 0;
    background: transparent;
    font: 13px/1.4 system-ui, sans-serif;
    color: #e8e2d6;
    user-select: none;
  }
  main {
    position: relative;
    box-sizing: border-box;
    height: calc(100vh - 16px);
    margin: 8px;
    padding: 10px 12px;
    background: rgba(18, 16, 14, 0.94);
    border: 1px solid #5c4a32;
    border-radius: 8px;
    overflow-y: auto;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: -2px 0 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid #3b2f1f;
    cursor: move;
  }
  .logo {
    flex: none;
    border-radius: 5px;
  }
  .hint {
    font-size: 11px;
    color: #9a9080;
    white-space: nowrap;
  }
  .grip {
    position: fixed;
    right: 9px;
    bottom: 9px;
    width: 14px;
    height: 14px;
    cursor: se-resize;
    background: linear-gradient(135deg, transparent 50%, #5c4a32 50%, #5c4a32 60%, transparent 60%, transparent 70%, #5c4a32 70%, #5c4a32 80%, transparent 80%);
  }
  .brand {
    margin: 0;
    font-size: 15px;
    letter-spacing: 0.04em;
    font-weight: 600;
    color: #c8a46a;
    flex: 1;
  }
  .badge {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    background: #3b2f1f;
  }
  header button {
    background: none;
    border: none;
    color: inherit;
    font-size: 18px;
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
  }
  header button.text {
    font-size: 12px;
    padding: 1px 6px;
    border: 1px solid #5c4a32;
    border-radius: 4px;
  }
  header button.active {
    color: #c8a46a;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 0 0 8px;
  }
  .tabs button {
    padding: 1px 6px;
    font: inherit;
    font-size: 12px;
    color: #9a9080;
    background: none;
    border: 1px solid #3b2f1f;
    border-radius: 4px;
    cursor: pointer;
  }
  .tabs button.active {
    color: #c8a46a;
    border-color: #5c4a32;
    background: #2a231a;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 0 0 10px;
  }
  .links .muted {
    margin: 0;
    font-size: 12px;
  }
  button:focus-visible {
    outline: 2px solid #c8a46a;
    outline-offset: 1px;
  }
  .notice {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0 0 8px;
    padding: 6px 8px;
    color: #d8cfbf;
    background: #2a2418;
    border: 1px solid #5c4a32;
    border-radius: 4px;
  }
  .notice p {
    flex: 1;
    margin: 0;
  }
  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0 0 8px;
    padding: 6px 8px;
    color: #e8b36a;
    background: #3b2a12;
    border: 1px solid #7a5520;
    border-radius: 4px;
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
    font-size: 16px;
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
  }
  .log {
    margin: 0 0 8px;
    font-size: 11px;
    color: #9a9080;
  }
  .log.missing {
    color: #c8a46a;
  }
  .link {
    padding: 2px 8px;
    font: inherit;
    font-size: 12px;
    color: #c8a46a;
    background: #3b2f1f;
    border: 1px solid #5c4a32;
    border-radius: 4px;
    cursor: pointer;
  }
  h1,
  h2 {
    margin: 0;
    font-size: 15px;
  }
  h2 {
    font-weight: 400;
  }
  .item.rare h1 { color: #e6d46a; }
  .item.unique h1, .item.unique h2 { color: #c9783a; }
  .item.magic h2 { color: #8888ff; }
  .item.currency h2 { color: #bba77a; }
  .meta,
  .muted {
    color: #9a9080;
    margin: 4px 0;
  }
  .corrupted { color: #d24545; }
  .price {
    margin: 10px 0;
    padding: 8px 0;
    border-top: 1px solid #3b2f1f;
    border-bottom: 1px solid #3b2f1f;
  }
  .mods {
    list-style: none;
    padding: 0;
    margin: 0;
    color: #8f8fff;
  }
  .mods li { margin: 2px 0; }
  .mods .implicit, .mods .rune, .mods .enchant { color: #b0b0b0; }
  .tier {
    font-size: 10px;
    color: #9a9080;
    margin-left: 4px;
  }
  kbd {
    border: 1px solid #5c4a32;
    border-radius: 3px;
    padding: 0 4px;
  }
  footer {
    margin-top: 10px;
    font-size: 10px;
    color: #6f675b;
  }
</style>
