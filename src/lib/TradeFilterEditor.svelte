<script lang="ts">
  import NumberField from "./ui/NumberField.svelte";
  import Hint from "./Hint.svelte";
  import Chip from "./ui/Chip.svelte";
  import { formatNumber, t } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { reasonText } from "./i18n/errors";
  import { currentHotkeys } from "./hotkeys.svelte";
  import { changedFrom } from "./searchResult";

  // Edits the trade search of the current quote and searches again.
  //
  // Policy: a new trade search happens only when the player clicks "Search again" (never
  // on input, no debounce), one search + one fetch per click through the backend's rate
  // limiter. While rate-limited the button counts down and stays disabled. Editing needs
  // the overlay to take clicks, so it is disabled while click-through is on.
  import { invoke } from "@tauri-apps/api/core";
  import type { Quote, RangeFilter, SearchError, StatFilter, TradeFilters, TradeRarity } from "./types";

  /** The bounds of a stat filter (the backend refuses beyond 1e9: price-check spec). */
  const STAT_LIMIT = 1_000_000_000;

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
    /**
     * "Search again" found listings. `searched` are the filters it ran with (for "Listings"
     * to show the same search) and `changed` whether they differ from the item's default
     * search (only then is the price an "edited search").
     */
    onquote: (quote: Quote, searched: TradeFilters, changed: boolean, token: number) => void;
    /** "Search again" ran and found no listings; the edited filters stay as they are. */
    onnolistings: (searched: TradeFilters, changed: boolean, token: number) => void;
    /**
     * A "Search again" started: the previous outcome no longer applies. Returns a token
     * (the press it belongs to) handed back with the result, so the parent can drop a
     * result that arrives after another item was pressed.
     */
    onsearch: () => number;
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
    if (enabledStats.some(badBounds) || enabledRanges.some(badBounds)) return t("trade.problem.minAboveMax");
    if (filters.stats.length && filters.base_type === null && !enabledStats.length)
      return t("trade.problem.selectMod");
    if (!enabledStats.length && filters.category === null && filters.base_type === null)
      return t("trade.problem.nothing");
    return null;
  });

  const canSearch = $derived(!clickThrough && !busy && waitLeft === 0 && problem === null);

  /** "+#% total to Cold Resistance" → "total to Cold Resistance" for pseudo stats. */
  function label(stat: StatFilter): string {
    return stat.id.startsWith("pseudo.") ? stat.label.replace(/^\+?#%?\s*/, "") : stat.label;
  }

  const fmtValue = (v: number | null) =>
    v === null ? "" : t("trade.itemValue", { value: formatNumber(v, { maximumFractionDigits: 2 }) });

  function reset() {
    filters = fresh();
    error = null;
  }

  async function search() {
    if (!canSearch) return;
    busy = true;
    error = null;
    const token = onsearch();
    const searched = $state.snapshot(filters) as TradeFilters;
    const changed = changedFrom(searched, fresh());
    try {
      onquote(await invoke<Quote>("search_again", { filters: searched }), searched, changed, token);
    } catch (e: unknown) {
      const err = e as Partial<SearchError> | string;
      if (typeof err === "object" && err !== null && typeof err.message === "string") {
        if (err.no_listings) {
          onnolistings(searched, changed, token);
          return;
        }
        if (typeof err.wait_secs === "number" && err.wait_secs > 0) {
          now = Date.now();
          waitUntil = now + err.wait_secs * 1000;
        }
        error =
          err.message === "trade_disabled"
            ? t("trade.off")
            : err.wait_secs
              ? null
              : reasonText(err.message, err.code);
      } else {
        error = String(err);
      }
    } finally {
      busy = false;
    }
  }
</script>

<details class="edit" {open}>
  <summary>{t("trade.edit")}</summary>

  {#if clickThrough}
    <p class="note"><Chip tone="info" glyph="◌">{t("common.clickThrough.short")}</Chip> <Hint name={t("common.moreInfo")}>{#if currentHotkeys.click_through}<Rich text={t("trade.clickThroughKey")}>{#snippet key()}<kbd>{currentHotkeys.click_through}</kbd>{/snippet}</Rich>{:else}{t("trade.clickThroughTray")}{/if}</Hint></p>
  {/if}

  <fieldset disabled={clickThrough || busy}>
    <legend class="sr-only">{t("trade.filters")}</legend>
    {#if filters.stats.length}
      <div class="row head" aria-hidden="true">
        <span class="name">{t("trade.mod")}</span><span class="num">{t("trade.min")}</span><span class="num">{t("trade.max")}</span>
      </div>
    {/if}
    {#each filters.stats as stat (stat.id)}
      <div class="row" class:off={!stat.enabled}>
        <label class="name" title={fmtValue(stat.value)}>
          <input type="checkbox" bind:checked={stat.enabled} />
          {label(stat)}
          {#if stat.id.startsWith("pseudo.")}<span class="tag">{t("trade.pseudo")}</span>{/if}
        </label>
        {#if stat.value !== null || stat.min !== null || stat.max !== null}
          <NumberField
            min={-STAT_LIMIT}
            max={STAT_LIMIT}
            decimals={2}
            bind:value={stat.min}
            disabled={!stat.enabled}
            aria-label={t("trade.minimumOf", { name: label(stat) })}
            aria-invalid={stat.enabled && badBounds(stat)}
          />
          <NumberField
            min={-STAT_LIMIT}
            max={STAT_LIMIT}
            decimals={2}
            bind:value={stat.max}
            disabled={!stat.enabled}
            placeholder={t("trade.any")}
            aria-label={t("trade.maximumOf", { name: label(stat) })}
            aria-invalid={stat.enabled && badBounds(stat)}
          />
        {:else}
          <span class="num"></span><span class="num"></span>
        {/if}
      </div>
    {/each}

    {#each [{ key: "item_level", name: t("trade.itemLevel") }, { key: "quality", name: t("trade.quality") }] as const as { key, name }}
      <div class="row" class:off={!filters[key].enabled}>
        <label class="name">
          <input type="checkbox" bind:checked={filters[key].enabled} />
          {name}
        </label>
        <NumberField
          min={0}
          max={100}
          bind:value={filters[key].min}
          disabled={!filters[key].enabled}
          aria-label={t("trade.minimumOf", { name })}
          aria-invalid={filters[key].enabled && badBounds(filters[key])}
        />
        <NumberField
          min={0}
          max={100}
          bind:value={filters[key].max}
          disabled={!filters[key].enabled}
          placeholder={t("trade.any")}
          aria-label={t("trade.maximumOf", { name })}
          aria-invalid={filters[key].enabled && badBounds(filters[key])}
        />
      </div>
    {/each}

    <!-- Rarity: the default is magic for a magic item with its few mods; the player can
         widen it to any non-unique (rares with the same mods too). A unique stays one. -->
    <div class="row">
      <span class="name">{t("trade.rarity")}</span>
      <select
        class="wide"
        aria-label={t("trade.rarity")}
        disabled={filters.rarity === "unique"}
        value={filters.rarity}
        onchange={(e) => (filters.rarity = e.currentTarget.value as TradeRarity)}
      >
        {#if filters.rarity === "unique"}
          <option value="unique">{t("trade.rarity.unique")}</option>
        {:else}
          <option value="normal">{t("trade.rarity.normal")}</option>
          <option value="magic">{t("trade.rarity.magic")}</option>
          <option value="nonunique">{t("trade.rarity.nonunique")}</option>
        {/if}
      </select>
    </div>

    <div class="row" class:off={!filters.corrupted.enabled}>
      <label class="name">
        <input type="checkbox" bind:checked={filters.corrupted.enabled} />
        {t("trade.corrupted")}
      </label>
      <select
        class="wide"
        disabled={!filters.corrupted.enabled}
        aria-label={t("trade.corrupted")}
        value={filters.corrupted.value ? "yes" : "no"}
        onchange={(e) => (filters.corrupted.value = e.currentTarget.value === "yes")}
      >
        <option value="no">{t("common.no")}</option>
        <option value="yes">{t("common.yes")}</option>
      </select>
    </div>
  </fieldset>

  <div class="actions">
    <button class="primary" onclick={search} disabled={!canSearch}>
      {#if busy}{t("trade.searching")}{:else if waitLeft > 0}{t("trade.wait", { seconds: waitLeft })}{:else}{t("trade.searchAgain")}{/if}
    </button>
    <button onclick={reset} disabled={clickThrough || busy}>{t("trade.reset")}</button>
  </div>

  {#if waitLeft > 0}
    <p class="note" role="status">{t("trade.rateLimit", { seconds: waitLeft })}</p>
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
  fieldset :global(input.num),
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
  fieldset :global(input.num:disabled),
  select:disabled {
    opacity: 0.45;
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
  .note.warn {
    color: var(--warn);
  }
</style>
