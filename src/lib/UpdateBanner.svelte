<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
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
  <!-- A card row like the undo toast: icon, what, one chip, close. -->
  <aside class="x-card update" role="status">
    <LucideIcon name={version ? "download" : "info"} size={22} />
    <span class="text">
      {#if version}<span>{t("update.available", { version })}</span>{/if}
      {#if note}<span class="note">{note}</span>{/if}
    </span>
    {#if version}
      <button type="button" class="x-chip go" onclick={install} disabled={installing} title={t("update.install")}>
        <LucideIcon name="arrow-down-to-line" size={18} />{installing ? t("update.installing") : t("update.install.short")}
      </button>
    {/if}
    <button type="button" class="close" onclick={() => (dismissed = true)} aria-label={t("common.dismiss")} title={t("common.dismiss")} disabled={installing}>
      <LucideIcon name="x" size={18} />
    </button>
  </aside>
{/if}

<style>
  .update {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    margin-bottom: var(--gap-3);
    padding: 6px 6px 6px var(--gap-3);
    border-color: var(--primary);
  }
  .update > :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    font-size: var(--fs-body);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .note {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .go {
    flex: none;
    min-height: var(--tap);
  }
  .close {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
  }
</style>
