<script lang="ts">
  import NumberField from "./ui/NumberField.svelte";
  import Hint from "./Hint.svelte";
  import Chip from "./ui/Chip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Toggle from "./settings/Toggle.svelte";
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
  /** The rarities a non-unique search can widen to (a unique stays one). */
  const RARITIES = [
    { value: "normal", key: "trade.rarity.normal" },
    { value: "magic", key: "trade.rarity.magic" },
    { value: "nonunique", key: "trade.rarity.nonunique" },
  ] as const satisfies readonly { value: TradeRarity; key: string }[];

  let {
    initial,
    clickThrough,
    open: _open = true,
    onquote,
    onnolistings,
    onsearch,
  }: {
    /** The item's default search, from the hotkey price check (Reset goes back to it). */
    initial: TradeFilters;
    clickThrough: boolean;
    /** Kept for callers: the editor is always shown open now (the "Filtros" chip toggles it). */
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

<section class="edit" aria-labelledby="trade-edit-title">
  <h3 class="x-cap" id="trade-edit-title">{t("trade.edit")}</h3>

  {#if clickThrough}
    <p class="note"><Chip tone="info" icon="mouse-pointer-2">{t("common.clickThrough.short")}</Chip> <Hint name={t("common.moreInfo")}>{#if currentHotkeys.click_through}<Rich text={t("trade.clickThroughKey")}>{#snippet key()}<kbd>{currentHotkeys.click_through}</kbd>{/snippet}</Rich>{:else}{t("trade.clickThroughTray")}{/if}</Hint></p>
  {/if}

  <fieldset disabled={clickThrough || busy}>
    <legend class="sr-only">{t("trade.filters")}</legend>
    {#each filters.stats as stat, i (stat.id)}
      <div class="mod" class:off={!stat.enabled}>
        <div class="line">
          <label class="name" for="tfe-stat-{i}" title={fmtValue(stat.value)}>
            {label(stat)}
            {#if stat.id.startsWith("pseudo.")}<span class="x-badge tag">{t("trade.pseudo")}</span>{/if}
          </label>
          <Toggle id="tfe-stat-{i}" checked={stat.enabled} disabled={clickThrough || busy} onchange={(on) => (stat.enabled = on)} />
        </div>
        {#if stat.enabled && (stat.value !== null || stat.min !== null || stat.max !== null)}
          <div class="range">
            <label class="bound"
              ><span>{t("trade.min")}</span><NumberField
                min={-STAT_LIMIT}
                max={STAT_LIMIT}
                decimals={2}
                bind:value={stat.min}
                disabled={!stat.enabled}
                aria-label={t("trade.minimumOf", { name: label(stat) })}
                aria-invalid={stat.enabled && badBounds(stat)}
              /></label
            >
            <label class="bound"
              ><span>{t("trade.max")}</span><NumberField
                min={-STAT_LIMIT}
                max={STAT_LIMIT}
                decimals={2}
                bind:value={stat.max}
                disabled={!stat.enabled}
                placeholder={t("trade.any")}
                aria-label={t("trade.maximumOf", { name: label(stat) })}
                aria-invalid={stat.enabled && badBounds(stat)}
              /></label
            >
          </div>
        {/if}
      </div>
    {/each}

    {#each [{ key: "item_level", name: t("trade.itemLevel") }, { key: "quality", name: t("trade.quality") }] as const as { key, name }}
      <div class="mod" class:off={!filters[key].enabled}>
        <div class="line">
          <label class="name" for="tfe-{key}">{name}</label>
          <Toggle id="tfe-{key}" checked={filters[key].enabled} disabled={clickThrough || busy} onchange={(on) => (filters[key].enabled = on)} />
        </div>
        {#if filters[key].enabled}<div class="range">
          <label class="bound"
            ><span>{t("trade.min")}</span><NumberField
              min={0}
              max={100}
              bind:value={filters[key].min}
              disabled={!filters[key].enabled}
              aria-label={t("trade.minimumOf", { name })}
              aria-invalid={filters[key].enabled && badBounds(filters[key])}
            /></label
          >
          <label class="bound"
            ><span>{t("trade.max")}</span><NumberField
              min={0}
              max={100}
              bind:value={filters[key].max}
              disabled={!filters[key].enabled}
              placeholder={t("trade.any")}
              aria-label={t("trade.maximumOf", { name })}
              aria-invalid={filters[key].enabled && badBounds(filters[key])}
            /></label
          >
        </div>{/if}
      </div>
    {/each}

    <!-- Rarity: the default is magic for a magic item with its few mods; the player can
         widen it to any non-unique (rares with the same mods too). A unique stays one. -->
    <div class="mod">
      <div class="line"><span class="name" id="tfe-rarity">{t("trade.rarity")}</span>
        {#if filters.rarity === "unique"}<span class="x-badge gold">{t("trade.rarity.unique")}</span>{/if}
      </div>
      {#if filters.rarity !== "unique"}
        <div class="x-seg" role="group" aria-labelledby="tfe-rarity">
          {#each RARITIES as r (r.value)}
            <button type="button" aria-pressed={filters.rarity === r.value} onclick={() => (filters.rarity = r.value)}>{t(r.key)}</button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="mod" class:off={!filters.corrupted.enabled}>
      <div class="line">
        <label class="name" for="tfe-corrupted" id="tfe-corrupted-label">{t("trade.corrupted")}</label>
        <Toggle id="tfe-corrupted" checked={filters.corrupted.enabled} disabled={clickThrough || busy} onchange={(on) => (filters.corrupted.enabled = on)} />
      </div>
      {#if filters.corrupted.enabled}
        <div class="x-seg" role="group" aria-labelledby="tfe-corrupted-label">
          <button type="button" aria-pressed={!filters.corrupted.value} onclick={() => (filters.corrupted.value = false)}>{t("common.no")}</button>
          <button type="button" aria-pressed={filters.corrupted.value} onclick={() => (filters.corrupted.value = true)}>{t("common.yes")}</button>
        </div>
      {/if}
    </div>
  </fieldset>

  {#if waitLeft > 0}
    <p class="note" role="status">{t("trade.rateLimit", { seconds: waitLeft })}</p>
  {/if}
  {#if problem && !clickThrough}<p class="note warn"><LucideIcon name="triangle-alert" size={18} />{problem}</p>{/if}
  {#if error}<p class="note warn" role="alert"><LucideIcon name="triangle-alert" size={18} />{error}</p>{/if}

  <button class="x-btn" type="button" onclick={search} disabled={!canSearch}>
    <LucideIcon name="search" size={22} />
    {#if busy}{t("trade.searching")}{:else if waitLeft > 0}{t("trade.wait", { seconds: waitLeft })}{:else}{t("trade.searchAgain")}{/if}
  </button>
  <button class="x-chip reset" type="button" onclick={reset} disabled={clickThrough || busy}><LucideIcon name="undo-2" size={18} />{t("trade.reset")}</button>
</section>

<style>
  .edit {
    display: grid;
    gap: var(--gap-2);
    min-width: 0;
    margin: var(--gap-2) 0 0;
    font-size: var(--fs-body);
  }
  .edit h3 {
    margin: 0;
    padding: 0;
    font-weight: 400;
    background: none;
  }
  fieldset {
    display: grid;
    gap: 0;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: none;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  /* One filter: the name and its switch on a line, the bounds (or the choices) under it. */
  .mod {
    display: grid;
    gap: var(--gap-1);
    min-width: 0;
    padding: var(--gap-2) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: var(--tap);
  }
  .name {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-body);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .mod.off .name {
    color: var(--text-muted);
  }
  .tag {
    margin-left: var(--gap-1);
    min-height: 0;
    padding: 0 8px;
    font-size: var(--fs-secondary);
  }
  .range {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--gap-2);
  }
  .bound {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-width: 0;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .bound :global(input.num) {
    flex: 1;
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
    user-select: text;
  }
  .bound :global(input.num:disabled) {
    opacity: 0.45;
  }
  .mod .x-seg {
    margin: 0;
  }
  .mod .x-seg > button {
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
  }
  .note {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .note.warn {
    color: var(--amber);
  }
  .reset {
    justify-self: start;
    min-height: var(--tap);
  }
</style>
