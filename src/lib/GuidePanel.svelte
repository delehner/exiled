<script lang="ts">
  // The build guide (crates/guide, src-tauri/src/guide.rs): the next passives, gems and
  // gear of the imported build at the character's level. The level is the one the player
  // types here, else the game log's (only with "Read game log" on; local), else the
  // build's. Gear steps link to upgrades and crafting; navigating never searches trade nor
  // reads the clipboard. "Done" marks stay on this machine (localStorage); a mark can be
  // undone from the "Done" list, and "Reset progress" clears them all.
  // Gear for your level (upgrades::progression): per slot, an item the character can wear
  // now with the slot's key stats, and the build's item as the long-term goal. "Price it"
  // is the only thing that searches trade: one search per click (price_guide_gear).
  // "Save .build" (save_build_file) writes the in-game Build Planner file only where the
  // player confirms the native Save dialog.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { GearProgression, GuidePosition, GuideStep } from "./domain";
  import { navigate } from "./nav.svelte";
  import type { Quote, SearchError } from "./types";

  /** `guide::GuideView` (src-tauri/src/guide.rs). */
  interface GuideView {
    steps: GuideStep[];
    position: GuidePosition;
    level_source: "typed" | "log" | "build" | "none";
    typed_level: number | null;
    tree: { loaded: boolean; game_version: string | null; note: string | null };
    gear: GearProgression[];
  }

  /** A "Price it" result per slot. */
  type GearPrice = { state: "busy" } | { state: "priced"; quote: Quote } | { state: "error"; message: string };

  const SHOWN = 5;

  let guide = $state<GuideView | null>(null);
  let loaded = $state(false);
  let error = $state<string | null>(null);
  let levelText = $state("");
  let showAll = $state(false);
  let showDone = $state(false);
  let confirmReset = $state(false);
  let done = $state<Set<string>>(new Set());
  let prices = $state<Record<string, GearPrice>>({});
  let saving = $state(false);
  let saveNote = $state<string | null>(null);
  let saveError = $state(false);

  /** "Save .build": the only write to a game folder, through the native Save dialog. */
  async function saveBuildFile() {
    if (saving) return;
    saving = true;
    saveNote = null;
    saveError = false;
    try {
      const saved = await invoke<string | null>("save_build_file");
      saveNote = saved ? `Saved ${saved}. Open the Build Planner in game to load it.` : null;
    } catch (e: unknown) {
      saveNote = String(e);
      saveError = true;
    } finally {
      saving = false;
    }
  }

  /**
   * Small stable hash of the build's step ids, so marks belong to one build. The ids are
   * sorted: passive ids name the node a step heads for (crates/guide), so a new passive
   * order keeps the marks. Marks saved before ids were node-based (positional) are not
   * carried over.
   */
  function buildKey(steps: GuideStep[]): string {
    let h = 5381;
    const ids = steps.map((s) => s.id).sort();
    for (const id of ids) for (const c of id + "|") h = ((h * 33) ^ c.charCodeAt(0)) >>> 0;
    return `exiled.guide.done.v2.${h.toString(36)}`;
  }

  /**
   * Marks saved before step ids named their node (keys without "v2") can't be mapped to
   * the new ids: they are removed once, so they don't linger in localStorage.
   */
  function dropOldMarks() {
    try {
      const old: string[] = [];
      for (let i = 0; i < localStorage.length; i++) {
        const key = localStorage.key(i);
        if (key?.startsWith("exiled.guide.done.") && !key.startsWith("exiled.guide.done.v2.")) old.push(key);
      }
      for (const key of old) localStorage.removeItem(key);
    } catch (e) {
      console.warn("could not clear old guide marks", e);
    }
  }

  function loadDone(steps: GuideStep[]) {
    try {
      const raw = localStorage.getItem(buildKey(steps));
      done = new Set(raw ? (JSON.parse(raw) as string[]) : []);
    } catch {
      done = new Set();
    }
  }

  function saveDone(next: Set<string>) {
    if (!guide) return;
    done = next;
    try {
      if (next.size === 0) localStorage.removeItem(buildKey(guide.steps));
      else localStorage.setItem(buildKey(guide.steps), JSON.stringify([...next]));
    } catch (e) {
      console.warn("could not save the guide marks", e);
    }
  }

  /** Marks a step done, or undoes the mark: both ways, saved right away. */
  function toggleDone(id: string) {
    const next = new Set(done);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    saveDone(next);
  }

  /** "Reset progress": clears every mark of this build (asks for a second click). */
  function resetProgress() {
    if (!confirmReset) {
      confirmReset = true;
      return;
    }
    confirmReset = false;
    showDone = false;
    saveDone(new Set());
  }

  /** Bumped whenever the level changes: a "Price it" answer for an older level is dropped. */
  let priceGeneration = 0;

  function clearPrices() {
    priceGeneration += 1;
    prices = {};
  }

  async function priceGear(slot: string) {
    if (!guide || prices[slot]?.state === "busy") return;
    const level = guide.gear.find((g) => g.slots[0] === slot)?.level;
    if (!level) return;
    const generation = priceGeneration;
    prices = { ...prices, [slot]: { state: "busy" } };
    try {
      const quote = await invoke<Quote>("price_guide_gear", { slot, level });
      if (generation !== priceGeneration) return;
      prices = { ...prices, [slot]: { state: "priced", quote } };
    } catch (e: unknown) {
      if (generation !== priceGeneration) return;
      const err = e as Partial<SearchError>;
      const message =
        err?.message === "trade_disabled"
          ? "The trade site is off in the settings."
          : err?.no_listings
            ? "No listings at this level and these stats."
            : err?.wait_secs
              ? `Rate limited: try again in ${err.wait_secs} s.`
              : String(err?.message ?? e);
      prices = { ...prices, [slot]: { state: "error", message } };
    }
  }

  function money(value: number, unit: string | null): string {
    const shown = value >= 10 ? Math.round(value).toString() : value.toFixed(1);
    return unit ? `${shown} ${unit}` : shown;
  }

  async function refresh() {
    try {
      guide = await invoke<GuideView | null>("get_guide");
      error = null;
      if (guide) {
        loadDone(guide.steps);
        levelText = guide.typed_level?.toString() ?? "";
      }
    } catch (e: unknown) {
      error = String(e);
    } finally {
      loaded = true;
    }
  }

  $effect(() => {
    dropOldMarks();
    refresh();
    const unlisten = listen<GuidePosition>("guide-position", (e) => {
      if (!guide) return;
      const levelChanged = guide.position.level !== e.payload.level;
      guide = { ...guide, position: e.payload };
      // The gear for your level follows the level; prices for the old level go.
      if (levelChanged) {
        clearPrices();
        refresh();
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  });

  async function setLevel(level: number | null) {
    error = null;
    clearPrices();
    try {
      await invoke("set_guide_level", { level });
      await refresh();
    } catch (e: unknown) {
      error = String(e);
    }
  }

  function submitLevel(e: SubmitEvent) {
    e.preventDefault();
    const text = levelText.trim();
    if (!text) return setLevel(null);
    const level = Number(text);
    if (!Number.isInteger(level) || level < 1 || level > 100) {
      error = "Type a level from 1 to 100.";
      return;
    }
    setLevel(level);
  }

  const upcoming = $derived(guide ? guide.steps.slice(guide.position.done).filter((s) => !done.has(s.id)) : []);
  const shown = $derived(showAll ? upcoming : upcoming.slice(0, SHOWN));
  const doneSteps = $derived(guide ? guide.steps.filter((s) => done.has(s.id)) : []);
  const gearLevel = $derived(guide?.gear[0]?.level ?? null);
  const source = $derived.by(() => {
    if (!guide) return "";
    const level = guide.position.level;
    switch (guide.level_source) {
      case "typed":
        return `Level ${level} (typed)`;
      case "log":
        return `Level ${level} (game log)${guide.position.area ? ` · ${guide.position.area}` : ""}`;
      case "build":
        return `Level ${level} (the build's level; type yours or turn on the game log)`;
      default:
        return "From the start (type your level)";
    }
  });

  function slotOf(step: GuideStep): string | null {
    return step.kind.kind === "gear" ? (step.kind.target.slots[0] ?? null) : null;
  }
</script>

<section class="guide" aria-labelledby="guide-title">
  <h2 id="guide-title">Build guide</h2>
  {#if !loaded}
    <p class="muted">Loading…</p>
  {:else if error && !guide}
    <p class="error" role="alert">{error}</p>
  {:else if !guide}
    <p class="muted">Import a Path of Building code in the Build view to get a levelling guide.</p>
  {:else}
    <p class="position">{source}</p>
    <form class="level" onsubmit={submitLevel}>
      <label for="guide-level">My level</label>
      <input id="guide-level" inputmode="numeric" maxlength="3" bind:value={levelText} placeholder="—" />
      <button type="submit">Set</button>
      {#if guide.typed_level !== null}
        <button type="button" onclick={() => setLevel(null)}>Follow game log / build</button>
      {/if}
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <aside class="import-tip" aria-label="See the passive tree in game">
      <strong>See the whole tree in game:</strong> Path of Exile 2 has an in-game <em>Build Planner</em> that loads
      <code>.build</code> files from <code>Documents\My Games\Path of Exile 2\BuildPlanner</code>.
      <button class="save-build" onclick={saveBuildFile} disabled={saving || !guide.tree.loaded}
        >{saving ? "Saving…" : "Save .build"}</button
      >
      opens a Save dialog there (you pick the name; nothing is written unless you save). The file has the passive tree
      only, no skills or items; Path of Building 2's <em>Import/Export Build</em> → <em>Export to in-game build planner</em>
      writes a fuller one. Then open the Build Planner in game and follow the order below. (Format as Path of Building
      2 writes it; the in-game steps may change with patches.)
      {#if !guide.tree.loaded}<br />Needs the passive tree data (not loaded).{/if}
      {#if saveNote}<br /><span class:error={saveError}>{saveNote}</span>{/if}
    </aside>

    {#if upcoming.length === 0}
      <p class="muted">Nothing left at this level. {guide.position.done} earlier steps are behind you.</p>
    {:else}
      <ol class="steps">
        {#each shown as step (step.id)}
          {@const slot = slotOf(step)}
          <li class={step.kind.kind}>
            <label>
              <input type="checkbox" checked={done.has(step.id)} onchange={() => toggleDone(step.id)} />
              <span class="lvl">{step.level ?? "·"}</span>
              <span class="text">{step.text}</span>
            </label>
            {#if slot}
              <span class="links">
                <button class="link" onclick={() => navigate({ view: "upgrades", slot })}>Find an upgrade</button>
                {#if step.kind.kind === "gear" && !step.kind.target.unique_name}
                  <button class="link" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot } })}
                    >Craft it</button
                  >
                {/if}
              </span>
            {/if}
          </li>
        {/each}
      </ol>
      {#if upcoming.length > SHOWN}
        <button class="link" onclick={() => (showAll = !showAll)}
          >{showAll ? "Show only the next steps" : `Show all ${upcoming.length} remaining steps`}</button
        >
      {/if}
    {/if}

    {#if doneSteps.length > 0}
      <div class="done-bar">
        <button class="link" onclick={() => (showDone = !showDone)} aria-expanded={showDone}
          >{showDone ? "Hide" : "Show"} {doneSteps.length} step{doneSteps.length === 1 ? "" : "s"} marked done</button
        >
        <button class="link" onclick={resetProgress}
          >{confirmReset ? "Click again to clear every mark" : "Reset progress"}</button
        >
        {#if confirmReset}
          <button class="link" onclick={() => (confirmReset = false)}>Keep them</button>
        {/if}
      </div>
      {#if showDone}
        <ol class="steps done-list">
          {#each doneSteps as step (step.id)}
            <li class={step.kind.kind}>
              <label>
                <input type="checkbox" checked onchange={() => toggleDone(step.id)} />
                <span class="lvl">{step.level ?? "·"}</span>
                <span class="text">{step.text}</span>
              </label>
            </li>
          {/each}
        </ol>
      {/if}
    {/if}

    {#if guide.gear.length > 0}
      <h3>Gear for level {gearLevel}</h3>
      <p class="muted">
        What to wear now on the way to the build's items: an item you can equip at your level with the slot's key stats,
        then the build's item as the long-term goal. Prices only when you click "Price it" (one trade search).
      </p>
      <ul class="gear">
        {#each guide.gear as g (g.slots[0])}
          {@const slot = g.slots[0]}
          {@const price = prices[slot]}
          <li>
            <span class="slot">{g.slots.join(" / ")}</span>
            {#if g.goal_wearable}
              <span class="now">You can wear the goal now (requires level {g.goal_level}).</span>
            {/if}
            <span class="now">Now: {g.now_text}</span>
            <span class="actions">
              <button class="link" disabled={price?.state === "busy"} onclick={() => priceGear(slot)}
                >{price?.state === "busy" ? "Searching…" : price ? "Price again" : "Price it"}</button
              >
              {#if price?.state === "priced"}
                <span class="price"
                  >about {money(price.quote.value, price.quote.unit)}{price.quote.volume
                    ? ` (${price.quote.volume} listings)`
                    : ""}</span
                >
              {:else if price?.state === "error"}
                <span class="error">{price.message}</span>
              {/if}
            </span>
            <span class="goal"
              >Goal: {g.goal.unique_name ? `${g.goal.unique_name} (unique)` : g.goal.name}{g.goal_level
                ? `, level ${g.goal_level}`
                : ""}{g.goal_budget !== null ? ` · budget tier about ${money(g.goal_budget, g.goal_unit)}` : ""}</span
            >
            <span class="links">
              <button class="link" onclick={() => navigate({ view: "upgrades", slot })}>Find an upgrade</button>
              {#if !g.goal.unique_name}
                <button class="link" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot } })}
                  >Craft it</button
                >
              {/if}
            </span>
          </li>
        {/each}
      </ul>
    {/if}

    <p class="muted">
      Levels come from the PoB tree, skill and item set titles, the items' level requirements, or an estimate.
      {#if guide.tree.loaded}
        Passives ordered with the official passive tree data ({guide.tree.game_version}).
      {:else}
        Passive tree data not loaded{guide.tree.note ? ` (${guide.tree.note})` : ""}: passives are listed per tree
        without order or names.
      {/if}
    </p>
  {/if}
</section>

<style>
  .guide {
    margin-bottom: 8px;
  }
  .position {
    margin: 2px 0;
    font-size: var(--fs-sm);
  }
  .level {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
    font-size: var(--fs-sm);
  }
  .level input {
    width: 3.5em;
    padding: 1px 4px;
    font: inherit;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  .steps {
    margin: 6px 0;
    padding: 0;
    list-style: none;
  }
  .steps li {
    margin: 3px 0;
    font-size: var(--fs-sm);
  }
  .steps label {
    display: flex;
    gap: 6px;
    align-items: baseline;
    cursor: pointer;
  }
  .lvl {
    min-width: 2em;
    color: var(--text-muted);
    text-align: right;
  }
  li.gem .text {
    color: var(--info);
  }
  li.gear .text {
    color: var(--text);
  }
  li.ascendancy .text {
    color: var(--accent);
  }
  .import-tip {
    margin: 6px 0;
    padding: 6px 8px;
    font-size: var(--fs-xs);
    line-height: 1.4;
    color: var(--text);
    background: var(--surface-active);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
  }
  .import-tip .save-build {
    margin: 0 2px;
    padding: 0 6px;
    font-size: 11px;
  }
  .import-tip code {
    font-size: var(--fs-2xs);
    color: var(--accent);
  }
  .done-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin: 4px 0;
  }
  .done-list .text {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .gear {
    margin: 4px 0;
    padding: 0;
    list-style: none;
  }
  .gear li {
    display: flex;
    flex-direction: column;
    gap: 1px;
    margin: 6px 0;
    font-size: var(--fs-sm);
  }
  .gear .slot {
    color: var(--accent);
  }
  .gear .goal {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }
  .gear .actions {
    display: flex;
    gap: 8px;
    align-items: baseline;
    font-size: var(--fs-xs);
  }
  .gear .links {
    margin-left: 0;
  }
  .links {
    display: flex;
    gap: 8px;
    margin-left: calc(2em + 24px);
  }
</style>
