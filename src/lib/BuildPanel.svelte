<script lang="ts">
  import Hint from "./Hint.svelte";
  import { textOf, type RustText } from "./i18n/text";
  import { formatDate, t } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { slotName } from "./i18n/names";
  import { currentHotkeys } from "./hotkeys.svelte";
  // The imported Path of Building (PoE 2) build: paste the export code, see the class,
  // skills and items per slot, and price it (BuildCostPanel). The code is pasted by the
  // player (Ctrl+V in the text box); build site links are not opened.
  import { invoke } from "@tauri-apps/api/core";
  import { track } from "./telemetry";
  import { SETTINGS_EVENT, type BuildSummary, type Settings } from "./types";
  import BuildCostPanel from "./BuildCostPanel.svelte";
  import CapturePanel from "./CapturePanel.svelte";
  import TreeLive from "./TreeLive.svelte";
  import GearCompare from "./GearCompare.svelte";
  import BuildEditsList from "./BuildEditsList.svelte";
  import BuildExportActions from "./BuildExportActions.svelte";
  import type { EquippedItem } from "./types";
  import { gear, refreshGear } from "./gear.svelte";
  import { buildForActive, sortSources, type BuildSource } from "./buildLink";
  import { activeProfile } from "./logCharacter";
  import { navigate } from "./nav.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import ConfirmAction from "./ui/ConfirmAction.svelte";

  // Personagem's sub-tabs (change overlay-ia-personagem-hub): `build` is Build (the code, the
  // tree, the skills, the local edits, the exports), `gear` is Equip. (the paper doll with the
  // prices, the comparison and the captured gear; a running capture shows here). `slot`: the slot
  // to open in Equip. (a click on Resumo's doll). The neutral state is CharacterTab's chooser.
  let {
    clickThrough,
    onopensettings,
    part,
    slot = null,
  }: { clickThrough: boolean; onopensettings: () => void; part: "build" | "gear"; slot?: string | null } = $props();

  // What get_build returned; rendered only through `build` (its owner must be the active profile).
  let received = $state<BuildSummary | null>(null);
  // Never another character's build (change character-profiles): the payload's owner is checked.
  const active = $derived(gear.info?.active ?? null);
  const build = $derived(buildForActive(received, active, gear.info?.league ?? null));
  let loaded = $state(false);
  let importing = $state(false);
  let changing = $state(false);
  let code = $state("");
  let error = $state<string | null>(null);
  let tradeEnabled = $state(false);
  // Each profile has its own build (change character-profiles). Another character's build is only
  // reachable through the explicit "copy a build from another character" click, never offered.
  let sources = $state<BuildSource[] | null>(null);
  function loadSources() {
    invoke<BuildSource[]>("list_builds")
      .then((c) => (sources = sortSources(c)))
      .catch((e: unknown) => (error = String(e)));
  }
  // A guided gear capture is running: the capture panel has the slot grid then.
  const capturing = $derived(gear.info?.session != null);
  // The build shown follows the gear in use: a capture or another character changes it.
  const gearKey = $derived.by(() => {
    const info = gear.info;
    const a = info?.characters.find((c) => c.name === info.active);
    return `${info?.active ?? ""}:${a?.updated_at ?? 0}`;
  });
  let gearSeen: string | null = null;
  $effect(() => {
    const key = gearKey;
    if (gearSeen !== null && gearSeen !== key) {
      sources = null;
      invoke<BuildSummary | null>("get_build")
        .then((b) => (received = b))
        .catch((e: unknown) => (error = String(e)));
    }
    gearSeen = key;
  });
  // Gear captured without a Path of Building code: the passive tree and skills are still to import.
  const hasCode = $derived(gear.info?.has_code ?? true);
  // With an imported build and captured gear, both sets are kept side by side: the build's items,
  // the character's current ones, and their comparison.
  type Mode = "build" | "gear" | "compare";
  let mode = $state<Mode>("build");
  const hasGear = $derived(hasCode && !!gear.info?.active);
  const shownMode = $derived<Mode>(hasGear ? mode : "build");
  let current = $state<EquippedItem[]>([]);
  $effect(() => {
    void gearKey;
    if (!hasGear) return;
    invoke<EquippedItem[]>("get_current_equipment")
      .then((e) => (current = e))
      .catch((e) => console.warn("could not read the current gear", e));
  });

  $effect(() => {
    invoke<BuildSummary | null>("get_build")
      .then((b) => (received = b))
      .catch((e: unknown) => (error = String(e)))
      .finally(() => (loaded = true));
    invoke<Settings>("get_settings")
      .then((s) => (tradeEnabled = s.trade_enabled))
      .catch((e) => console.warn("could not read settings", e));
    // The settings panel can be open next to this view.
    const onSettings = (e: Event) => (tradeEnabled = (e as CustomEvent<Settings>).detail.trade_enabled);
    window.addEventListener(SETTINGS_EVENT, onSettings);
    return () => window.removeEventListener(SETTINGS_EVENT, onSettings);
  });

  async function importCode() {
    if (!code.trim() || importing) return;
    importing = true;
    error = null;
    try {
      const kind = /^https?:\/\//i.test(code.trim()) ? "link" : "pob_code";
      received = await invoke<BuildSummary>("import_build", { code });
      track({ type: "build_imported", source: kind });
      code = "";
      changing = false;
      sources = null;
      void refreshGear();
    } catch (e: unknown) {
      track({ type: "error_shown", code: "build_import" });
      const err = e as { message?: string; text?: RustText | null } | string;
      error = typeof err === "object" && err?.message ? textOf(err.text, err.message) : String(e);
    } finally {
      importing = false;
    }
  }

  async function clear() {
    error = null;
    try {
      await invoke("clear_build");
      received = null;
      changing = false;
      sources = null;
      void refreshGear();
    } catch (e: unknown) {
      error = String(e);
    }
  }

  // The player copies another character's build onto the active profile (explicit click only).
  async function copyFrom(id: string) {
    error = null;
    try {
      received = await invoke<BuildSummary | null>("choose_build", { id });
      changing = false;
      sources = null;
      void refreshGear();
    } catch (e: unknown) {
      error = String(e);
    }
  }
  const profile = $derived(activeProfile(gear.info));
