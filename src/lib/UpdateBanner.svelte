<script lang="ts">
  import { t } from "./i18n/index.svelte";
  // Update banner (ADR 0003): shown when a check finds a newer version. Nothing is
  // downloaded until the player clicks "Install and restart".
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import type { UpdateStatus } from "./types";

  let version = $state<string | null>(null);
  let note = $state<string | null>(null);
  let installing = $state(false);
  let dismissed = $state(false);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  function onStatus(status: UpdateStatus) {
    // Every event comes from the startup check or one the player asked for (settings or
    // tray), so each one reopens the banner, even for a version dismissed before.
    dismissed = false;
    if (status.status === "available") {
      version = status.version;
      note = null;
    } else if (status.status === "up_to_date") {
      // Only checks the player asked for announce this; a newer check wins.
      version = null;
      note = t("update.upToDate");
    } else {
      // Only checks the player asked for announce errors; a known update stays offered.
      note = t("update.failed", { message: status.message });
    }
  }

  $effect(() => {
    const unlisten = listen<UpdateStatus>("update", (e) => onStatus(e.payload));
    // Catch up with a startup check that finished before we were listening.
    invoke<string | null>("pending_update")
      .then((v) => {
        if (v && !version) onStatus({ status: "available", version: v });
      })
      .catch(() => {});
    return () => {
      unlisten.then((f) => f());
    };
  });

  async function install() {
    installing = true;
    note = null;
    try {
      // On success the app exits and the installer relaunches it.
      await invoke("install_update");
    } catch (e: unknown) {
      note = errorText(e);
    } finally {
      installing = false;
    }
  }
</script>

{#if !dismissed && (version || note)}
  <aside class="update" role="status">
    {#if version}
      <span class="text">{t("update.available", { version })}</span>
      <button class="link" onclick={install} disabled={installing}>
        {installing ? t("update.installing") : t("update.install")}
      </button>
    {/if}
    {#if note}<span class="note">{note}</span>{/if}
    <button class="close" onclick={() => (dismissed = true)} aria-label={t("common.dismiss")} disabled={installing}>×</button>
  </aside>
{/if}

<style>
  .update {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-bottom: 8px;
    padding: 4px 8px;
    font-size: var(--fs-sm);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--chip-bg);
  }
  .close {
    margin-left: auto;
    background: none;
    border: none;
    color: inherit;
    font-size: var(--fs-lg);
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
  }
</style>
