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
  import { activeProfile, activeSource } from "./logCharacter";
  import CharacterChoices from "./CharacterChoices.svelte";
  import type { LogProgress } from "./types";
  import Chip from "./ui/Chip.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import ConfirmAction from "./ui/ConfirmAction.svelte";

  let {
    clickThrough,
    onopensettings,
    progress = null,
  }: { clickThrough: boolean; onopensettings: () => void; progress?: LogProgress | null } = $props();

  // What get_build returned; rendered only through `build` (its owner must be the active profile).
  let received = $state<BuildSummary | null>(null);
  // Never another character's build (change character-profiles): the payload's owner is checked.
  const active = $derived(gear.info?.active ?? null);
  const build = $derived(buildForActive(received, active));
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
  const source = $derived(activeSource(progress, gear.info));

  // The Character tab is the character hub (change character-profiles). With no character
  // confirmed, its first and only content is the "which character?" block, focused when the
  // tab opens in that state or the overlay falls into it while the tab is open.
  let whichBlock = $state<HTMLElement | null>(null);
  $effect(() => {
    if (loaded && !active && whichBlock) whichBlock.focus();
  });
</script>

<section class="build" aria-labelledby="build-title">
  <h2 id="build-title">{t("app.tab.build")}</h2>

  {#if !loaded}
    <p class="muted">{t("common.loading")}</p>
  {:else if !active}
    <!-- Neutral state (change character-profiles): the one thing on the tab is the question;
         nothing from any profile renders until a pick or the log confirms one. -->
    <section class="which" aria-labelledby="which-title" tabindex="-1" bind:this={whichBlock} data-testid="character-which">
      <h3 id="which-title">{t("character.which.title")}</h3>
      <p>{t("character.which.body")}</p>
      <CharacterChoices {progress} detailed />
      {#if currentHotkeys.pick_character}
        <p class="muted"><Rich text={t("character.which.key")}>{#snippet key()}<kbd>{currentHotkeys.pick_character}</kbd>{/snippet}</Rich></p>
      {/if}
    </section>
  {:else}
    <header class="card" data-testid="character-card">
      <span class="emblem" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" focusable="false"
          ><path d="M12 3a4 4 0 100 8 4 4 0 000-8z M4 21c0-5 3-8 8-8s8 3 8 8z" /></svg
        >
      </span>
      <div class="id">
        <p class="head" title={active}>{active}</p>
        <p class="pills">
          {#if profile?.class}<Chip>{profile.class}</Chip>{/if}
          {#if profile?.level}<Chip>{t("build.level", { level: profile.level })}</Chip>{/if}
          <Chip>{profile?.league ?? gear.info?.league ?? t("character.noLeague")}</Chip>
          {#if source === "log"}<Chip tone="ok" glyph="✓">{t("character.source.log")}</Chip>{:else}<Chip tone="info" glyph="•">{t("character.source.hand")}</Chip>{/if}
        </p>
      </div>
    </header>
    {#if capturing && !changing}<CapturePanel {clickThrough} onimporttree={() => (changing = true)} />{/if}
    <h3 class="part">{t("build.title")}</h3>
  {/if}
  {#if loaded && active && !capturing && !hasCode}
    <p class="muted" role="status">{t("build.empty", { name: active })}</p>
  {/if}
  {#if loaded && active && (!build || changing)}
    <label for="pob-code" class="muted">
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
      <button class="primary" onclick={importCode} disabled={clickThrough || importing || !code.trim()}>
        {importing ? t("build.importing") : t("build.import")}
      </button>
      {#if build}<IconAction icon="back" label={t("app.back")} onclick={() => (changing = false)} />{/if}
    </div>
    {#if !profile?.has_build}
      {#if sources === null}
        <button class="copy" onclick={loadSources} disabled={clickThrough}>{t("build.copy")}</button>
      {:else}
        <section class="saved" aria-label={t("build.copy")}>
          <p class="muted">{t("build.copy")}</p>
          {#if sources.length === 0}<p class="muted">{t("build.copy.empty")}</p>{/if}
          <ul>
            {#each sources as o (o.id)}
              <li>
                <span class="lbl">{o.label ?? "?"}</span>
                <span class="tag">{o.archived && !o.owner ? t("build.copy.archived") : o.owner}{o.archived && o.owner ? ` · ${t("build.copy.archived")}` : ""} · {o.league ?? t("build.copy.noLeague")} · {formatDate(o.saved_at * 1000)}</span>
                <button onclick={() => copyFrom(o.id)} disabled={clickThrough}>{t("build.copy.use")}</button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
    {#if clickThrough}
      <p class="note"><Chip tone="info" glyph="◌">{t("common.clickThrough.short")}</Chip> <Hint name={t("common.moreInfo")}>{#if currentHotkeys.click_through}<Rich text={t("build.clickThroughKey")}>{#snippet key()}<kbd>{currentHotkeys.click_through}</kbd>{/snippet}</Rich>{:else}{t("build.clickThroughTray")}{/if}</Hint></p>
    {/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if build && active && !changing && !capturing}
    <header class="who">
      <div class="id">
        <p class="head">{[build.class_name, build.ascendancy].filter(Boolean).join(" · ") || t("build.unknownClass")}</p>
        <p class="pills">
          {#if hasCode}<Chip>{t("build.for", { name: active ?? "" })}</Chip>{/if}
          {#if build.level}<Chip>{t("build.level", { level: build.level })}</Chip>{/if}
          {#if build.main_skill}<Chip tone="info" glyph="★" label={t("build.main")}>{build.main_skill}</Chip>{/if}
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
  {/if}

  <!-- The character's equipped gear, after its build section (a running capture is shown
       right under the card instead). -->
  {#if loaded && active && !capturing && !changing}
    <CapturePanel {clickThrough} onimporttree={() => (changing = true)} />
  {/if}

  {#if build && active && !changing && !capturing}
    {#if hasCode}<TreeLive refreshKey={`${build.class_name}:${build.level}:${gearKey}`} {clickThrough} onreimport={() => (changing = true)} />{/if}

    <details>
      <summary>{t("build.skills", { count: build.skill_groups.length })}</summary>
      <ul class="groups">
        {#each build.skill_groups as group}
          <li class:main={group.main} class:off={!group.enabled}>
            <Chip tone={group.main ? "info" : "neutral"} glyph={group.main ? "★" : ""}>{group.skills.join(", ") || group.label || "—"}</Chip>
            {#if group.slot}<span class="tag">{slotName(group.slot)}</span>{/if}
            {#each group.supports as sup}<Chip tone="magic">{sup}</Chip>{/each}
          </li>
        {/each}
      </ul>
    </details>

    <BuildEditsList {clickThrough} />
    {#if hasGear}
      <div class="modes" role="group" aria-label={t("cmp.modes")}>
        {#each ["build", "gear", "compare"] as const as m}
          <button class:on={shownMode === m} aria-pressed={shownMode === m} onclick={() => (mode = m)}>{t(`cmp.mode.${m}`)}</button>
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
        />
      {/key}
    {/if}
  {/if}
</section>

<style>
  #pob-code {
    font: var(--fs-xs) / 1.35 var(--font-mono);
  }
  .build {
    margin-bottom: 8px;
  }
  .which {
    margin: var(--space-2) 0 var(--space-3);
    padding: var(--space-3);
    border: 2px solid var(--caution);
    border-radius: var(--radius);
    background: var(--surface-sunken);
  }
  .which:focus-visible,
  .which:focus {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .which h3 {
    margin: 0 0 var(--space-1);
  }
  .which p {
    margin: 0 0 var(--space-2);
  }
  .card {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: var(--space-2) 0;
  }
  .card .head {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .part {
    margin: var(--space-3) 0 var(--space-1);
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
  .emblem {
    display: grid;
    place-items: center;
    flex: none;
    width: 48px;
    height: 48px;
    color: var(--r-unique);
    background: var(--surface);
    border: 1px solid var(--r-unique);
    border-radius: var(--ui-radius);
  }
  .head {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: 700;
    color: var(--heading-fg);
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 4px 0 0;
  }
  .groups li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }
  .modes {
    display: flex;
    gap: 4px;
    margin: var(--space-2) 0;
  }
  .modes button {
    border-radius: var(--ui-radius-pill);
  }
  .modes button.on {
    background: var(--surface-active);
    border-color: var(--focus);
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 6px 0;
  }
  details {
    margin: 6px 0;
    font-size: var(--fs-sm);
  }
  ul {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
  }
  li {
    margin: 3px 0;
  }
  .groups li.off {
    opacity: 0.5;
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
    font-size: var(--ui-detail-fs);
    margin-left: 4px;
    color: var(--ui-detail);
  }
</style>
