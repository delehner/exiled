<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { DEFAULT_SETTINGS, type CheckEvent, type HotkeyIssue, type LogStatus, type Settings } from "./lib/types";
  import QuoteView from "./lib/QuoteView.svelte";
  import { setCurrentHotkeys } from "./lib/hotkeys.svelte";
  import SettingsPanel from "./lib/SettingsPanel.svelte";
  import BuildPanel from "./lib/BuildPanel.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";
  import CraftPanel from "./lib/CraftPanel.svelte";
  import { nav, navigate, back, showPriceCheck } from "./lib/nav.svelte";

  /** Rarities a craft plan is offered for (never uniques). */
  const CRAFTABLE = ["normal", "magic", "rare"];

  let check = $state<CheckEvent | null>(null);
  let clickThrough = $state(false);
  let settingsOpen = $state(false);
  // The Build view replaces the price check until closed; a new price check shows it again.
  let buildOpen = $state(false);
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
        buildOpen = false;
        showPriceCheck();
      }),
      listen<boolean>("click-through", (e) => (clickThrough = e.payload)),
      // Tray menu → Settings.
      listen("open-settings", () => (settingsOpen = true)),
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

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") hide();
  }
</script>

<svelte:window onkeydown={onKey} />

<main data-tauri-drag-region>
  <header data-tauri-drag-region>
    <span class="brand">exiled</span>
    {#if clickThrough}<span class="badge">click-through</span>{/if}
    <button
      class="text"
      onclick={() => {
        if (nav.route.view === "craft") showPriceCheck();
        buildOpen = !buildOpen;
      }}
      aria-pressed={buildOpen}
      class:active={buildOpen}>Build</button
    >
    <button
      onclick={() => (settingsOpen = !settingsOpen)}
      aria-label="Settings"
      aria-expanded={settingsOpen}
      aria-controls="settings"
      class:active={settingsOpen}>⚙︎</button
    >
    <button onclick={hide} aria-label="Hide">×</button>
  </header>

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

  {#if settingsOpen}<SettingsPanel
      onchange={(s) => {
        settings = s;
        setCurrentHotkeys(s.hotkeys);
      }}
    />{/if}

  {#if nav.route.view === "craft"}
    <button class="link" onclick={back}>← Back</button>
    <CraftPanel
      source={nav.route.target}
      {clickThrough}
      tradeEnabled={settings.trade_enabled}
      onopensettings={() => (settingsOpen = true)}
    />
  {:else if buildOpen}
    <BuildPanel {clickThrough} onopensettings={() => (settingsOpen = true)} />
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
        {#if !settingsOpen}
          <button class="link" onclick={() => (settingsOpen = true)}>Open settings</button>
        {/if}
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

    {#if CRAFTABLE.includes(item.rarity)}
      <p class="links">
        <button class="link" onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}
          >Craft this</button
        >
      </p>
    {/if}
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

  <footer>Not affiliated with or endorsed by Grinding Gear Games.</footer>
</main>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    font: 13px/1.4 system-ui, sans-serif;
    color: #e8e2d6;
    user-select: none;
  }
  main {
    margin: 8px;
    padding: 10px 12px;
    background: rgba(18, 16, 14, 0.94);
    border: 1px solid #5c4a32;
    border-radius: 8px;
    max-height: calc(100vh - 16px);
    overflow-y: auto;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .brand {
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
