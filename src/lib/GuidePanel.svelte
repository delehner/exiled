<script lang="ts">
  import { textOf } from "./i18n/text";
  import { formatNumber, t, type MessageKey } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { slotName } from "./i18n/names";
  import { reasonText } from "./i18n/errors";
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
  import InfoTip from "./InfoTip.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Section from "./ui/Section.svelte";
  import CampaignStep from "./CampaignStep.svelte";
  import NumberField from "./ui/NumberField.svelte";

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
  let levelValue = $state<number | null>(null);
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
      saveNote = saved ? t("guide.saved", { file: saved }) : null;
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
          ? t("trade.off")
          : err?.no_listings
            ? t("guide.noListings")
            : err?.wait_secs
              ? t("guide.rateLimited", { seconds: err.wait_secs })
              : typeof err?.message === "string"
                ? reasonText(err.message, err.code)
                : String(e);
      prices = { ...prices, [slot]: { state: "error", message } };
    }
  }

  function money(value: number, unit: string | null): string {
    const digits = value >= 10 ? 0 : 1;
    const shown = formatNumber(value, { minimumFractionDigits: digits, maximumFractionDigits: digits });
    return unit ? `${shown} ${unit}` : shown;
  }

  async function refresh() {
    try {
      guide = await invoke<GuideView | null>("get_guide");
      error = null;
      if (guide) {
        loadDone(guide.steps);
        levelValue = guide.typed_level ?? null;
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
    const level = levelValue;
    if (level === null) return setLevel(null);
    if (!Number.isInteger(level) || level < 1 || level > 100) {
      error = t("guide.levelRange");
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
        return t("guide.source.typed", { level: level ?? "?" });
      case "log":
        return t("guide.source.log", { level: level ?? "?" }) + (guide.position.area ? ` · ${guide.position.area}` : "");
      case "build":
        return t("guide.source.build", { level: level ?? "?" });
      default:
        return t("guide.source.none");
    }
  });

  const ICON: Record<string, string> = {
    passives: "M12 3a3 3 0 100 6 3 3 0 000-6z M5 18a2.5 2.5 0 100 5 M19 18a2.5 2.5 0 100 5 M12 9v4 M12 13l-6 5 M12 13l6 5",
    ascendancy: "M12 3l2.6 5.6 6 .7-4.4 4.1 1.2 6L12 16.5 6.6 19.4l1.2-6L3.4 9.3l6-.7z",
    gem: "M7 4h10l4 5-9 11L3 9z M3 9h18 M9 4l3 5 3-5 M12 9v11",
    gear: "M8 4l-4 3 2 4 2-1v10h8V10l2 1 2-4-4-3-4 2z",
    note: "M6 3h9l3 3v15H6z M9 10h6 M9 14h6",
  };
  const KIND_WORD: Record<string, MessageKey> = {
    passives: "guide.kind.passives",
    ascendancy: "guide.kind.ascendancy",
    gem: "guide.kind.gem",
    gear: "guide.kind.gear",
    note: "guide.kind.note",
  };

  function slotOf(step: GuideStep): string | null {
    return step.kind.kind === "gear" ? (step.kind.target.slots[0] ?? null) : null;
  }
</script>

{#snippet kindIcon(kind: string)}
  <span class="kind {kind}" title={t(KIND_WORD[kind] ?? "guide.kind.note")}>
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round" focusable="false" role="img" aria-label={t(KIND_WORD[kind] ?? "guide.kind.note")}
      ><path d={ICON[kind] ?? ICON.note} /></svg
    >
  </span>
{/snippet}

<section class="guide" aria-labelledby="guide-title">
  <div class="h2row">
    <h2 id="guide-title">{t("guide.title")}</h2>
    {#if loaded && guide}
      <InfoTip label={t("guide.tip.label")}>
      <Rich text={t("guide.tip")}
        >{#snippet title()}<strong>{t("guide.tip.title")}</strong>{/snippet}{#snippet planner()}<em
            >{t("guide.tip.planner")}</em
          >{/snippet}{#snippet ext()}<code>.build</code>{/snippet}{#snippet folder()}<code
            >Documents\My Games\Path of Exile 2\BuildPlanner</code
          >{/snippet}{#snippet save()}<button class="save-build" onclick={saveBuildFile} disabled={saving || !guide?.tree.loaded}
            >{saving ? t("guide.saving") : t("guide.save")}</button
          >{/snippet}{#snippet pobMenu()}<em>Import/Export Build</em> → <em>Export to in-game build planner</em>{/snippet}</Rich
      >
      {#if !guide.tree.loaded}<br />{t("guide.tip.needsTree")}{/if}
      {#if saveNote}<br /><span class:error={saveError}>{saveNote}</span>{/if}
    </InfoTip>
      <InfoTip label={t("common.moreInfo")}>
      <p>
        {t("guide.levelsFrom")}
        {#if guide.tree.loaded}
          {t("guide.treeLoaded", { version: guide.tree.game_version ?? "?" })}
        {:else}
          {t("guide.treeMissing", { note: guide.tree.note ? ` (${guide.tree.note})` : "" })}
        {/if}
      </p>
    </InfoTip>
    {/if}
  </div>
  <CampaignStep />
  {#if !loaded}
    <p class="muted">{t("common.loading")}</p>
  {:else if error && !guide}
    <p class="error" role="alert">{error}</p>
  {:else if !guide}
    <p class="muted">{t("guide.noBuild")}</p>
  {:else}
    <p class="position">{source}</p>
    <form class="level" onsubmit={submitLevel}>
      <label for="guide-level">{t("guide.myLevel")}</label>
      <NumberField id="guide-level" min={1} max={100} size={3} bind:value={levelValue} placeholder="—" />
      <IconAction icon="check" tone="ok" type="submit" label={t("guide.set")} />
      {#if guide.typed_level !== null}
        <IconAction icon="undo" label={t("guide.follow")} onclick={() => setLevel(null)} />
      {/if}
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}



    {#if guide.steps.length}
      <p class="progress"><progress max={guide.steps.length} value={guide.position.done + done.size} aria-hidden="true"></progress>{t("guide.progress", { done: guide.position.done + done.size, total: guide.steps.length })}</p>
    {/if}

    {#if upcoming.length === 0}
      <p class="muted">{t("guide.nothingLeft", { count: guide.position.done })}</p>
    {:else}
      <ol class="steps">
        {#each shown as step (step.id)}
          {@const slot = slotOf(step)}
          <li class={step.kind.kind}>
            <label>
              <input type="checkbox" checked={done.has(step.id)} onchange={() => toggleDone(step.id)} />
              <span class="lvl" title={t("build.level", { level: step.level ?? "?" })}>{step.level ?? "·"}</span>
              {@render kindIcon(step.kind.kind)}
              <span class="text">{textOf(step.message, step.text)}</span>
            </label>
            {#if slot}
              <span class="links">
                <IconAction icon="upgrades" label={t("guide.findUpgrade")} onclick={() => navigate({ view: "upgrades", slot })} />
                {#if step.kind.kind === "gear" && !step.kind.target.unique_name}
                  <IconAction icon="craft" label={t("guide.craftIt")} onclick={() => navigate({ view: "craft", target: { kind: "slot", slot } })} />
                {/if}
              </span>
            {/if}
          </li>
        {/each}
      </ol>
      {#if upcoming.length > SHOWN}
        <button class="link" onclick={() => (showAll = !showAll)}
          >{showAll ? t("guide.showNext") : t("guide.showAll", { count: upcoming.length })}</button
        >
      {/if}
    {/if}

    {#if doneSteps.length > 0}
      <div class="done-bar">
        <button class="link" onclick={() => (showDone = !showDone)} aria-expanded={showDone}
          >{showDone ? t("guide.hideDone", { count: doneSteps.length }) : t("guide.showDone", { count: doneSteps.length })}</button
        >
        <button class="link" onclick={resetProgress}
          >{confirmReset ? t("guide.resetConfirm") : t("guide.reset")}</button
        >
        {#if confirmReset}
          <button class="link" onclick={() => (confirmReset = false)}>{t("guide.keep")}</button>
        {/if}
      </div>
      {#if showDone}
        <ol class="steps done-list">
          {#each doneSteps as step (step.id)}
            <li class={step.kind.kind}>
              <label>
                <input type="checkbox" checked onchange={() => toggleDone(step.id)} />
                <span class="lvl" title={t("build.level", { level: step.level ?? "?" })}>{step.level ?? "·"}</span>
                {@render kindIcon(step.kind.kind)}
                <span class="text">{textOf(step.message, step.text)}</span>
              </label>
            </li>
          {/each}
        </ol>
      {/if}
    {/if}

    {#if guide.gear.length > 0}
      <Section title={t("guide.gear.title", { level: gearLevel ?? "?" })}>
        {#snippet info()}<InfoTip label={t("common.moreInfo")}><p>{t("guide.gear.intro")}</p></InfoTip>{/snippet}
      </Section>
      <ul class="gear">
        {#each guide.gear as g (g.slots[0])}
          {@const slot = g.slots[0]}
          {@const price = prices[slot]}
          <li>
            <span class="gacts">
              <IconAction
                icon="price"
                disabled={price?.state === "busy"}
                label={price?.state === "busy" ? t("trade.searching") : price ? t("guide.gear.priceAgain") : t("guide.gear.price")}
                onclick={() => priceGear(slot)}
              />
              <IconAction icon="upgrades" label={t("guide.findUpgrade")} onclick={() => navigate({ view: "upgrades", slot })} />
              {#if !g.goal.unique_name}
                <IconAction icon="craft" label={t("guide.craftIt")} onclick={() => navigate({ view: "craft", target: { kind: "slot", slot } })} />
              {/if}
            </span>
            <span class="slot">{g.slots.map(slotName).join(" / ")}</span>
            {#if g.goal_wearable}
              <span class="now">{t("guide.gear.wearable", { level: g.goal_level ?? "?" })}</span>
            {/if}
            <span class="now">{t("guide.gear.now", { text: textOf(g.now_message, g.now_text) })}</span>
            <span class="frac"
              ><progress max="100" value={Math.round(g.fraction * 100)} aria-hidden="true"></progress>{t("guide.gear.fraction", { percent: Math.round(g.fraction * 100) })}</span
            >
            <span class="actions">
              {#if price?.state === "priced"}
                <span class="price"
                  >{t("guide.gear.about", { price: money(price.quote.value, price.quote.unit) })}{price.quote.volume
                    ? ` (${t("cost.listings", { count: price.quote.volume })})`
                    : ""}</span
                >
              {:else if price?.state === "error"}
                <span class="error">{price.message}</span>
              {/if}
            </span>
            <span class="goal"
              >{t("guide.gear.goal", { name: g.goal.unique_name ? t("guide.gear.unique", { name: g.goal.unique_name }) : g.goal.name })}{g.goal_level
                ? `, ${t("build.level", { level: g.goal_level })}`
                : ""}{g.goal_budget !== null ? ` · ${t("guide.gear.budget", { price: money(g.goal_budget, g.goal_unit) })}` : ""}</span
            >
          </li>
        {/each}
      </ul>
    {/if}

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
  .level :global(input.num) {
    width: 3.5em;
    padding: 1px 4px;
    font: inherit;
    color: var(--text);
    background: var(--surface-sunken);
    border: 1px solid var(--ui-border);
    border-radius: var(--radius-sm);
  }
  .steps {
    margin: 6px 0;
    padding: 0;
    list-style: none;
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: var(--ui-gap);
    margin: 0 0 var(--ui-stack);
    padding: var(--ui-pad-y) var(--ui-pad-x);
    font-size: var(--ui-title-fs);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
  }
  .steps label {
    display: flex;
    flex: 1;
    min-width: 0;
    gap: 6px;
    align-items: center;
    cursor: pointer;
  }
  .lvl {
    flex: none;
    min-width: 2.2em;
    padding: 0 6px;
    border: 1px solid var(--line-strong);
    border-radius: var(--ui-radius-tag);
    font-size: var(--fs-xs);
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
    text-align: center;
  }
  .kind {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--text-2);
    background: transparent;
    border: 0;
  }
  .kind.gem {
    color: var(--info);
  }
  .kind.ascendancy {
    color: var(--accent);
  }
  .kind.gear {
    color: var(--r-rare);
  }
  .h2row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .h2row h2 {
    flex: 1;
    min-width: 0;
  }
  .progress {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .progress progress,
  .frac progress {
    flex: 1;
    min-width: 60px;
    max-width: 160px;
    height: 8px;
    accent-color: var(--primary);
  }
  .frac {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--fs-xs);
    color: var(--text-muted);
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
  .save-build {
    margin: 0 2px;
    padding: 0 6px;
    font-size: var(--fs-xs);
  }
  code {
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
    margin: 0 0 var(--ui-stack);
    padding: var(--ui-pad-y) var(--ui-pad-x);
    font-size: var(--ui-title-fs);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
  }
  .gacts {
    float: right;
    display: flex;
    gap: 2px;
    align-self: flex-end;
    margin-bottom: -24px;
  }
  .gear .slot {
    color: var(--accent);
  }
  .gear .goal,
  .gear .now {
    color: var(--ui-detail);
    font-size: var(--ui-detail-fs);
  }
  .gear .actions {
    display: flex;
    gap: 8px;
    align-items: baseline;
    font-size: var(--fs-xs);
  }
  .links {
    flex: none;
    display: flex;
    gap: 2px;
  }
</style>
