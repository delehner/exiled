<script lang="ts">
  import { currentHotkeys } from "./hotkeys.svelte";
  // Edits the trade search of the current quote and searches again.
  //
  // Policy: a new trade search happens only when the player clicks "Search again" (never
  // on input, no debounce), one search + one fetch per click through the backend's rate
  // limiter. While rate-limited the button counts down and stays disabled. Editing needs
  // the overlay to take clicks, so it is disabled while click-through is on.
  import { invoke } from "@tauri-apps/api/core";
  import type { Quote, RangeFilter, SearchError, StatFilter, TradeFilters } from "./types";

  let {
    initial,
    clickThrough,
    open = false,
    onquote,
    onnolistings,
    onsearch,
  }: {
    /** The item's default search, from the hotkey price check (Reset goes back to it). */
    initial: TradeFilters;
    clickThrough: boolean;
    /** Start expanded (the check found no price, so editing is the next step). */
    open?: boolean;
    onquote: (quote: Quote) => void;
    /** "Search again" ran and found no listings; the edited filters stay as they are. */
    onnolistings: () => void;
    /** A "Search again" started: the previous outcome no longer applies. */
    onsearch: () => void;
  } = $props();

  /** A fresh, deep copy of the item's default search. */
  const fresh = (): TradeFilters => structuredClone($state.snapshot(initial));

  // The editor is remounted for every price check, so the initial filters are read once.
  let filters = $state<TradeFilters>(fresh());
  let busy = $state(false);
  let error = $state<string | null>(null);
  let waitUntil = $state(0);
  let now = $state(Date.now());

  const waitLeft = $derived(Math.max(0, Math.ceil((waitUntil - now) / 1000)));

  $effect(() => {
    if (waitUntil <= Date.now()) return;
    const timer = setInterval(() => {
      now = Date.now();
      if (now >= waitUntil) clearInterval(timer);
    }, 250);
    return () => clearInterval(timer);
  });

  const badBounds = (f: { min: number | null; max: number | null }) =>
    f.min !== null && f.max !== null && f.min > f.max;

  const problem = $derived.by(() => {
    const enabledRanges: RangeFilter[] = [filters.item_level, filters.quality].filter((r) => r.enabled);
    // Excluded stats are not sent, so their leftover bounds don't matter.
    const enabledStats = filters.stats.filter((s) => s.enabled);
    if (enabledStats.some(badBounds) || enabledRanges.some(badBounds)) return "A min is above its max.";
    if (filters.stats.length && filters.base_type === null && !enabledStats.length)
      return "Select at least one mod.";
    if (!enabledStats.length && filters.category === null && filters.base_type === null)
      return "Nothing to search on.";
    return null;
  });

  const canSearch = $derived(!clickThrough && !busy && waitLeft === 0 && problem === null);

  /** "+#% total to Cold Resistance" → "total to Cold Resistance" for pseudo stats. */
  function label(stat: StatFilter): string {
    return stat.id.startsWith("pseudo.") ? stat.label.replace(/^\+?#%?\s*/, "") : stat.label;
  }

  const fmtValue = (v: number | null) => (v === null ? "" : `item: ${Number.isInteger(v) ? v : v.toFixed(2)}`);

  function reset() {
    filters = fresh();
    error = null;
  }

  async function search() {
    if (!canSearch) return;
    busy = true;
    error = null;
    onsearch();
    try {
      onquote(await invoke<Quote>("search_again", { filters: $state.snapshot(filters) }));
    } catch (e: unknown) {
      const err = e as Partial<SearchError> | string;
      if (typeof err === "object" && err !== null && typeof err.message === "string") {
        if (err.no_listings) {
          onnolistings();
          return;
        }
        if (typeof err.wait_secs === "number" && err.wait_secs > 0) {
          now = Date.now();
          waitUntil = now + err.wait_secs * 1000;
        }
        error =
          err.message === "trade_disabled"
            ? "The trade site is off in the settings."
            : err.wait_secs
              ? null
              : err.message;
      } else {
        error = String(err);
      }
    } finally {
      busy = false;
    }
  }
</script>

<details class="edit" {open}>
  <summary>Edit search</summary>

  {#if clickThrough}
    <p class="note">Click-through is on: {#if currentHotkeys.click_through}press <kbd>{currentHotkeys.click_through}</kbd> (or open the overlay from the tray) to edit{:else}open the overlay from the tray to edit{/if}.</p>
  {/if}

  <fieldset disabled={clickThrough || busy}>
    <legend class="sr-only">Trade search filters</legend>
    {#if filters.stats.length}
      <div class="row head" aria-hidden="true">
        <span class="name">Mod</span><span class="num">min</span><span class="num">max</span>
      </div>
    {/if}
    {#each filters.stats as stat (stat.id)}
      <div class="row" class:off={!stat.enabled}>
        <label class="name" title={fmtValue(stat.value)}>
          <input type="checkbox" bind:checked={stat.enabled} />
          {label(stat)}
          {#if stat.id.startsWith("pseudo.")}<span class="tag">pseudo</span>{/if}
        </label>
        {#if stat.value !== null || stat.min !== null || stat.max !== null}
          <input
            class="num"
            type="number"
            step="any"
            bind:value={stat.min}
            disabled={!stat.enabled}
            aria-label={`${label(stat)} minimum`}
            aria-invalid={stat.enabled && badBounds(stat)}
          />
          <input
            class="num"
            type="number"
            step="any"
            bind:value={stat.max}
            disabled={!stat.enabled}
            placeholder="any"
            aria-label={`${label(stat)} maximum`}
            aria-invalid={stat.enabled && badBounds(stat)}
          />
        {:else}
          <span class="num"></span><span class="num"></span>
        {/if}
      </div>
    {/each}

    {#each [{ key: "item_level", name: "Item level" }, { key: "quality", name: "Quality" }] as const as { key, name }}
      <div class="row" class:off={!filters[key].enabled}>
        <label class="name">
          <input type="checkbox" bind:checked={filters[key].enabled} />
          {name}
        </label>
        <input
          class="num"
          type="number"
          step="1"
          bind:value={filters[key].min}
          disabled={!filters[key].enabled}
          aria-label={`${name} minimum`}
          aria-invalid={filters[key].enabled && badBounds(filters[key])}
        />
        <input
          class="num"
          type="number"
          step="1"
          bind:value={filters[key].max}
          disabled={!filters[key].enabled}
          placeholder="any"
          aria-label={`${name} maximum`}
          aria-invalid={filters[key].enabled && badBounds(filters[key])}
        />
      </div>
    {/each}

    <div class="row" class:off={!filters.corrupted.enabled}>
      <label class="name">
        <input type="checkbox" bind:checked={filters.corrupted.enabled} />
        Corrupted
      </label>
      <select
        class="wide"
        disabled={!filters.corrupted.enabled}
        aria-label="Corrupted"
        value={filters.corrupted.value ? "yes" : "no"}
        onchange={(e) => (filters.corrupted.value = e.currentTarget.value === "yes")}
      >
        <option value="no">No</option>
        <option value="yes">Yes</option>
      </select>
    </div>
  </fieldset>

  <div class="actions">
    <button class="primary" onclick={search} disabled={!canSearch}>
      {#if busy}Searching…{:else if waitLeft > 0}Wait {waitLeft}s{:else}Search again{/if}
    </button>
    <button onclick={reset} disabled={clickThrough || busy}>Reset</button>
  </div>

  {#if waitLeft > 0}
    <p class="note" role="status">Trade rate limit: you can search again in {waitLeft}s.</p>
  {/if}
  {#if problem && !clickThrough}<p class="note warn">{problem}</p>{/if}
  {#if error}<p class="note warn" role="alert">{error}</p>{/if}
</details>

<style>
  .edit {
    margin: 6px 0 0;
    font-size: var(--fs-sm);
  }
  .edit summary {
    cursor: pointer;
    color: var(--accent);
  }
  .edit summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  fieldset {
    border: none;
    margin: 6px 0 0;
    padding: 0;
    min-width: 0;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 2px 0;
  }
  .row.off .name {
    color: var(--text-faint);
  }
  .row.head {
    font-size: var(--fs-2xs);
    color: var(--text-faint);
  }
  .name {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .num {
    width: 56px;
    flex: none;
  }
  .wide {
    width: 116px;
    flex: none;
  }
  input.num,
  select {
    box-sizing: border-box;
    padding: 1px 4px;
    font: inherit;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    user-select: text;
  }
  input.num:disabled,
  select:disabled {
    opacity: 0.45;
  }
  input[aria-invalid="true"] {
    border-color: var(--danger);
  }
  input:focus-visible,
  select:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 0;
  }
  .tag {
    font-size: var(--fs-2xs);
    padding: 0 3px;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    background: var(--surface);
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 6px 0 0;
  }
  .actions button {
    padding: 2px 10px;
    font: inherit;
    color: var(--accent);
    background: var(--chip-bg);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  .actions button.primary {
    color: var(--on-accent);
    background: var(--accent);
  }
  .actions button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .actions button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .note {
    margin: 4px 0 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .note.warn {
    color: var(--warn);
  }
  kbd {
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    padding: 0 3px;
  }
</style>
