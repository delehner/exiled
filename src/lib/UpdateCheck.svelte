<script lang="ts">
  import LucideIcon from "./ui/LucideIcon.svelte";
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
  <span class="ver">{t("update.version", { version: current ?? "…" })}</span>
  <button type="button" class="x-chip tap" onclick={check} disabled={checking}>
    <LucideIcon name="refresh-cw" size={18} />{checking ? t("update.checking") : t("update.check")}
  </button>
</div>
{#if result}<p class="note" role="status">{result}</p>{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap-3);
    min-height: 52px;
  }
  .ver {
    font-size: var(--fs-label);
    color: var(--text);
  }
  .tap {
    min-height: var(--tap);
  }
  .note {
    font-size: var(--fs-body);
  }
</style>
