<script lang="ts">
  import Hint from "./Hint.svelte";
  import Icon from "./Icon.svelte";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { track } from "./telemetry";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import { back } from "./nav.svelte";
  import {
    DEFAULT_FILTER_OPTIONS,
    type FilterFile,
    type FilterOptions,
    type FilterPreview,
    type FilterSource,
    type FilterWarning,
    type FilterWarningCode,
    parseSaveRefusal,
    type FilterReason,
    type FolderChoice,
    type FolderStatus,
    type NeverSinkStatus,
  } from "./filter";

  // Loot filter (change `loot-filter`). Reads the player's filter folder only after they
  // confirmed it, read-only; generates blocks for the build and prices; "Save filter" writes
  // a NEW file only through the native Save dialog (src-tauri/src/filter.rs, fs_save.rs).
  // exiled never selects or reloads a filter in the game: the steps below are for the
  // player. FilterBlade is only opened in the browser on a click.

  const STRICTNESS: MessageKey[] = [
    "filter.strictness.0",
    "filter.strictness.1",
    "filter.strictness.2",
    "filter.strictness.3",
    "filter.strictness.4",
    "filter.strictness.5",
    "filter.strictness.6",
  ];
  const REASONS: Record<FilterReason, MessageKey> = {
    build_bases: "filter.reason.build_bases",
    build_classes: "filter.reason.build_classes",
    price_top: "filter.reason.price_top",
    price_mid: "filter.reason.price_mid",
    unique_top: "filter.reason.unique_top",
    unique_mid: "filter.reason.unique_mid",
    hide_useless: "filter.reason.hide_useless",
  };
  const WARNINGS: Record<FilterWarningCode, MessageKey> = {
    no_build: "filter.warning.no_build",
    no_prices: "filter.warning.no_prices",
    unknown_class: "filter.warning.unknown_class",
    nothing_to_hide: "filter.warning.nothing_to_hide",
    dropped_bases: "filter.warning.dropped_bases",
    dropped_classes: "filter.warning.dropped_classes",
  };

  let folder = $state<FolderStatus | null>(null);
  let files = $state<FilterFile[]>([]);
  let neversink = $state<NeverSinkStatus | null>(null);
  let sourceKind = $state<"own" | "neversink">("neversink");
  let ownName = $state("");
  let strictness = $state(2);
  let options = $state<FilterOptions>({ ...DEFAULT_FILTER_OPTIONS });
  let preview = $state<FilterPreview | null>(null);
  let error = $state<string | null>(null);
  let previewError = $state<string | null>(null);
  let downloading = $state(false);
  let saving = $state(false);
  let saveNote = $state<string | null>(null);
  let saveError = $state(false);
  let savedAs = $state<string | null>(null);
  let refresh = $state(0);

  /** Options as sent: an empty or odd area level field becomes the default, never null. */
  const sendOptions = () => ({
    ...options,
    hide_from_area_level:
      Number.isFinite(options.hide_from_area_level) && options.hide_from_area_level
        ? Math.min(100, Math.max(1, Math.round(options.hide_from_area_level)))
        : DEFAULT_FILTER_OPTIONS.hide_from_area_level,
  });

  const SOURCE_KINDS = ["own", "neversink"] as const;
  /** Arrow keys move and select inside the radio group (roving tabindex). */
  function onRadioKey(e: KeyboardEvent) {
    const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = SOURCE_KINDS[(SOURCE_KINDS.indexOf(sourceKind) + step + SOURCE_KINDS.length) % SOURCE_KINDS.length];
    sourceKind = next;
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-kind="${next}"]`)?.focus();
  }

  const source = $derived<FilterSource | null>(
    sourceKind === "own" ? (ownName ? { kind: "own", name: ownName } : null) : { kind: "neversink", strictness },
  );
  const ready = $derived(neversink?.files.find((f) => f.strictness === strictness)?.cached ?? false);
  const canSave = $derived(
    !!folder?.can_save && !!preview?.base && !!preview.generated.blocks.length && !saving && !downloading,
  );

  async function loadFiles() {
    files = [];
    if (!folder?.confirmed || !folder.confirmed_exists) return;
    try {
      files = await invoke<FilterFile[]>("filter_list");
      if (!files.some((f) => f.name === ownName)) ownName = files.find((f) => !f.too_large)?.name ?? "";
    } catch (e) {
      error = String(e);
    }
  }

  onMount(async () => {
    try {
      [folder, neversink] = await Promise.all([
        invoke<FolderStatus>("filter_folder_status"),
        invoke<NeverSinkStatus>("filter_neversink_status"),
      ]);
      await loadFiles();
      if (files.length) sourceKind = "own";
    } catch (e) {
      error = String(e);
    }
  });

  async function chooseFolder(choice: FolderChoice) {
    error = null;
    try {
      folder = await invoke<FolderStatus>("filter_set_folder", { choice });
      await loadFiles();
      if (files.length) sourceKind = "own";
    } catch (e) {
      error = String(e);
    }
  }

  // Usage telemetry: one "generated" per visit of the view, not one per preview refresh.
  let reportedGenerated = false;

  // The preview follows the choices; a slower older answer never replaces a newer one.
  $effect(() => {
    const request = source ? { source, options: sendOptions() } : null;
    void refresh;
    if (!request || !folder) {
      preview = null;
      return;
    }
    let stale = false;
    previewError = null;
    invoke<FilterPreview>("filter_preview", { request })
      .then((p) => {
        if (!stale) preview = p;
        if (!stale && !reportedGenerated) {
          reportedGenerated = true;
          track({ type: "filter_generated" });
        }
      })
      .catch((e) => {
        if (!stale) {
          preview = null;
          previewError = String(e);
        }
      });
    return () => (stale = true);
  });

  async function download() {
    if (downloading) return;
    downloading = true;
    error = null;
    try {
      await invoke("filter_download_neversink", { strictness });
      neversink = await invoke<NeverSinkStatus>("filter_neversink_status");
      refresh++;
    } catch (e) {
      error = String(e);
    } finally {
      downloading = false;
    }
  }

  /** "Save filter": the only write, through the native Save dialog. */
  async function save() {
    if (!source || !canSave) return;
    saving = true;
    saveNote = null;
    saveError = false;
    try {
      const saved = await invoke<string | null>("filter_save", { request: { source, options: sendOptions() } });
      if (saved) {
        savedAs = saved;
        saveNote = t("filter.saved", { file: saved });
        track({ type: "filter_saved" });
      }
    } catch (e) {
      track({ type: "error_shown", code: "filter_save" });
      const refusal = parseSaveRefusal(String(e));
      saveNote = refusal
        ? t(refusal.code === "unknown_name" ? "filter.save.unknown_name" : "filter.save.malformed_line", {
            name: refusal.value,
          })
        : String(e);
      saveError = true;
    } finally {
      saving = false;
    }
  }

  const openBlade = () => invoke("open_filterblade").catch((e) => (error = String(e)));
  const SHOWN_NAMES = 8;
  const warningText = (w: FilterWarning) =>
    t(WARNINGS[w.code], {
      slot: w.detail ? slotName(w.detail) : "",
      count: String(w.names.length),
      names: w.names.slice(0, SHOWN_NAMES).join(", ") + (w.names.length > SHOWN_NAMES ? ", …" : ""),
    });
</script>

<section class="filter" aria-labelledby="filter-title">
  <div class="head">
    <button class="ico" onclick={back} aria-label={t("filter.back")} title={t("filter.back")}><Icon name="back" size={16} /></button>
    <h2 id="filter-title">{t("filter.title")} <Hint tip={t("filter.intro")} /></h2>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if !folder}
    <p class="muted">{t("common.loading")}</p>
  {:else}
    <h3>{t("filter.folder.title")}</h3>
    {#if !folder.confirmed}
      <p class="muted">{t("filter.folder.prompt")}</p>
      {#if folder.proposed}<code class="path">{folder.proposed}</code>{/if}
      {#if !folder.proposed_exists}<p class="muted">{t("filter.folder.notFound")}</p>{/if}
      <div class="row">
        <button class="primary" onclick={() => chooseFolder("proposed")} disabled={!folder.proposed_exists}
          >{t("filter.folder.use")}</button
        >
        <button onclick={() => chooseFolder("pick")} disabled={!folder.can_save}>{t("filter.folder.pick")}</button>
      </div>
    {:else}
      <div class="row">
        <code class="path inline" title={t("filter.folder.reading", { folder: folder.confirmed })}>{folder.confirmed}</code>
        <button class="ico" onclick={() => chooseFolder("pick")} disabled={!folder.can_save} aria-label={t("filter.folder.change")} title={t("filter.folder.change")}
          ><Icon name="edit" size={14} /></button
        >
      </div>
      {#if !folder.confirmed_exists}<p class="error" role="alert">{t("filter.folder.missing")}</p>{/if}
    {/if}

    <h3>{t("filter.source.title")}</h3>
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="choices" role="radiogroup" aria-label={t("filter.source.title")} onkeydown={onRadioKey}>
      <button role="radio" data-kind="own" tabindex={sourceKind === "own" ? 0 : -1} aria-checked={sourceKind === "own"} class:active={sourceKind === "own"} onclick={() => (sourceKind = "own")}
        >{t("filter.source.own")}</button
      >
      <button
        role="radio"
        data-kind="neversink"
        tabindex={sourceKind === "neversink" ? 0 : -1}
        aria-checked={sourceKind === "neversink"}
        class:active={sourceKind === "neversink"}
        onclick={() => (sourceKind = "neversink")}>{t("filter.source.neversink")}</button
      >
    </div>

    {#if sourceKind === "own"}
      {#if files.length}
        <label class="field">
          {t("filter.own.pick")}
          <select bind:value={ownName}>
            {#each files as f (f.name)}
              <option value={f.name} disabled={f.too_large}>{f.name}{f.too_large ? ` (${t("filter.own.tooLarge")})` : ""}</option>
            {/each}
          </select>
        </label>
      {:else if folder.confirmed}
        <p class="muted">{t("filter.own.none")}</p>
      {/if}
    {:else if neversink}
      <Hint tip={t("filter.neversink.note", { version: neversink.version, license: neversink.license })} />
      <div class="row">
        <label class="field">
          {t("filter.neversink.strictness")}
          <select bind:value={strictness}>
            {#each STRICTNESS as key, i (i)}<option value={i}>{t(key)}</option>{/each}
          </select>
        </label>
        {#if ready}
          <span class="ok">✓ {t("filter.neversink.ready")}</span>
        {:else}
          <button onclick={download} disabled={downloading}
            >{downloading ? t("filter.neversink.downloading") : t("filter.neversink.download")}</button
          >
        {/if}
      </div>
    {/if}

    <h3>{t("filter.options.title")}</h3>
    {#if preview}
      <p class="muted">
        {#if preview.generated.build_classes.length}
          {t("filter.build.uses", { classes: preview.generated.build_classes.join(", ") })}
        {:else}
          {t("filter.build.none")}
        {/if}
      </p>
    {/if}
    <ul class="options">
      <li><label><input type="checkbox" bind:checked={options.highlight_bases} /> {t("filter.option.bases")}</label></li>
      <li><label><input type="checkbox" bind:checked={options.highlight_classes} /> {t("filter.option.classes")}</label></li>
      <li><label><input type="checkbox" bind:checked={options.price_tiers} /> {t("filter.option.prices")}</label></li>
      <li><label><input type="checkbox" bind:checked={options.min_item_level} /> {t("filter.option.itemLevel")}</label></li>
      <li><label><input type="checkbox" bind:checked={options.color_blind} /> {t("filter.option.colorBlind")}</label></li>
      <li>
        <label><input type="checkbox" bind:checked={options.hide_useless} /> {t("filter.option.hide")}</label>
        {#if options.hide_useless}
          <Hint tip={t("filter.option.hideNote")} />
          <label class="field">
            {t("filter.option.hideLevel")}
            <input type="number" min="1" max="100" bind:value={options.hide_from_area_level} />
          </label>
        {/if}
      </li>
    </ul>

    <h3>
      {t("filter.preview.title")}
      {#if preview?.base || (preview?.price_league && preview.generated.thresholds)}
        <Hint name={t("filter.preview.title")}>
          {#if preview.base}<p>{t("filter.preview.baseNote")}</p>{/if}
          {#if preview.price_league && preview.generated.thresholds}<p>{t("filter.prices.note", { league: preview.price_league })}</p>{/if}
        </Hint>
      {/if}
    </h3>
    {#if previewError}<p class="error" role="alert">{previewError}</p>{/if}
    {#if preview}
      {#if preview.needs_download}
        <p class="muted">{t("filter.preview.needsDownload")}</p>
      {/if}
      {#if preview.base}
        <p class="muted">
          {t("filter.preview.base", { name: preview.base.name, shows: preview.base.info.shows, hides: preview.base.info.hides })}
        </p>
      {/if}
      {#if preview.output_name}<p class="muted">{t("filter.preview.file", { file: preview.output_name })}</p>{/if}
      {#each preview.generated.warnings as w}<p class="warn" role="alert">{warningText(w)}</p>{/each}
      {#if !preview.generated.blocks.length}
        <p class="muted">{t("filter.preview.empty")}</p>
      {:else}
        <ul class="blocks">
          {#each preview.generated.blocks as b, i (i)}
            <li>
              <details>
                <summary>{t(REASONS[b.reason])} <span class="count">{t("filter.preview.entries", { count: b.entries })}</span></summary>
                <pre>{b.text}</pre>
              </details>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}

    <div class="row save-row">
      <button class="primary" onclick={save} disabled={!canSave}>{saving ? t("filter.saving") : t("filter.save")}</button>
      <Hint name={t("filter.next.title")}><p><strong>{t("filter.next.title")}</strong></p><p>{t("filter.next.steps", { file: savedAs ?? preview?.output_name ?? t("filter.next.fileFallback") })}</p></Hint>
      {#if !folder.can_save}<span class="muted">{t("filter.save.windows")}</span>{/if}
    </div>
    {#if saveNote}<p class:error={saveError} class="note" role={saveError ? "alert" : "status"}>{saveNote}</p>{/if}

    <div class="row"><button onclick={openBlade}>{t("filter.blade.open")}</button> <Hint tip={t("filter.blade.note")} /></div>
  {/if}
</section>

<style>
  .filter {
    margin-bottom: 8px;
  }
  h3 {
    margin: var(--space-3) 0 var(--space-1);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .head h2 {
    margin: 0;
  }
  .ico {
    display: inline-grid;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    padding: 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 6px 0;
    font-size: var(--fs-sm);
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 6px 0;
  }
  .choices button {
    color: var(--text-muted);
    background: none;
    border-color: var(--line);
  }
  .choices button.active {
    color: var(--accent);
    border-color: var(--line-strong);
    background: var(--surface-active);
  }
  .field {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    font-size: var(--fs-sm);
  }
  .field select {
    max-width: 100%;
  }
  .path {
    display: block;
    padding: 4px 6px;
    margin: 4px 0;
    font-size: var(--fs-xs);
    word-break: break-all;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    user-select: text;
  }
  .path.inline {
    display: inline-block;
    flex: 1;
    min-width: 0;
    margin: 0;
  }
  .ok {
    font-size: var(--fs-sm);
    color: var(--accent);
  }
  .warn {
    margin: 4px 0;
    font-size: var(--fs-sm);
    color: var(--accent-2);
  }
  .options,
  .blocks {
    list-style: none;
    margin: 4px 0;
    padding: 0;
    font-size: var(--fs-sm);
  }
  .options li,
  .blocks li {
    margin: 4px 0;
  }
  .count {
    margin-left: 4px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
  }
  summary {
    cursor: pointer;
  }
  pre {
    margin: 4px 0;
    padding: 4px 6px;
    font-family: var(--font-mono);
    font-size: var(--fs-xs);
    white-space: pre-wrap;
    word-break: break-all;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    user-select: text;
  }
  .save-row {
    margin-top: var(--space-3);
  }
</style>
