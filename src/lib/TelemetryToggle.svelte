<script lang="ts">
  import IconAction from "./ui/IconAction.svelte";
  import Hint from "./Hint.svelte";
  import { formatDate, t } from "./i18n/index.svelte";
  // Opt-in crafting telemetry (issue #68): the visible toggle, the terms screen and, in the
  // settings, the status and the deletion request. Off by default. Turning it on always
  // goes through the terms screen; turning it off is immediate.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { TelemetryAuditView, TelemetryStatus } from "./types";
  import type { TelemetryDataType } from "./domain";
  import TelemetryTerms from "./TelemetryTerms.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";

  interface Props {
    /** Settings view: status, last upload, where crafting odds come from, deletion. */
    detailed?: boolean;
    /**
     * The first-run question (change overlay-ia-personagem-hub): telemetry is no longer in every
     * screen's footer. Shown once, while it is off, until the player reads the terms or says "not
     * now" (remembered on this machine); turning it on still goes through the terms.
     */
    prompt?: boolean;
  }

  let { detailed = false, prompt = false }: Props = $props();

  const ASKED_KEY = "exiled.telemetry.asked";
  // svelte-ignore state_referenced_locally
  let asked = $state(prompt ? readAsked() : true);
  function readAsked(): boolean {
    try {
      return globalThis.localStorage?.getItem(ASKED_KEY) === "1";
    } catch {
      return true;
    }
  }
  function markAsked() {
    asked = true;
    try {
      globalThis.localStorage?.setItem(ASKED_KEY, "1");
    } catch {
      // Private storage off: the question just comes back next run.
    }
  }

  let status = $state<TelemetryStatus | null>(null);
  let termsOpen = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let deleted = $state(false);
  let dataOpen = $state(false);
  let audit = $state<TelemetryAuditView | null>(null);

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

  async function accept(dataTypes: TelemetryDataType[]) {
    if (!status) return;
    if (await run("accept_telemetry_terms", { version: status.terms_version, dataTypes })) {
      termsOpen = false;
      if (prompt) markAsked();
    }
  }

  async function loadLines() {
    try {
      audit = await invoke<TelemetryAuditView | null>("get_telemetry_events");
    } catch (e: unknown) {
      error = errorText(e);
    }
  }

  async function toggleData() {
    dataOpen = !dataOpen;
    if (dataOpen) await loadLines();
  }

  const typeNames = $derived(
    (status?.data_types ?? [])
      .map((k) => t(`telemetry.type.${k}` as const))
      .join(", "),
  );

  async function requestDeletion() {
    deleted = false;
    if (await run("request_telemetry_deletion")) deleted = true;
  }

  const originText: Record<string, string> = $derived({
    uniform: t("telemetry.origin.uniform"),
    data: t("telemetry.origin.data"),
    local: t("telemetry.origin.local"),
    server: t("telemetry.origin.server"),
  });
</script>