</script>

<section class="build" aria-labelledby="build-title">
  <h2 id="build-title" class="sr-only">{part === "gear" ? t("shell.sub.gear") : t("app.tab.build")}</h2>

  {#if !loaded}
    <p class="muted">{t("common.loading")}</p>
  {:else if !active}
    <!-- The neutral state is the chooser's (CharacterTab): nothing from any profile here. -->
  {:else if part === "build"}
    {#if !capturing && !hasCode}
      <!-- Gear captured without a Path of Building code: the header below is the class and level
           from the game log, not an imported build; the tree and skills are still to import. -->
      <p class="x-card nocode" role="status"><LucideIcon name="file-text" size={22} /><span>{t("build.empty", { name: active })}</span></p>
    {/if}
    {#if !build || changing || (capturing && !hasCode)}
      <label for="pob-code" class="lbl-code">
        {t("build.paste.short")} <Hint tip={t("build.paste")} />
      </label>
      <textarea
        id="pob-code"
        bind:value={code}
        rows="4"
        spellcheck="false"
        autocomplete="off"
        placeholder="eNrtfVlz4ziS..."
        disabled={clickThrough || importing}
      ></textarea>
      <div class="actions">
        <button class="x-btn" onclick={importCode} disabled={clickThrough || importing || !code.trim()}>
          <LucideIcon name="arrow-down-to-line" size={20} />{importing ? t("build.importing") : t("build.import")}
        </button>
        {#if build}<IconAction icon="back" label={t("app.back")} onclick={() => (changing = false)} />{/if}
      </div>
      {#if !profile?.has_build}
        {#if sources === null}
          <button class="x-chip copy" onclick={loadSources} disabled={clickThrough}><LucideIcon name="copy" size={18} />{t("build.copy")}</button>
        {:else}
          <section class="saved" aria-label={t("build.copy")}>
            <p class="muted">{t("build.copy")}</p>
            {#if sources.length === 0}<p class="muted">{t("build.copy.empty")}</p>{/if}
            <ul>
              {#each sources as o (o.id)}
                <li>
                  <span class="lbl">{o.label ?? "?"}</span>
                  <span class="tag">{o.archived && !o.owner ? t("build.copy.archived") : o.owner}{o.archived && o.owner ? ` · ${t("build.copy.archived")}` : ""} · {o.league ?? t("build.copy.noLeague")} · {formatDate(o.saved_at * 1000)}</span>
                  <button class="x-chip" onclick={() => copyFrom(o.id)} disabled={clickThrough}>{t("build.copy.use")}</button>
                </li>
              {/each}
            </ul>
          </section>
        {/if}
      {/if}
      {#if clickThrough}
        <p class="note"><span class="x-badge"><LucideIcon name="mouse-pointer-2" size={16} />{t("common.clickThrough.short")}</span> <Hint name={t("common.moreInfo")}>{#if currentHotkeys.click_through}<Rich text={t("build.clickThroughKey")}>{#snippet key()}<kbd>{currentHotkeys.click_through}</kbd>{/snippet}</Rich>{:else}{t("build.clickThroughTray")}{/if}</Hint></p>
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if build && !changing}
      <header class="x-card who">
        <div class="id">
          <p class="head">{[build.class_name, build.ascendancy].filter(Boolean).join(" · ") || t("build.unknownClass")}</p>
          <p class="pills">
            {#if build.level}<span class="x-badge">{t("build.level", { level: build.level })}</span>{/if}
            {#if build.main_skill}<span class="x-badge gold" title={t("build.main")}><LucideIcon name="sparkles" size={16} />{build.main_skill}</span>{/if}
          </p>
        </div>
        <span class="acts">
          {#if hasCode}
            <IconAction icon="swap" label={t("build.change")} onclick={() => (changing = true)} />
            <ConfirmAction label={t("build.remove")} testid="remove-build" onconfirm={clear} />
          {:else}
            <IconAction icon="tree" label={t("gear.treeImport")} onclick={() => (changing = true)} />
          {/if}
        </span>
      </header>

      {#if hasCode}{#key `${gearKey}:${build.class_name}:${build.main_skill}`}<BuildExportActions {clickThrough} />{/key}{/if}
      {#if hasCode}<TreeLive refreshKey={`${build.class_name}:${build.level}:${gearKey}`} {clickThrough} onreimport={() => (changing = true)} />{/if}

      <details class="skills">
        <summary><LucideIcon name="sparkles" size={20} /><span>{t("build.skills", { count: build.skill_groups.length })}</span><LucideIcon name="chevron-down" size={18} /></summary>
        <ul class="groups">
          {#each build.skill_groups as group}
            <li class:main={group.main} class:off={!group.enabled}>
              <span class="skill">
                <span class="x-chip" class:gold={group.main} title={group.main ? t("build.main") : undefined}>{#if group.main}<LucideIcon name="sparkles" size={16} />{/if}{group.skills.join(", ") || group.label || "—"}</span>
                {#if group.slot}<span class="x-sec">{slotName(group.slot)}</span>{/if}
              </span>
              {#if group.supports.length}
                <span class="sups">{#each group.supports as sup}<span class="x-badge">{sup}</span>{/each}</span>
              {/if}
            </li>
          {/each}
        </ul>
      </details>

      <BuildEditsList {clickThrough} />
    {/if}
  {:else}
    <!-- Equip.: a running capture first; else the doll with prices, then the captured gear. -->
    {#if capturing && !changing}<CapturePanel {clickThrough} primary={!build} onimporttree={() => navigate({ view: "character", tab: "build" })} />{/if}
    {#if !build && !capturing}
      <p class="x-card none">
        <span>{t("upgrades.noBuildShort")}</span>
        <button type="button" class="x-chip" onclick={() => navigate({ view: "character", tab: "build" })}><LucideIcon name="file-text" size={18} />{t("upgrades.openBuild")}</button>
      </p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if build && !capturing}
      {#if hasGear}
        <div class="x-seg modes" role="group" aria-label={t("cmp.modes")}>
          {#each ["build", "gear", "compare"] as const as m}
            <button type="button" aria-pressed={shownMode === m} onclick={() => (mode = m)}>{t(`cmp.mode.${m}`)}</button>
          {/each}
        </div>
      {/if}
      {#if shownMode === "compare"}
        {#key gearKey}<GearCompare />{/key}
      {:else}
        {#key `${gearKey}:${shownMode}`}
          <BuildCostPanel
            equipment={shownMode === "gear" ? current : build.equipment}
            set={shownMode === "gear" ? "gear" : "build"}
            {clickThrough}
            {tradeEnabled}
            {onopensettings}
            initialSlot={slot}
          />
        {/key}
      {/if}
    {/if}
    {#if !capturing}
      <CapturePanel {clickThrough} primary={!build} onimporttree={() => navigate({ view: "character", tab: "build" })} />
    {/if}
  {/if}
</section>

<style>
  #pob-code {
    width: 100%;
    font: var(--fs-secondary) / 1.35 var(--font-mono);
  }
  .nocode {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .nocode :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .build {
    margin-bottom: 8px;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .lbl-code {
    display: block;
    margin: 0 0 var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .none {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-2);
  }
  .none .x-chip,
  .copy {
    min-height: var(--tap);
  }
  .who {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: var(--space-2) 0;
  }
  .id {
    flex: 1;
    min-width: 0;
  }
  .acts {
    flex: none;
    display: flex;
    align-self: flex-start;
    gap: 2px;
  }
  .head {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    color: var(--heading-fg);
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 4px 0 0;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-2) 0;
  }
  .actions .x-btn {
    flex: 1;
  }
  .skills {
    margin: var(--gap-3) 0;
  }
  .skills summary {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--tap);
    font-size: var(--fs-body);
    color: var(--text);
    cursor: pointer;
    list-style: none;
  }
  .skills summary::-webkit-details-marker {
    display: none;
  }
  .skills summary > :global(svg:first-child) {
    color: var(--primary-strong);
  }
  .skills summary > :global(svg:last-child) {
    margin-left: auto;
    color: var(--text-muted);
    transition: transform var(--dur) ease;
  }
  .skills[open] summary > :global(svg:last-child) {
    transform: rotate(180deg);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .groups {
    display: grid;
    gap: var(--gap-2);
  }
  .groups li {
    display: grid;
    gap: var(--gap-1);
    padding: var(--gap-2) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .groups li:last-child {
    border-bottom: 0;
  }
  .skill,
  .sups {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-1) var(--gap-2);
  }
  .skill .x-chip {
    font-size: var(--fs-body);
  }
  .skill .x-chip.gold {
    color: var(--primary-strong);
    background: var(--gold-bg);
    border-color: var(--primary);
  }
  .groups li.off {
    opacity: 0.5;
  }
  .saved ul {
    display: grid;
    gap: var(--gap-2);
    margin-top: var(--gap-2);
  }
  .copy {
    margin: 4px 0;
  }
  .saved li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .saved .lbl {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .tag {
    font-size: var(--fs-secondary);
    margin-left: 4px;
    color: var(--text-muted);
  }
</style>
