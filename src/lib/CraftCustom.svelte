<script lang="ts">
  import NumberField from "./ui/NumberField.svelte";
  import Hint from "./Hint.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import { textOf, type RustText } from "./i18n/text";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import { custom, customTarget, statOf, type CustomStat } from "./craftCustomStore.svelte";
  import type { CraftCatalog, CustomIssue, ItemEffect, PoolMod } from "./domain";
  import CraftEffects from "./CraftEffects.svelte";
  import { addEffect } from "./craftEffects";
  // The custom item builder: pick a base type and item level, add mods from the pool that base
  // and level allow (a tier for each, optionally one fractured or desecrated), and plan. The
  // data (bases, pool, the checks on the target) comes from the crafting data in the backend;
  // nothing here reads the game or goes online.
  let { onplan, clickThrough = false }: { onplan: () => void; clickThrough?: boolean } = $props();

  let catalog = $state<CraftCatalog | null>(null);
  let loadError = $state<string | null>(null);
  let baseQuery = $state("");
  let pool = $state<PoolMod[]>([]);
  let poolError = $state<string | null>(null);
  let modQuery = $state("");
  let issues = $state<CustomIssue[]>([]);
  /** The checks of the backend are on their way, or failed: Plan waits. */
  let pending = $state(false);
  let checkFailed = $state(false);
  let modSearch = $state<HTMLInputElement | null>(null);
  let statList = $state<HTMLElement | null>(null);

  /** An error of the backend commands, in the overlay's language when it has a code. */
  const errorText = (e: unknown) => {
    const x = e as { message?: string; message_text?: RustText } | null;
    return x && typeof x === "object" && x.message ? textOf(x.message_text, x.message) : String(e);
  };

  const SHOWN = 8;

  onMount(() => {
    invoke<CraftCatalog>("craft_catalog")
      .then((c) => (catalog = c))
      .catch((e) => (loadError = errorText(e)));
  });

  const bases = $derived(
    (catalog?.bases ?? []).filter(
      (b) => (!custom.itemClass || b.class === custom.itemClass) && b.name.toLowerCase().includes(baseQuery.trim().toLowerCase()),
    ),
  );

  const level = $derived(Math.min(100, Math.max(1, Math.round(custom.level || 1))));

  // The pool of the base at the item level.
  $effect(() => {
    const base = custom.base;
    const lvl = level;
    void custom.effects.length;
    if (!base) {
      pool = [];
      return;
    }
    let stale = false;
    invoke<PoolMod[]>("craft_mod_pool", { base, itemLevel: lvl, effects: $state.snapshot(custom.effects) })
      .then((p) => {
        if (stale) return;
        pool = p;
        poolError = null;
        // The item level moved the tiers: refresh them on the mods already chosen.
        for (const s of custom.stats) {
          const m = p.find((x) => x.group === s.group);
          if (m) {
            s.tiers = m.tiers;
            s.bestTier = m.best_tier;
          }
        }
      })
      .catch((e) => {
        if (!stale) {
          pool = [];
          poolError = errorText(e);
        }
      });
    return () => (stale = true);
  });

  const added = $derived(new Set(custom.stats.map((s) => s.group)));
  const matches = $derived(
    pool.filter((m) => !added.has(m.group) && m.template.toLowerCase().includes(modQuery.trim().toLowerCase())),
  );

  // The checks on the target, asked of the backend each time it changes.
  $effect(() => {
    const target = customTarget();
    if (!target.base_type || !target.stats.length) {
      issues = [];
      pending = false;
      checkFailed = false;
      return;
    }
    let stale = false;
    pending = true;
    invoke<CustomIssue[]>("craft_validate_custom", { target })
      .then((i) => {
        if (stale) return;
        issues = i;
        checkFailed = false;
        pending = false;
      })
      .catch((e) => {
        if (stale) return;
        console.warn("could not check the custom item", e);
        issues = [];
        checkFailed = true;
        pending = false;
      });
    return () => (stale = true);
  });

  let family = $state("");
  const addRune = (e: ItemEffect) => {
    custom.effects = addEffect(custom.effects, e);
  };
  const removeRune = (i: number) => {
    custom.effects = custom.effects.filter((_, j) => j !== i);
  };

  function pickBase(name: string, itemClass: string) {
    if (custom.base !== name) custom.stats = [];
    custom.base = name;
    custom.itemClass = itemClass;
    modQuery = "";
  }

  /** Adding or removing moves focus on, so the keyboard keeps its place. */
  async function add(m: PoolMod) {
    custom.stats = [...custom.stats, statOf(m)];
    await tick();
    modSearch?.focus();
  }
  async function remove(s: CustomStat) {
    const i = custom.stats.indexOf(s);
    custom.stats = custom.stats.filter((x) => x !== s);
    await tick();
    const rows = statList?.querySelectorAll<HTMLButtonElement>("button[data-remove]");
    (rows?.[Math.min(i, (rows?.length ?? 1) - 1)] ?? modSearch)?.focus();
  }

  /** Marks one mod as fractured or desecrated; a second mark moves it. */
  function setOrigin(s: CustomStat, origin: CustomStat["origin"]) {
    if (origin === "fractured") for (const o of custom.stats) if (o.origin === "fractured") o.origin = "rolled";
    s.origin = origin;
  }

  const counts = $derived({
    prefixes: custom.stats.filter((s) => s.affix === "prefix").length,
    suffixes: custom.stats.filter((s) => s.affix === "suffix").length,
  });

  const AFFIX: Record<string, MessageKey> = { prefix: "craft.custom.affix.prefix", suffix: "craft.custom.affix.suffix" };
  const ORIGIN: Record<string, MessageKey> = {
    fractured: "craft.custom.origin.fractured",
    desecrated: "craft.custom.origin.desecrated",
  };

  function message(i: CustomIssue): string {
    switch (i.code) {
      case "unknown_base":
        return t("craft.custom.issue.unknownBase");
      case "item_level":
        return t("craft.custom.issue.itemLevel", { min: i.min, max: i.max });
      case "no_stats":
        return t("craft.custom.issue.noStats");
      case "too_many":
        return t("craft.custom.issue.tooMany", { affix: t(AFFIX[i.affix]), max: i.max, have: i.have });
      case "same_group":
        return t("craft.custom.issue.sameGroup", { a: i.a, b: i.b });
      case "not_in_pool":
        return t("craft.custom.issue.notInPool", { template: i.template });
      case "tier_unreachable":
        return t("craft.custom.issue.tierUnreachable", { template: i.template, best: i.best });
      case "too_many_stats":
        return t("craft.custom.issue.tooManyStats", { max: i.max });
      case "too_long":
        return t("craft.custom.issue.tooLong", { max: i.max });
      case "group_count":
        return t("craft.custom.issue.groupCount", { count: i.count, max: i.max });
      case "groups_shortage":
        return t("craft.custom.issue.groupsShortage", { slots: i.slots, mods: i.mods });
      case "group_too_few":
        return t("craft.custom.issue.groupTooFew", { count: i.count, available: i.available });
      case "too_many_origin":
        return t("craft.custom.issue.tooManyOrigin", { origin: t(ORIGIN[i.origin]), max: i.max });
    }
  }

  const levelValid = $derived(Number.isInteger(custom.level) && custom.level >= 1 && custom.level <= 100);
  const ready = $derived(!!custom.base && custom.stats.length > 0 && issues.length === 0 && levelValid && !pending && !checkFailed);
