<script lang="ts">
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import Hint from "./Hint.svelte";

  // The Build view's two export actions (change build-export). "Copy PoB code" writes the
  // imported code to the clipboard on the click (never a key to the game, nothing read).
  // "Export .build" converts the build for the in-game Build Planner and writes it only where
  // the player confirms the native Save dialog (src-tauri/src/build_export.rs); nothing is
  // sent anywhere.
  let { clickThrough }: { clickThrough: boolean } = $props();

  type Report = {
    passives: number;
    passives_skipped: number;
    gems: number;
    gems_skipped: number;
    granted: number;
    slots: number;
    slots_skipped: number;
    ascendancy_skipped: boolean;
    no_game_data: boolean;
  };
  type Exported = { file_name: string; folder: string; in_planner: boolean; report: Report; data_version: string | null };

  let copied = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | undefined;
  let exporting = $state(false);
  let exported = $state<Exported | null>(null);
  let error = $state<string | null>(null);

  $effect(() => () => clearTimeout(copyTimer));

  // Errors of the backend come as `build-export:<code>` (translated here); the Save dialog's own
  // errors pass through as they are.
  const CODES = ["no_build", "clipboard_busy", "copy_failed", "bad_code", "no_tree", "no_passives", "no_documents", "no_folder", "open_failed"] as const;
  type Code = (typeof CODES)[number];
  function errorText(e: unknown): string {
    const text = String(e);
    const code = text.startsWith("build-export:") ? text.slice("build-export:".length) : "";
    return (CODES as readonly string[]).includes(code) ? t(`build.export.error.${code as Code}`) : text;
  }

  async function copyCode() {
    error = null;
    try {
      await invoke("copy_build_code");
      copied = true;
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = false), 2000);
    } catch (e: unknown) {
      error = errorText(e);
    }
  }

  async function exportFile() {
    if (exporting) return;
    exporting = true;
    error = null;
    exported = null;
    try {
      exported = await invoke<Exported | null>("export_build_file");
    } catch (e: unknown) {
      error = errorText(e);
    } finally {
      exporting = false;
    }
  }

  async function openFolder() {
    try {
      await invoke("open_build_export_folder");
    } catch (e: unknown) {
      error = errorText(e);
    }
  }

  const skipped = $derived(
    exported
      ? exported.report.passives_skipped +
          exported.report.gems_skipped +
          exported.report.slots_skipped +
          (exported.report.ascendancy_skipped ? 1 : 0)
      : 0,
  );
</script>

<div class="export" role="group" aria-label={t("build.export.group")}>
  <button type="button" class="x-chip" onclick={copyCode} disabled={clickThrough} title={t("build.export.copyTip")}><LucideIcon name="copy" size={18} />{t("build.export.copy")}</button>
  {#if copied}<span class="ok" role="status">{t("build.export.copied")}</span>{/if}
  <button type="button" class="x-chip" onclick={exportFile} disabled={clickThrough || exporting} title={t("build.export.fileTip")}
    ><LucideIcon name="arrow-down-to-line" size={18} />{exporting ? t("build.export.exporting") : t("build.export.file")}</button
  >
</div>
{#if exported}
  <div class="note" role="status">
    <p>{t("build.export.saved", { file: exported.file_name, folder: exported.folder })}</p>
    <p>
      {#if exported.in_planner}{t("build.export.inPlanner")}{/if}
      <button type="button" class="link" onclick={openFolder}>{t("build.export.openFolder")}</button>
      <Hint tip={t("build.export.upload")} />
    </p>
    {#if exported.report.no_game_data}
      <p>{t("build.export.noData")}</p>
    {:else if skipped > 0}
      <p>{t("build.export.skipped", { count: skipped })}</p>
    {/if}
  </div>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
  .export {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-block: var(--space-2);
  }
  .export .x-chip {
    min-height: var(--tap);
  }
  .ok {
    color: var(--good);
    font-size: var(--fs-body);
  }
  .note p {
    margin: 0 0 var(--space-1);
    overflow-wrap: anywhere;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
  }
</style>
