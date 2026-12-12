<script lang="ts">
  import NumberField from "./ui/NumberField.svelte";
  import Hint from "./Hint.svelte";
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
    <p class="note">{t("craft.custom.loading")}</p>
  {:else}
    <div class="row">
      <label class="field">
        {t("craft.custom.class")}
        <select bind:value={custom.itemClass}>
          <option value="">{t("craft.custom.classAny")}</option>
          {#each catalog.classes as c}<option value={c}>{c}</option>{/each}
        </select>
      </label>
      <label class="field ilvl">
        {t("craft.custom.ilvl")}
        <NumberField min={1} max={100} empty="previous" size={3} bind:value={() => custom.level, (v) => (custom.level = v ?? custom.level)} aria-invalid={!levelValid} />
      </label>
    </div>

    <label class="field">
      {t("craft.custom.baseSearch")}
      <input type="search" bind:value={baseQuery} placeholder={t("craft.custom.baseSearchHint")} />
    </label>
    {#if bases.length}
      <ul class="list" aria-label={t("craft.custom.base")}>
        {#each bases.slice(0, SHOWN) as b (b.name)}
          <li>
            <button class:active={custom.base === b.name} aria-pressed={custom.base === b.name} onclick={() => pickBase(b.name, b.class)}>
              <span class="t">{b.name}</span><span class="tag">{b.class}</span>
            </button>
          </li>
        {/each}
      </ul>
      {#if bases.length > SHOWN}<p class="note">{t("craft.custom.more", { count: bases.length - SHOWN })}</p>{/if}
    {:else}
      <p class="note">{t("craft.custom.baseNone")}</p>
    {/if}
    {#if custom.base}<p class="chosen">{t("craft.custom.chosen", { base: custom.base, level })}</p>{/if}

    <h4>{t("craft.custom.runes")}</h4>
    <div class="row">
      <button class="text" onclick={() => addRune({ kind: "affix_allowed", side: "prefix", delta: 1 })} disabled={clickThrough}>{t("craft.custom.runes.prefix")}</button>
      <button class="text" onclick={() => addRune({ kind: "affix_allowed", side: "suffix", delta: 1 })} disabled={clickThrough}>{t("craft.custom.runes.suffix")}</button>
      {#if catalog.families.length}
        <label class="field">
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
    <Hint tip={t("craft.custom.runes.note")} />

    <h4>{t("craft.custom.mods")}</h4>
    {#if !custom.base}
      <Hint tip={t("craft.custom.modPick")} />
    {:else}
      <label class="field">
        {t("craft.custom.modSearch")}
        <input type="search" bind:this={modSearch} bind:value={modQuery} placeholder={t("craft.custom.modSearchHint")} />
      </label>
      {#if poolError}
        <p class="error">{t("craft.custom.poolError", { reason: poolError })}</p>
      {:else if matches.length}
        <ul class="list" aria-label={t("craft.custom.pool")}>
          {#each matches.slice(0, SHOWN) as m (m.group + m.desecrated)}
            <li>
              <button onclick={() => add(m)} aria-label={t("craft.custom.addMod", { mod: m.template })}>
                <span aria-hidden="true">+</span> <span class="t">{m.template}</span>
                <span class="tag">{t(AFFIX[m.affix])}{#if m.desecrated} · {t("craft.custom.origin.desecrated")}{/if}</span>
              </button>
            </li>
          {/each}
        </ul>
        {#if matches.length > SHOWN}<p class="note">{t("craft.custom.more", { count: matches.length - SHOWN })}</p>{/if}
      {:else}
        <p class="note">{t("craft.custom.modNone")}</p>
      {/if}
    {/if}

    <h4>{t("craft.custom.added")}</h4>
    {#if custom.stats.length}
      <ul class="stats" bind:this={statList}>
        {#each custom.stats as s (s.group)}
          <li>
            <span class="mod">{s.template}<span class="tag">{t(AFFIX[s.affix])}</span></span>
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
            <button class="text" data-remove onclick={() => remove(s)} aria-label={t("craft.custom.removeMod", { mod: s.template })}>×</button>
          </li>
        {/each}
      </ul>
      <p class="note">{t("craft.custom.count", counts)}</p>
    {:else}
      <p class="note">{t("craft.custom.noneAdded")}</p>
    {/if}

    {#if checkFailed}<p class="error" role="alert">{t("craft.custom.checkFailed")}</p>{/if}
    {#if issues.length}
      <ul class="issues" role="alert">
        {#each issues as i}<li>{message(i)}</li>{/each}
      </ul>
    {/if}
    <button class="primary" onclick={onplan} disabled={!ready || clickThrough}>{t("craft.plan")}</button>
  {/if}
</section>

<style>
  .custom {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--fs-sm);
  }
  h4 {
    margin: 6px 0 0;
    color: var(--heading-fg);
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: flex-end;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }
  .field.ilvl {
    flex: 0 0 80px;
  }
  .list,
  .stats,
  .issues {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .list li + li,
  .stats li + li {
    margin-top: 2px;
  }
  .list .t {
    flex: 1;
    text-align: left;
  }
  .list button {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    width: 100%;
    text-align: left;
  }
  .tag {
    margin-left: 6px;
    padding: 0 4px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .stats li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    padding: 2px 0;
    color: var(--r-magic);
  }
  .stats .mod {
    flex: 1 1 12em;
    overflow-wrap: anywhere;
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
    margin: 0;
    color: var(--r-rare);
  }
  .note {
    margin: 2px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .issues {
    padding: 4px 8px;
    color: var(--warn);
    background: var(--warn-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--radius);
  }
</style>
