<script lang="ts">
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
          ? `Update ${status.version} available.`
          : status.status === "up_to_date"
            ? "Up to date."
            : `Check failed: ${status.message}`;
    } catch (e: unknown) {
      result = `Check failed: ${e instanceof Error ? e.message : String(e)}`;
    } finally {
      checking = false;
    }
  }
</script>

<div class="row">
  <span>Version {current ?? "…"}</span>
  <button class="link" onclick={check} disabled={checking}>
    {checking ? "Checking…" : "Check for updates"}
  </button>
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
  .note {
    margin: 2px 0 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .link {
    padding: 1px 6px;
    font: inherit;
    color: var(--accent);
    background: var(--chip-bg);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  .link:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .link:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