{#if prompt}
  {#if status && !asked && !on}
    <section class="x-card ask" aria-labelledby="telemetry-ask" data-testid="telemetry-question">
      <p id="telemetry-ask" class="q"><LucideIcon name="shield-check" size={22} /><span>{t("char.telemetry.ask")}</span></p>
      <p class="btns">
        <button type="button" class="x-chip" disabled={busy} onclick={() => (termsOpen = true)}><LucideIcon name="file-text" size={18} />{t("char.telemetry.terms")}</button>
        <button type="button" class="x-chip" onclick={markAsked}>{t("char.telemetry.notNow")}</button>
      </p>
      {#if termsOpen}
        <TelemetryTerms
          version={status.terms_version}
          offered={status.offered_data_types}
          granted={[]}
          installId={status.install_id}
          canDelete={status.has_install_id}
          {busy}
          onaccept={accept}
          ondecline={() => {
            termsOpen = false;
            markAsked();
          }}
          ondelete={requestDeletion}
        />
      {/if}
      {#if error}<p class="warn" role="alert">{error}</p>{/if}
    </section>
  {/if}
{:else}
<div class="telemetry" class:detailed>
  <label class="toggle">
    <input type="checkbox" checked={on} disabled={busy || !status} onchange={onToggle} />
    {t("telemetry.toggle")}
  </label>
  <p class="hint">{t("telemetry.disclosure.short")} <Hint tip={t("telemetry.disclosure")} name={t("common.moreInfo")} /></p>
  {#if needsConsent}
    <p class="hint">
      {t("telemetry.termsChanged")}
      <button class="link" onclick={() => (termsOpen = true)}>{t("telemetry.readTerms")}</button>
    </p>
  {/if}

  {#if termsOpen && status}
    <TelemetryTerms
      version={status.terms_version}
      offered={status.offered_data_types}
      granted={status.state === "on" ? status.data_types : []}
      installId={status.install_id}
      canDelete={status.has_install_id}
      {busy}
      onaccept={accept}
      ondecline={() => (termsOpen = false)}
      ondelete={requestDeletion}
    />
  {/if}

  {#if detailed && status}
    <p class="hint">
      {#if on}
        {t("telemetry.onSince", { date: status.accepted_at ? formatDate(status.accepted_at) : "?", version: status.terms_version })}
        {#if status.last_sent_at}{t("telemetry.lastSent", { date: formatDate(status.last_sent_at, { dateStyle: "medium", timeStyle: "short" }) })}{/if}
        {t("telemetry.types", { types: typeNames })}
        {#if status.queued}{t("telemetry.queued", { count: status.queued })}{/if}
        {#if status.queued_events}{t("telemetry.queuedEvents", { count: status.queued_events })}{/if}
      {:else}
        {t("telemetry.off")}
      {/if}
      {t("telemetry.odds", { origin: originText[status.weights_origin] ?? status.weights_origin })}
    </p>
    {#if status.last_error}<p class="hint warn">{status.last_error}</p>{/if}
    {#if on}
      <button class="link" disabled={busy} onclick={() => (termsOpen = true)}>{t("telemetry.change")}</button>
      <button class="link" aria-expanded={dataOpen} onclick={toggleData}>
        {dataOpen ? t("telemetry.hideData") : t("telemetry.viewData")}
      </button>
    {/if}
    {#if dataOpen && on}
      <section class="data" aria-label={t("telemetry.viewData")}>
        <Hint tip={t("telemetry.dataIntro")} />
        <IconAction icon="refresh" label={t("telemetry.dataRefresh")} onclick={loadLines} />
        {#if audit}
          <p class="hint">{t("telemetry.dataEnvelope")}</p>
          <code class="envelope">{audit.envelope}</code>
        {/if}
        {#if !audit || audit.lines.length === 0}
          <p class="hint">{t("telemetry.dataEmpty")}</p>
        {:else}
          <p class="hint">{audit.lines.length < audit.total ? t("telemetry.dataShown", { shown: audit.lines.length, total: audit.total }) : t("telemetry.queuedEvents", { count: audit.total })}</p>
          <ul class="lines">
            {#each audit.lines as line, i (i)}
              <li>
                <span class="kind">{t(`telemetry.kind.${line.kind}` as const)}</span>
                {#if line.at}<time datetime={new Date(line.at * 1000).toISOString()}>{formatDate(new Date(line.at * 1000).toISOString(), { timeStyle: "medium" })}</time>{/if}
                <code>{line.json}</code>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}
    {#if status.has_install_id}
      <button class="link" disabled={busy} onclick={requestDeletion}>{t("telemetry.delete")}</button>
    {/if}
    {#if deleted}<p class="hint">{t("telemetry.deleted")}</p>{/if}
  {/if}
  {#if error}<p class="hint warn" role="alert">{error}</p>{/if}
</div>
{/if}

<style>
  .ask {
    margin: var(--gap-4) 0 0;
  }
  .q {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
    font-size: var(--fs-body);
    color: var(--text);
  }
  .q :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .btns {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
    margin: 0;
  }
  .btns .x-chip {
    min-height: var(--tap);
  }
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
  .data {
    margin: 4px 0;
  }
  .envelope {
    display: block;
    font-family: var(--mono, ui-monospace, monospace);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .lines {
    margin: 4px 0;
    padding: 0;
    list-style: none;
    max-height: 40vh;
    overflow-y: auto;
    user-select: text;
  }
  .lines li {
    padding: 3px 0;
    border-top: 1px solid var(--line);
  }
  .lines code {
    display: block;
    font-family: var(--mono, ui-monospace, monospace);
    overflow-wrap: anywhere;
    color: var(--text);
  }
  .kind {
    margin-right: 6px;
    color: var(--accent);
    text-transform: uppercase;
    font-size: var(--fs-xs);
  }
</style>
