<script lang="ts">
  // Opt-in crafting telemetry (issue #68): the visible toggle, the terms screen and, in the
  // settings, the status and the deletion request. Off by default. Turning it on always
  // goes through the terms screen; turning it off is immediate.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { TelemetryStatus } from "./types";
  import TelemetryTerms from "./TelemetryTerms.svelte";

  interface Props {
    /** Settings view: status, last upload, where crafting odds come from, deletion. */
    detailed?: boolean;
  }

  let { detailed = false }: Props = $props();

  let status = $state<TelemetryStatus | null>(null);
  let termsOpen = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let deleted = $state(false);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    const unlisten = listen<TelemetryStatus>("telemetry-status", (e) => (status = e.payload));
    invoke<TelemetryStatus>("get_telemetry")
      .then((s) => (status = s))
      .catch((e) => console.warn("could not read the telemetry status", e));
    return () => {
      unlisten.then((f) => f());
    };
  });

  const on = $derived(status?.state === "on");
  const needsConsent = $derived(status?.state === "needs_consent");

  async function run(command: string, args: Record<string, unknown> = {}) {
    busy = true;
    error = null;
    try {
      status = await invoke<TelemetryStatus>(command, args);
      return true;
    } catch (e: unknown) {
      error = errorText(e);
      return false;
    } finally {
      busy = false;
    }
  }

  function onToggle(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (on) {
      void run("turn_off_telemetry");
    } else {
      // Never on from the checkbox itself: only after the terms are accepted.
      input.checked = false;
      termsOpen = true;
    }
  }

  async function accept() {
    if (!status) return;
    if (await run("accept_telemetry_terms", { version: status.terms_version })) termsOpen = false;
  }

  async function requestDeletion() {
    deleted = false;
    if (await run("request_telemetry_deletion")) deleted = true;
  }

  const originText: Record<string, string> = {
    uniform: "uniform (no data yet)",
    data: "game data",
    local: "learned on this computer from your own checks",
    server: "combined data of players who share it",
  };
</script>

<div class="telemetry" class:detailed>
  <label class="toggle">
    <input type="checkbox" checked={on} disabled={busy || !status} onchange={onToggle} />
    Share anonymous item data to improve crafting odds
  </label>
  {#if needsConsent}
    <p class="hint">
      The telemetry terms changed, so nothing is sent.
      <button class="link" onclick={() => (termsOpen = true)}>Read the new terms</button>
    </p>
  {/if}

  {#if termsOpen && status}
    <TelemetryTerms version={status.terms_version} {busy} onaccept={accept} ondecline={() => (termsOpen = false)} />
  {/if}

  {#if detailed && status}
    <p class="hint">
      {#if on}
        On since {status.accepted_at ?? "?"} (terms version {status.terms_version}).
        {#if status.last_sent_at}Last sent {status.last_sent_at}.{/if}
        {#if status.queued}{status.queued} waiting to be sent.{/if}
      {:else}
        Off. exiled uses only data on this computer.
      {/if}
      Crafting odds: {originText[status.weights_origin] ?? status.weights_origin}.
    </p>
    {#if status.last_error}<p class="hint warn">{status.last_error}</p>{/if}
    {#if status.has_install_id}
      <button class="link" disabled={busy} onclick={requestDeletion}>Delete my shared data</button>
    {/if}
    {#if deleted}<p class="hint">Deletion requested. Telemetry is off and this installation's id is forgotten.</p>{/if}
  {/if}
  {#if error}<p class="hint warn" role="alert">{error}</p>{/if}
</div>

<style>
  .telemetry {
    margin: 8px 0 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }
  .detailed .toggle {
    font-size: var(--fs-md);
    color: var(--text);
  }
  .hint {
    margin: 4px 0;
  }
  .warn {
    color: var(--warn);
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
</style>
