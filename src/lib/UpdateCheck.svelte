<script lang="ts">
  import IconAction from "./ui/IconAction.svelte";
  import { t } from "./i18n/index.svelte";
  // "Check for updates" row of the settings panel (ADR 0003). A found update shows up in the
  // banner, which is where it is installed.
  import { invoke } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
  import type { UpdateStatus } from "./types";

  let current = $state<string | null>(null);
  let checking = $state(false);
  let result = $state<string | null>(null);

  $effect(() => {
    getVersion()
      .then((v) => (current = v))
      .catch(() => {});
  });

  async function check() {
    checking = true;
    result = null;
    try {
      const status = await invoke<UpdateStatus>("check_update");
      result =
        status.status === "available"
          ? t("update.availableCheck", { version: status.version })
          : status.status === "up_to_date"
            ? t("update.upToDateShort")
            : t("update.checkFailed", { message: status.message });
    } catch (e: unknown) {
      result = t("update.checkFailed", { message: e instanceof Error ? e.message : String(e) });
    } finally {
      checking = false;
    }
  }
</script>

<div class="row">
  <span>{t("update.version", { version: current ?? "…" })}</span>
  <IconAction icon="refresh" label={checking ? t("update.checking") : t("update.check")} onclick={check} disabled={checking} />
</div>
{#if result}<p class="note" role="status">{result}</p>{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 6px 0 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
</style>