</script>

<section class="custom" aria-label={t("craft.custom.title")}>
  {#if loadError}
    <p class="error">{t("craft.custom.dataError", { reason: loadError })}</p>
  {:else if !catalog}
    <p class="x-sec">{t("craft.custom.loading")}</p>
  {:else}
    <div class="pair">
      <label class="field">
        <span class="lbl">{t("craft.custom.class")}</span>
        <select bind:value={custom.itemClass}>
          <option value="">{t("craft.custom.classAny")}</option>
          {#each catalog.classes as c}<option value={c}>{c}</option>{/each}
        </select>
      </label>
      <label class="field ilvl">
        <span class="lbl">{t("craft.custom.ilvl")}</span>
        <NumberField min={1} max={100} empty="previous" size={3} bind:value={() => custom.level, (v) => (custom.level = v ?? custom.level)} aria-invalid={!levelValid} />
      </label>
    </div>

    <label class="field search">
      <span class="sr">{t("craft.custom.baseSearch")}</span>
      <LucideIcon name="search" size={18} />
      <input type="search" bind:value={baseQuery} placeholder={t("craft.custom.baseSearchHint")} aria-label={t("craft.custom.baseSearch")} />
    </label>
    {#if bases.length}
      <ul class="list" aria-label={t("craft.custom.base")}>
        {#each bases.slice(0, SHOWN) as b (b.name)}
          <li>
            <button class="pick" class:on={custom.base === b.name} aria-pressed={custom.base === b.name} onclick={() => pickBase(b.name, b.class)}>
              <span class="t">{b.name}</span><span class="x-sec">{b.class}</span>
              {#if custom.base === b.name}<LucideIcon name="check" size={18} />{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if bases.length > SHOWN}<p class="x-sec">{t("craft.custom.more", { count: bases.length - SHOWN })}</p>{/if}
    {:else}
      <p class="x-sec">{t("craft.custom.baseNone")}</p>
    {/if}
    {#if custom.base}<p class="chosen"><LucideIcon name="check" size={18} />{t("craft.custom.chosen", { base: custom.base, level })}</p>{/if}

    <h3 class="x-cap">{t("craft.custom.runes")} <Hint tip={t("craft.custom.runes.note")} /></h3>
    <div class="chips">
      <button class="x-chip" onclick={() => addRune({ kind: "affix_allowed", side: "prefix", delta: 1 })} disabled={clickThrough}><LucideIcon name="plus" size={16} />{t("craft.custom.runes.prefix").replace(/^\+\s*/, "")}</button>
      <button class="x-chip" onclick={() => addRune({ kind: "affix_allowed", side: "suffix", delta: 1 })} disabled={clickThrough}><LucideIcon name="plus" size={16} />{t("craft.custom.runes.suffix").replace(/^\+\s*/, "")}</button>
      {#if catalog.families.length}
        <label class="fam">
          <span class="sr">{t("craft.custom.runes.family")}</span>
          <select
            bind:value={family}
            disabled={clickThrough}
            onchange={() => {
              if (family) addRune({ kind: "can_roll", family });
              family = "";
            }}
          >
            <option value="">{t("craft.custom.runes.family")}</option>
            {#each catalog.families as f}<option value={f}>{f}</option>{/each}
          </select>
        </label>
      {/if}
    </div>
    <CraftEffects effects={custom.effects} onremove={removeRune} />

    <h3 class="x-cap">{t("craft.custom.mods")}</h3>
    {#if !custom.base}
      <p class="x-sec">{t("craft.custom.modPick")}</p>
    {:else}
      <label class="field search">
        <span class="sr">{t("craft.custom.modSearch")}</span>
        <LucideIcon name="search" size={18} />
        <input type="search" bind:this={modSearch} bind:value={modQuery} placeholder={t("craft.custom.modSearchHint")} aria-label={t("craft.custom.modSearch")} />
      </label>
      {#if poolError}
        <p class="error">{t("craft.custom.poolError", { reason: poolError })}</p>
      {:else if matches.length}
        <ul class="list" aria-label={t("craft.custom.pool")}>
          {#each matches.slice(0, SHOWN) as m (m.group + m.desecrated)}
            <li>
              <button class="pick" onclick={() => add(m)} aria-label={t("craft.custom.addMod", { mod: m.template })}>
                <LucideIcon name="plus" size={18} />
                <span class="t mod">{m.template}</span>
                <span class="x-sec">{t(AFFIX[m.affix])}{#if m.desecrated} · {t("craft.custom.origin.desecrated")}{/if}</span>
              </button>
            </li>
          {/each}
        </ul>
        {#if matches.length > SHOWN}<p class="x-sec">{t("craft.custom.more", { count: matches.length - SHOWN })}</p>{/if}
      {:else}
        <p class="x-sec">{t("craft.custom.modNone")}</p>
      {/if}
    {/if}

    <h3 class="x-cap">{t("craft.custom.added")} {#if custom.stats.length}<span class="x-badge count">{t("craft.custom.count", counts)}</span>{/if}</h3>
    {#if custom.stats.length}
      <ul class="stats" bind:this={statList}>
        {#each custom.stats as s (s.group)}
          <li>
            <span class="mod">{s.template}</span>
            <span class="ctl">
              <span class="x-badge">{t(AFFIX[s.affix])}</span>
              <label class="sel">
                <span class="sr">{t("craft.custom.tierOf", { mod: s.template })}</span>
                <select bind:value={s.tier}>
                  <option value={null}>{t("craft.anyTier")}</option>
                  {#each Array.from({ length: s.tiers }, (_, i) => i + 1) as n}
                    <option value={n} disabled={n < s.bestTier}>T{n}+</option>
                  {/each}
                </select>
              </label>
              <label class="sel">
                <span class="sr">{t("craft.custom.originOf", { mod: s.template })}</span>
                <select value={s.origin} disabled={s.desecratedOnly} onchange={(e) => setOrigin(s, e.currentTarget.value as CustomStat["origin"])}>
                  {#if s.desecratedOnly}
                    <option value="desecrated">{t("craft.custom.origin.desecrated")}</option>
                  {:else}
                    <option value="rolled">{t("craft.custom.origin.rolled")}</option>
                    <option value="fractured">{t("craft.custom.origin.fractured")}</option>
                  {/if}
                </select>
              </label>
              <IconAction icon="trash-2" tone="danger" data-remove label={t("craft.custom.removeMod", { mod: s.template })} onclick={() => remove(s)} />
            </span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="x-sec">{t("craft.custom.noneAdded")}</p>
    {/if}

    {#if checkFailed}<p class="error" role="alert">{t("craft.custom.checkFailed")}</p>{/if}
    {#if issues.length}
      <ul class="issues" role="alert">
        {#each issues as i}<li><LucideIcon name="triangle-alert" size={18} /><span>{message(i)}</span></li>{/each}
      </ul>
    {/if}
    <button class="x-btn" onclick={onplan} disabled={!ready || clickThrough}><LucideIcon name="hammer" size={20} />{t("craft.plan")}</button>
  {/if}
</section>

<style>
  .custom {
    display: flex;
    flex-direction: column;
    gap: var(--gap-3);
    font-size: var(--fs-body);
  }
  .custom > p.x-sec {
    margin: 0;
    font-size: var(--fs-body);
  }
  .x-cap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-2) 0 0;
    padding: 0;
    background: none;
    font-weight: 400;
  }
  .count {
    text-transform: none;
    letter-spacing: 0;
    font-family: var(--font-ui);
  }
  .pair {
    display: flex;
    gap: var(--gap-3);
    align-items: flex-end;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--gap-1);
    flex: 1;
    min-width: 0;
  }
  .field.ilvl {
    flex: 0 0 96px;
  }
  .lbl {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .field select,
  .field :global(input),
  .sel select,
  .fam select {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .field.search {
    position: relative;
    flex-direction: row;
    align-items: center;
    color: var(--text-muted);
  }
  .field.search :global(svg) {
    position: absolute;
    left: 12px;
    pointer-events: none;
  }
  .field.search input {
    flex: 1;
    padding-left: 38px;
  }
  .list,
  .stats,
  .issues {
    display: flex;
    flex-direction: column;
    gap: var(--gap-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .pick {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: var(--gap-2);
    width: 100%;
    min-height: var(--tap);
    padding: var(--gap-1) var(--gap-3);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    letter-spacing: 0;
    text-align: left;
    border-color: var(--line);
    border-radius: var(--card-radius);
  }
  .pick.on {
    color: var(--primary-strong);
    border-color: var(--primary);
    background: var(--gold-bg);
  }
  .pick :global(svg) {
    flex: none;
    color: var(--primary);
  }
  .t {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .t.mod {
    color: var(--r-magic);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
  }
  .chips .x-chip {
    min-height: var(--tap);
  }
  .stats li {
    display: flex;
    flex-direction: column;
    gap: var(--gap-2);
    padding: var(--gap-2) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .stats .mod {
    color: var(--r-magic);
    overflow-wrap: anywhere;
  }
  .ctl {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .sel select {
    max-width: 11em;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .chosen {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    color: var(--r-rare);
  }
  .issues {
    padding: var(--gap-2) var(--gap-3);
    color: var(--amber);
    background: var(--amber-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--card-radius);
  }
  .issues li {
    display: flex;
    gap: var(--gap-2);
    align-items: flex-start;
  }
  .issues :global(svg) {
    flex: none;
    margin-top: 2px;
  }
</style>
