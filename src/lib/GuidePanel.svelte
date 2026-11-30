<script lang="ts">
  // The build guide (crates/guide, src-tauri/src/guide.rs): the next passives, gems and
  // gear of the imported build at the character's level. The level is the one the player
  // types here, else the game log's (only with "Read game log" on; local), else the
  // build's. Gear steps link to upgrades and crafting; navigating never searches trade nor
  // reads the clipboard. "Done" marks stay on this machine (localStorage).
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { GuidePosition, GuideStep } from "./domain";
  import { navigate } from "./nav.svelte";

  /** `guide::GuideView` (src-tauri/src/guide.rs). */
  interface GuideView {
    steps: GuideStep[];
    position: GuidePosition;
    level_source: "typed" | "log" | "build" | "none";
    typed_level: number | null;
    tree: { loaded: boolean; game_version: string | null; note: string | null };
  }

  const SHOWN = 5;

  let guide = $state<GuideView | null>(null);
  let loaded = $state(false);
  let error = $state<string | null>(null);
  let levelText = $state("");
  let showAll = $state(false);
  let done = $state<Set<string>>(new Set());

  /** Small stable hash of the step ids, so marks belong to one build. */
  function buildKey(steps: GuideStep[]): string {
    let h = 5381;
    for (const s of steps) for (const c of s.id + "|") h = ((h * 33) ^ c.charCodeAt(0)) >>> 0;
    return `exiled.guide.done.${h.toString(36)}`;
  }

  function loadDone(steps: GuideStep[]) {
    try {
      const raw = localStorage.getItem(buildKey(steps));
      done = new Set(raw ? (JSON.parse(raw) as string[]) : []);
    } catch {
      done = new Set();
    }
  }

  function toggleDone(id: string) {
    if (!guide) return;
    const next = new Set(done);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    done = next;
    try {
      localStorage.setItem(buildKey(guide.steps), JSON.stringify([...next]));
    } catch (e) {
      console.warn("could not save the guide marks", e);
    }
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
    refresh();
    const unlisten = listen<GuidePosition>("guide-position", (e) => {
      if (guide) guide = { ...guide, position: e.payload };
    });
    return () => {
      unlisten.then((f) => f());
    };
  });

  async function setLevel(level: number | null) {
    error = null;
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
  h2 {
    margin: 0 0 6px;
    font-size: var(--fs-md);
    color: var(--accent);
  }
  .position {
    margin: 2px 0;
    font-size: var(--fs-sm);
  }
  .muted {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .error {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--danger);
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
  .links {
    display: flex;
    gap: 8px;
    margin-left: calc(2em + 24px);
  }
  button {
    padding: 2px 8px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text);
    background: var(--surface-active);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  button.link {
    padding: 0;
    font-size: var(--fs-xs);
    color: var(--accent);
    background: none;
    border: none;
    text-decoration: underline;
  }
  button:focus-visible,
  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 0;
  }
</style>
