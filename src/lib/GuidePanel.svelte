<script lang="ts" module>
  /** A "Recomeçar o guia" still in its "Desfazer" window: the character, the build's key and
   * the marks it cleared (not ticked again since). They stay saved until `commit`, hidden.
   * Module-level, so a remount (Campanha/Níveis, a character switch and back) keeps them hidden. */
  let pendingReset: { character: string; key: string; cleared: Set<string> } | null = null;
</script>

<script lang="ts">
  import { textOf } from "./i18n/text";
  import { formatNumber, t, type MessageKey } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import { reasonText } from "./i18n/errors";
  // Guia › Níveis da build (change overlay-ia-personagem-hub, chunk C). The build guide (crates/guide, src-tauri/src/guide.rs): the next passives, gems and
  // gear of the imported build at the character's level. The level is the one the player
  // types here, else the game log's (only with "Read game log" on; local), else the
  // build's. Gear steps link to upgrades and crafting; navigating never searches trade nor
  // reads the clipboard. "Done" marks stay on this machine, per character and build, in the
  // app's config folder (`get_build_guide_marks`, R-GUI-003; the WebView's localStorage held
  // them by build only before 1.0.2 and is moved once to the character that opens it); a mark can be
  // undone from the "Done" list, and "Recomeçar o guia" clears them all after the "Desfazer"
  // toast closes (`offerUndo` with `commit`).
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
  import IconAction from "./ui/IconAction.svelte";
  import { slotIcon } from "./character/slots";
  import Hint from "./Hint.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { LucideName } from "./ui/lucide";
  import NumberField from "./ui/NumberField.svelte";
  import { offerUndo } from "./undo.svelte";
  import { gearPriceOf, type PricedOrNone } from "./guide/gearPrice";
  import { gear } from "./gear.svelte";
  import { characterKey, stillThere } from "./guide/undoBinding";

  /** A step to show (route `{ view: "guide", stepId }`): scrolled into view once loaded. */
  let { stepId }: { stepId?: string } = $props();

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
  type GearPrice = { state: "busy" } | PricedOrNone | { state: "error"; message: string };

  const SHOWN = 5;

  let guide = $state<GuideView | null>(null);
  let loaded = $state(false);
  let error = $state<string | null>(null);
  let levelValue = $state<number | null>(null);
  let showAll = $state(false);
  let showDone = $state(false);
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

  /** The pre-1.0.2 marks of a build, kept in the WebView by build only. */
  function readMarks(key: string): Set<string> {
    try {
      const raw = localStorage.getItem(key);
      return new Set(raw ? (JSON.parse(raw) as string[]) : []);
    } catch {
      return new Set();
    }
  }

  /** The character the marks on screen belong to (from `get_build_guide_marks`). */
  let marksOwner: string | null = null;

  type Marks = { character: string; marks: string[] };

  async function storedMarks(key: string, character?: string): Promise<Marks | null> {
    return invoke<Marks | null>("get_build_guide_marks", { build: key, character: character ?? null });
  }

  async function writeMarks(character: string, key: string, marks: Set<string>, adopt = false): Promise<Set<string>> {
    return new Set(await invoke<string[]>("set_build_guide_marks", { character, build: key, marks: [...marks], adopt }));
  }

  /** The active character's marks on this build; the WebView's pre-1.0.2 marks of the build
   * move to it once (added, never removing one), then leave the WebView. */
  async function loadDone(steps: GuideStep[]) {
    const key = buildKey(steps);
    try {
      const stored = await storedMarks(key);
      if (!stored) {
        marksOwner = null;
        done = new Set();
        return;
      }
      let marks = new Set(stored.marks);
      const legacy = readMarks(key);
      if (legacy.size > 0) {
        marks = await writeMarks(stored.character, key, legacy, true);
        try {
          localStorage.removeItem(key);
        } catch {
          // Storage off: the next open adopts the same marks again (a union, harmless).
        }
      }
      if (guide && buildKey(guide.steps) !== key) return;
      if (pendingReset?.key === key && pendingReset.character === stored.character) for (const id of pendingReset.cleared) marks.delete(id);
      marksOwner = stored.character;
      done = marks;
    } catch (e) {
      console.warn("could not read the guide marks", e);
    }
  }

  function saveDone(next: Set<string>) {
    if (!guide || !marksOwner) return;
    done = next;
    writeMarks(marksOwner, buildKey(guide.steps), next).catch((e) => console.warn("could not save the guide marks", e));
  }

  /** Marks a step done, or undoes the mark: both ways, saved right away. */
  function toggleDone(id: string) {
    pendingReset?.cleared.delete(id);
    const next = new Set(done);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    saveDone(next);
  }

  /**
   * "Recomeçar o guia": the marks leave the screen at once and this machine when the "Desfazer"
   * toast closes (`commit`); until then they stay stored, hidden (`pendingReset`), so a reload
   * (level change, remount) keeps them hidden and "Desfazer" brings them all back, saved, for
   * the build they belong to whoever is active; if that profile is gone, "Desfazer" does nothing.
   */
  function resetProgress() {
    if (!guide || !marksOwner) return;
    const key = buildKey(guide.steps);
    const character = marksOwner;
    const reset = { character, key, cleared: new Set(done) };
    // The marks are this character's build's (the key); "Desfazer" restores them for that
    // character even after a switch, and does nothing once the profile is gone.
    const owner = characterKey(gear.info);
    pendingReset = reset;
    showDone = false;
    done = new Set();
    const finish = async (apply: (stored: Set<string>) => Set<string>) => {
      if (pendingReset !== reset) return;
      pendingReset = null;
      try {
        // The marks of the character the reset was for, whoever is active now.
        const stored = await storedMarks(key, character);
        const marks = await writeMarks(character, key, apply(new Set(stored?.marks ?? [])));
        if (guide && buildKey(guide.steps) === key && marksOwner === character) done = marks;
      } catch (e) {
        console.warn("could not save the guide marks", e);
      }
    };
    const clear = (stored: Set<string>) => {
      for (const id of reset.cleared) stored.delete(id);
      return stored;
    };
    offerUndo(
      t("guide.restarted"),
      () => {
        // The profile is gone: "Desfazer" does nothing and the reset stands (as if it closed).
        if (owner !== null && !stillThere(owner, gear.info)) finish(clear);
        else finish((stored) => new Set([...stored, ...reset.cleared]));
      },
      {
        icon: "undo-2",
        commit: () => finish(clear),
      },
    );
  }

  // Another character became active with the same build on screen: its own marks.
  $effect(() => {
    const who = characterKey(gear.info);
    if (guide && who !== null && who !== marksOwner) void loadDone(guide.steps);
  });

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
      const answer = await invoke<Quote | null>("price_guide_gear", { slot, level });
      if (generation !== priceGeneration) return;
      prices = { ...prices, [slot]: gearPriceOf(answer) };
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

  const ICON: Record<string, LucideName> = {
    passives: "sparkles",
    ascendancy: "crown",
    gem: "gem",
    gear: "shirt",
    note: "file-text",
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

  // A step named by the route: show the whole list and scroll to it once.
  let scrolledTo: string | undefined;
  $effect(() => {
    if (!guide || !stepId || scrolledTo === stepId) return;
    if (!upcoming.some((s) => s.id === stepId)) return;
    scrolledTo = stepId;
    if (!shown.some((s) => s.id === stepId)) showAll = true;
    queueMicrotask(() => document.getElementById(`step-${stepId}`)?.scrollIntoView({ block: "center" }));
  });
</script>

{#snippet kindIcon(kind: string)}
  <span class="kind {kind}" title={t(KIND_WORD[kind] ?? "guide.kind.note")}>
    <LucideIcon name={ICON[kind] ?? ICON.note} size={22} label={t(KIND_WORD[kind] ?? "guide.kind.note")} />
  </span>
{/snippet}

{#snippet stepRow(step: GuideStep, isDone: boolean)}
  {@const slot = isDone ? null : slotOf(step)}
  <li class={step.kind.kind} class:done={isDone} class:hot={step.id === stepId} id="step-{step.id}">
    <label>
      <input class="box" type="checkbox" checked={isDone} onchange={() => toggleDone(step.id)} />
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
{/snippet}

<section class="guide" aria-labelledby="guide-title">
  <h2 id="guide-title" class="sr">{t("guide.title")}</h2>
  {#if !loaded}
    <p class="muted">{t("common.loading")}</p>
  {:else if error && !guide}
    <p class="error" role="alert">{error}</p>
  {:else if !guide}
    <div class="empty">
      <LucideIcon name="trending-up" size={32} />
      <p>{t("guide.noBuild")}</p>
    </div>
  {:else}
    <form class="level" onsubmit={submitLevel}>
      <label for="guide-level">{t("guide.myLevel")}</label>
      <NumberField id="guide-level" min={1} max={100} size={3} bind:value={levelValue} placeholder="—" />
      <IconAction icon="check" tone="ok" type="submit" label={t("guide.set")} />
      {#if guide.typed_level !== null}
        <IconAction icon="undo" label={t("guide.follow")} onclick={() => setLevel(null)} />
      {/if}
    </form>
    <p class="position">{source}</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if guide.steps.length}
      {@const doneNow = guide.position.done + done.size}
      <div class="progress">
        <span class="x-num">{doneNow}<span class="of">/{guide.steps.length}</span></span>
        <progress max={guide.steps.length} value={doneNow} aria-label={t("guide.progress", { done: doneNow, total: guide.steps.length })}></progress>
      </div>
    {/if}

    {#if upcoming.length === 0}
      <p class="muted">{t("guide.nothingLeft", { count: guide.position.done })}</p>
    {:else}
      <ol class="steps">
        {#each shown as step (step.id)}{@render stepRow(step, false)}{/each}
      </ol>
      {#if upcoming.length > SHOWN}
        <button class="more" onclick={() => (showAll = !showAll)}>
          <LucideIcon name={showAll ? "chevron-down" : "chevron-right"} size={18} />{showAll ? t("guide.showNext") : t("guide.showAll", { count: upcoming.length })}
        </button>
      {/if}
    {/if}

    {#if doneSteps.length > 0}
      <div class="done-bar">
        <button class="more" onclick={() => (showDone = !showDone)} aria-expanded={showDone}>
          <LucideIcon name={showDone ? "chevron-down" : "chevron-right"} size={18} />{showDone ? t("guide.hideDone", { count: doneSteps.length }) : t("guide.showDone", { count: doneSteps.length })}
        </button>
        <button class="x-chip tap" onclick={resetProgress}><LucideIcon name="undo-2" size={18} />{t("guide.restart")}</button>
      </div>
      {#if showDone}
        <ol class="steps done-list">
          {#each doneSteps as step (step.id)}{@render stepRow(step, true)}{/each}
        </ol>
      {/if}
    {/if}

    <div class="planner">
      <button class="x-chip tap" onclick={saveBuildFile} disabled={saving || !guide.tree.loaded}>
        <LucideIcon name="arrow-down-to-line" size={18} />{saving ? t("guide.saving") : t("guide.save")}
      </button>
      <span class="x-sec">{guide.tree.loaded ? t("guide.saveShort") : t("guide.tip.needsTree")}</span>
    </div>
    {#if saveNote}<p class="note" class:error={saveError} role="status">{saveNote}</p>{/if}

    {#if guide.gear.length > 0}
      <h3 class="x-cap gear-title">{t("guide.gear.title", { level: gearLevel ?? "?" })}</h3>
      <!-- One card per slot (C-guia-niveis): slot icon, the goal at 16 px, the progress bar, and
           the actions as labelled chips. -->
      <ul class="gear">
        {#each guide.gear as g (g.slots[0])}
          {@const slot = g.slots[0]}
          {@const price = prices[slot]}
          <li class="x-card">
            <div class="x-row">
              <span class="gbox" aria-hidden="true"><LucideIcon name={slotIcon(slot)} size={26} stroke={1.6} /></span>
              <div class="gwhat">
                <span class="slot">{g.slots.map(slotName).join(" / ")}</span>
                <span class="goal"
                  >{t("guide.gear.goal", { name: g.goal.unique_name ? t("guide.gear.unique", { name: g.goal.unique_name }) : g.goal.name })}{g.goal_level
                    ? `, ${t("build.level", { level: g.goal_level })}`
                    : ""}{g.goal_budget !== null ? ` · ${t("guide.gear.budget", { price: money(g.goal_budget, g.goal_unit) })}` : ""}</span
                >
              </div>
            </div>
            {#if g.goal_wearable}
              <span class="x-badge good wear"><LucideIcon name="check" size={16} />{t("guide.gear.wearable", { level: g.goal_level ?? "?" })}</span>
            {/if}
            <span class="frac"
              ><progress max="100" value={Math.round(g.fraction * 100)} aria-hidden="true"></progress><b>{Math.round(g.fraction * 100)}%</b></span
            >
            <span class="now">{t("guide.gear.now", { text: textOf(g.now_message, g.now_text) })} <Hint tip={t("guide.gear.fraction", { percent: Math.round(g.fraction * 100) })} /></span>
            {#if price?.state === "priced"}
              <span class="x-badge gold price"
                ><LucideIcon name="coins" size={16} />{t("guide.gear.about", { price: money(price.quote.value, price.quote.unit) })}{price.quote.volume
                  ? ` (${t("cost.listings", { count: price.quote.volume })})`
                  : ""}</span
              >
            {:else if price?.state === "none"}
              <span class="x-sec">{t("guide.gear.noPrice")}</span>
            {:else if price?.state === "error"}
              <span class="error">{price.message}</span>
            {/if}
            <span class="gacts">
              <button type="button" class="x-chip" disabled={price?.state === "busy"} title={price?.state === "busy" ? t("trade.searching") : price ? t("guide.gear.priceAgain") : t("guide.gear.price")} onclick={() => priceGear(slot)}
                ><LucideIcon name={price ? "refresh-cw" : "coins"} size={18} />{price?.state === "busy" ? t("trade.searching") : price ? t("guide.gear.priceAgain") : t("guide.gear.price")}</button
              >
              <button type="button" class="x-chip" title={t("guide.findUpgrade")} onclick={() => navigate({ view: "upgrades", slot })}><LucideIcon name="trending-up" size={18} />{t("guide.findUpgrade.short")}</button>
              {#if !g.goal.unique_name}
                <button type="button" class="x-chip" title={t("guide.craftIt")} onclick={() => navigate({ view: "craft", target: { kind: "slot", slot } })}><LucideIcon name="hammer" size={18} />{t("guide.craftIt")}</button>
              {/if}
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  .guide {
    margin-bottom: var(--gap-2);
    font-size: var(--fs-body);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--gap-3);
    padding: var(--gap-5) 0;
    color: var(--text-muted);
    text-align: center;
  }
  .empty p {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .muted,
  .note,
  .error {
    font-size: var(--fs-body);
  }
  .position {
    margin: 0 0 var(--gap-3);
    color: var(--text-2);
  }
  .level {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-1);
    font-size: var(--fs-body);
  }
  .level :global(input.num) {
    width: 4em;
    min-height: var(--tap);
    padding: 0 var(--gap-2);
    font: inherit;
    font-size: var(--fs-heading);
    text-align: center;
    color: var(--text);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    margin: 0 0 var(--gap-3);
  }
  .progress .x-num {
    font-size: var(--fs-num-sm);
  }
  .of {
    font-size: var(--fs-body);
    color: var(--text-muted);
  }
  .progress progress,
  .frac progress {
    flex: 1;
    min-width: 60px;
    height: 10px;
    accent-color: var(--primary);
  }
  .steps {
    margin: 0 0 var(--gap-2);
    padding: 0;
    list-style: none;
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    padding: var(--gap-1) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .steps li.hot {
    background: var(--gold-bg);
  }
  .steps label {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: var(--tap);
    gap: var(--gap-3);
    align-items: center;
    cursor: pointer;
  }
  .box {
    appearance: none;
    flex: none;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    margin: 0;
    background: var(--surface-sunken);
    border: 2px solid var(--line-strong);
    border-radius: 6px;
    cursor: pointer;
  }
  .box:checked {
    background: var(--btn-bg);
    border-color: var(--primary);
  }
  .box:checked::after {
    content: "";
    width: 9px;
    height: 16px;
    margin-top: -4px;
    border: solid var(--btn-ink);
    border-width: 0 3px 3px 0;
    transform: rotate(45deg);
  }
  .box:focus-visible {
    outline: 2px solid var(--primary-strong);
    outline-offset: 2px;
  }
  .lvl {
    flex: none;
    min-width: 2.4em;
    padding: 0 6px;
    border: 1px solid var(--line-strong);
    border-radius: calc(var(--badge-h) / 2);
    font-size: var(--fs-secondary);
    font-variant-numeric: tabular-nums;
    line-height: var(--badge-h);
    color: var(--text-2);
    text-align: center;
  }
  .kind {
    flex: none;
    display: inline-grid;
    color: var(--primary-strong);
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
  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  li.done .text {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .more {
    min-height: var(--tap);
    padding: 0;
    gap: var(--gap-2);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    color: var(--text-2);
    background: none;
    border: 0;
    box-shadow: none;
  }
  .tap {
    min-height: var(--tap);
  }
  .done-bar,
  .planner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2) var(--gap-3);
    margin: var(--gap-2) 0;
  }
  .planner {
    justify-content: flex-start;
  }
  .gear-title {
    margin: var(--gap-4) 0 var(--gap-2);
    padding: 0;
    background: none;
  }
  .gear {
    display: grid;
    gap: var(--gap-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .gear li {
    display: flex;
    flex-direction: column;
    gap: var(--gap-2);
  }
  .gbox {
    flex: none;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    color: var(--primary-strong);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  .gwhat {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .wear,
  .price {
    align-self: flex-start;
    max-width: 100%;
    white-space: normal;
  }
  .frac b {
    font-variant-numeric: tabular-nums;
    color: var(--primary-strong);
  }
  .gear .gacts {
    flex-wrap: wrap;
    gap: var(--gap-2);
  }
  .gear .gacts .x-chip {
    min-height: var(--tap);
  }
  .gacts,
  .links {
    flex: none;
    display: flex;
    gap: 2px;
  }
  .gear .slot {
    font-size: var(--fs-label);
    color: var(--primary-strong);
  }
  .gear .goal {
    color: var(--text-2);
  }
  .gear .now {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .frac {
    color: var(--text-2);
  }
  .frac {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
  .price {
    color: var(--primary-strong);
  }
</style>
