<script lang="ts">
  import NumberField from "./ui/NumberField.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Row from "./settings/Row.svelte";
  import Toggle from "./settings/Toggle.svelte";
  import Hint from "./Hint.svelte";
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

  /** The on/off choices of "what exiled adds", in their order on screen. */
  const OPTIONS = [
    { key: "highlight_bases", label: "filter.option.bases" },
    { key: "highlight_classes", label: "filter.option.classes" },
    { key: "price_tiers", label: "filter.option.prices" },
    { key: "min_item_level", label: "filter.option.itemLevel" },
    { key: "color_blind", label: "filter.option.colorBlind" },
    { key: "hide_useless", label: "filter.option.hide" },
  ] as const satisfies readonly { key: keyof FilterOptions; label: MessageKey }[];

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

{#snippet hideNote()}{t("filter.option.hideNote")}{/snippet}

<section class="filter" aria-labelledby="filter-title">
  <div class="head">
    <IconAction icon="back" label={t("filter.back")} onclick={back} />
    <h2 id="filter-title" class="x-title">{t("filter.title")}</h2>
    <Hint tip={t("filter.intro")} />
  </div>
  {#if error}<p class="msg error" role="alert"><LucideIcon name="triangle-alert" size={18} />{error}</p>{/if}

  {#if !folder}
    <p class="muted">{t("common.loading")}</p>
  {:else}
    <h3 class="x-cap">{t("filter.folder.title")}</h3>
    {#if !folder.confirmed}
      <p class="muted">{t("filter.folder.prompt")}</p>
      {#if folder.proposed}<div class="frow"><LucideIcon name="folder" size={22} /><code class="path">{folder.proposed}</code></div>{/if}
      {#if !folder.proposed_exists}<p class="msg warn"><LucideIcon name="triangle-alert" size={18} />{t("filter.folder.notFound")}</p>{/if}
      <div class="acts">
        <button type="button" class="x-chip tap" onclick={() => chooseFolder("proposed")} disabled={!folder.proposed_exists}
          ><LucideIcon name="check" size={18} />{t("filter.folder.use")}</button
        >
        <button type="button" class="x-chip tap" onclick={() => chooseFolder("pick")} disabled={!folder.can_save}
          ><LucideIcon name="folder" size={18} />{t("filter.folder.pick")}</button
        >
      </div>
    {:else}
      <div class="frow">
        <LucideIcon name="folder" size={22} />
        <code class="path" title={t("filter.folder.reading", { folder: folder.confirmed })}>{folder.confirmed}</code>
        <IconAction icon="folder" label={t("filter.folder.change")} onclick={() => chooseFolder("pick")} disabled={!folder.can_save} />
      </div>
      {#if !folder.confirmed_exists}<p class="msg error" role="alert"><LucideIcon name="triangle-alert" size={18} />{t("filter.folder.missing")}</p>{/if}
    {/if}

    <h3 class="x-cap">{t("filter.source.title")}</h3>
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="x-seg choices" role="radiogroup" aria-label={t("filter.source.title")} onkeydown={onRadioKey}>
      <button type="button" role="radio" data-kind="own" tabindex={sourceKind === "own" ? 0 : -1} aria-checked={sourceKind === "own"} class:active={sourceKind === "own"} onclick={() => (sourceKind = "own")}
        ><LucideIcon name="file-text" size={18} />{t("filter.source.own")}</button
      >
      <button
        type="button"
        role="radio"
        data-kind="neversink"
        tabindex={sourceKind === "neversink" ? 0 : -1}
        aria-checked={sourceKind === "neversink"}
        class:active={sourceKind === "neversink"}
        onclick={() => (sourceKind = "neversink")}><LucideIcon name="download" size={18} />{t("filter.source.neversink")}</button
      >
    </div>

    {#if sourceKind === "own"}
      {#if files.length}
        <Row label={t("filter.own.pick")} labelFor="filter-own">
          <select id="filter-own" bind:value={ownName}>
            {#each files as f (f.name)}
              <option value={f.name} disabled={f.too_large}>{f.name}{f.too_large ? ` (${t("filter.own.tooLarge")})` : ""}</option>
            {/each}
          </select>
        </Row>
      {:else if folder.confirmed}
        <p class="muted">{t("filter.own.none")}</p>
      {/if}
    {:else if neversink}
      <Row label={t("filter.neversink.strictness")} labelFor="filter-strictness">
        {#snippet more()}{t("filter.neversink.note", { version: neversink?.version ?? "", license: neversink?.license ?? "" })}{/snippet}
        <select id="filter-strictness" bind:value={strictness}>
          {#each STRICTNESS as key, i (i)}<option value={i}>{t(key)}</option>{/each}
        </select>
      </Row>
      <div class="acts">
        {#if ready}
          <span class="x-badge good"><LucideIcon name="circle-check" size={16} />{t("filter.neversink.ready")}</span>
        {:else}
          <button type="button" class="x-chip tap" onclick={download} disabled={downloading}
            ><LucideIcon name="download" size={18} />{downloading ? t("filter.neversink.downloading") : t("filter.neversink.download")}</button
          >
        {/if}
      </div>
    {/if}

    <h3 class="x-cap">{t("filter.options.title")}</h3>
    {#if preview}
      <p class="muted">
        {#if preview.generated.build_classes.length}
          {t("filter.build.uses", { classes: preview.generated.build_classes.join(", ") })}
        {:else}
          {t("filter.build.none")}
        {/if}
      </p>
    {/if}
    {#each OPTIONS as o (o.key)}
      <Row label={t(o.label)} labelFor="filter-opt-{o.key}" more={o.key === "hide_useless" ? hideNote : undefined}>
        <Toggle id="filter-opt-{o.key}" checked={options[o.key]} onchange={(on) => (options[o.key] = on)} />
      </Row>
    {/each}
    {#if options.hide_useless}
      <Row label={t("filter.option.hideLevel")} labelFor="filter-hide-level" sub>
        <NumberField id="filter-hide-level" min={1} max={100} empty="previous" size={3} bind:value={() => options.hide_from_area_level, (v) => (options.hide_from_area_level = v ?? options.hide_from_area_level)} />
      </Row>
    {/if}

    <div class="h3row">
      <h3 class="x-cap">{t("filter.preview.title")}</h3>
      {#if preview?.base || (preview?.price_league && preview.generated.thresholds)}
        <Hint name={t("filter.preview.title")}>
          {#if preview.base}<p>{t("filter.preview.baseNote")}</p>{/if}
          {#if preview.price_league && preview.generated.thresholds}<p>{t("filter.prices.note", { league: preview.price_league })}</p>{/if}
        </Hint>
      {/if}
    </div>
    {#if previewError}<p class="msg error" role="alert"><LucideIcon name="triangle-alert" size={18} />{previewError}</p>{/if}
    {#if preview}
      {#if preview.needs_download}
        <p class="msg warn"><LucideIcon name="download" size={18} />{t("filter.preview.needsDownload")}</p>
      {/if}
      {#if preview.base}
        <p class="muted">
          {t("filter.preview.base", { name: preview.base.name, shows: preview.base.info.shows, hides: preview.base.info.hides })}
        </p>
      {/if}
      {#if preview.output_name}<p class="muted file"><LucideIcon name="file-text" size={16} />{t("filter.preview.file", { file: preview.output_name })}</p>{/if}
      {#each preview.generated.warnings as w}<p class="msg warn" role="alert"><LucideIcon name="triangle-alert" size={18} />{warningText(w)}</p>{/each}
      {#if !preview.generated.blocks.length}
        <p class="muted">{t("filter.preview.empty")}</p>
      {:else}
        <ul class="blocks">
          {#each preview.generated.blocks as b, i (i)}
            <li>
              <details>
                <summary
                  ><LucideIcon name="chevron-right" size={18} /><span class="reason">{t(REASONS[b.reason])}</span>
                  <span class="x-badge count">{t("filter.preview.entries", { count: b.entries })}</span></summary
                >
                <pre>{b.text}</pre>
              </details>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}

    {#if saveNote}<p class="msg" class:error={saveError} class:good={!saveError} role={saveError ? "alert" : "status"}
        ><LucideIcon name={saveError ? "triangle-alert" : "circle-check"} size={18} />{saveNote}</p
      >{/if}
    <div class="save-row">
      <button type="button" class="x-btn" onclick={save} disabled={!canSave}><LucideIcon name="save" size={22} />{saving ? t("filter.saving") : t("filter.save")}</button>
      <Hint name={t("filter.next.title")}><p><strong>{t("filter.next.title")}</strong></p><p>{t("filter.next.steps", { file: savedAs ?? preview?.output_name ?? t("filter.next.fileFallback") })}</p></Hint>
    </div>
    {#if !folder.can_save}<p class="muted">{t("filter.save.windows")}</p>{/if}

    <div class="acts">
      <button type="button" class="x-chip tap" onclick={openBlade}><LucideIcon name="external-link" size={18} />{t("filter.blade.open")}</button>
      <Hint tip={t("filter.blade.note")} />
    </div>
  {/if}
</section>

<style>
  .filter {
    margin-bottom: var(--gap-2);
    font-size: var(--fs-body);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin-bottom: var(--gap-2);
  }
  .head h2 {
    margin: 0;
  }
  h3 {
    margin: var(--gap-4) 0 var(--gap-2);
    padding: 0;
    font-weight: 400;
    background: none;
  }
  .h3row {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-4) 0 var(--gap-2);
  }
  .h3row h3 {
    margin: 0;
  }
  p {
    margin: var(--gap-1) 0;
  }
  .muted {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }
  .file {
    display: flex;
    align-items: center;
    gap: var(--gap-1);
  }
  .msg {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .msg :global(.lucide) {
    margin-top: 3px;
  }
  .msg.warn {
    color: var(--amber);
  }
  .msg.error {
    color: var(--red);
  }
  .msg.good {
    color: var(--good);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-2) 0;
  }
  .tap {
    min-height: var(--tap);
  }
  .frow {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
    color: var(--primary-strong);
    border-bottom: 1px solid var(--line-soft);
  }
  .path {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-secondary);
    color: var(--text-2);
    word-break: break-all;
    background: none;
    user-select: text;
  }
  /* The source: a segmented control with radio semantics. */
  .choices {
    margin: 0 0 var(--gap-2);
  }
  .choices > button {
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
  }
  .choices > button.active {
    color: var(--btn-ink);
    background: var(--btn-bg);
  }
  .blocks {
    display: grid;
    gap: var(--gap-2);
    list-style: none;
    margin: var(--gap-2) 0;
    padding: 0;
  }
  .blocks details {
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  .blocks summary {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--tap);
    padding: 0 var(--gap-3);
    font-size: var(--fs-body);
    list-style: none;
    cursor: pointer;
  }
  .blocks summary::-webkit-details-marker {
    display: none;
  }
  .blocks summary :global(.lucide) {
    flex: none;
    color: var(--primary);
    transition: transform var(--dur) ease;
  }
  .blocks details[open] summary :global(.lucide) {
    transform: rotate(90deg);
  }
  .reason {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .count {
    flex: none;
  }
  pre {
    margin: 0 var(--gap-3) var(--gap-3);
    padding: var(--gap-2);
    font-family: var(--font-mono);
    font-size: var(--fs-secondary);
    white-space: pre-wrap;
    word-break: break-all;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    user-select: text;
  }
  .save-row {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin-top: var(--gap-4);
  }
</style>
