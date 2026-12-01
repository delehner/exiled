<script lang="ts">
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import type { TelemetryDataType } from "./domain";
  // The telemetry terms screen (issue #68, change `usage-telemetry`). Shown every time telemetry
  // is turned on or changed. One toggle per kind of data, all off by default; accepting needs at
  // least one. Changing what is collected means a new `domain::telemetry::TERMS_VERSION` and new
  // text here; the same text is in docs/telemetry.md and on the site's privacy page.

  interface Props {
    version: number;
    /** The toggles, in order (the app's `OFFERED_DATA_TYPES`). */
    offered: TelemetryDataType[];
    /** Toggles already on (only when the current terms were accepted before). */
    granted?: TelemetryDataType[];
    /** The pseudonymous installation ID the server will know this installation by. */
    installId: string | null;
    /** An id was saved earlier, so a deletion request has something to delete. */
    canDelete?: boolean;
    busy?: boolean;
    onaccept: (types: TelemetryDataType[]) => void;
    ondecline: () => void;
    ondelete?: () => void;
  }

  let { version, offered, granted = [], installId, canDelete = false, busy = false, onaccept, ondecline, ondelete }: Props = $props();

  const KINDS: Record<TelemetryDataType, { title: MessageKey; text: MessageKey }> = {
    crafting_outcomes: { title: "terms.craft.title", text: "terms.craft.text" },
    app_usage: { title: "terms.usage.title", text: "terms.usage.text" },
    gameplay: { title: "terms.gameplay.title", text: "terms.gameplay.text" },
  };

  // Everything off unless the player already accepted these terms and is changing the choice.
  let chosen = $state<TelemetryDataType[]>(untrack(() => [...granted]));
  let copied = $state(false);
  let copyError = $state<string | null>(null);

  const anyChosen = $derived(chosen.length > 0);

  function toggle(kind: TelemetryDataType, on: boolean) {
    chosen = on ? [...chosen.filter((k) => k !== kind), kind] : chosen.filter((k) => k !== kind);
  }

  async function copyId() {
    copyError = null;
    try {
      await invoke("copy_telemetry_id");
      copied = true;
      setTimeout(() => (copied = false), 3000);
    } catch (e) {
      copyError = String(e);
    }
  }
</script>

<div class="terms" role="dialog" aria-modal="false" aria-labelledby="telemetry-terms-title">
  <h3 id="telemetry-terms-title">{t("terms.title", { version })}</h3>
  <p class="intro">{t("terms.intro")}</p>
  <p class="disclosure">{t("telemetry.disclosure")}</p>

  <h4>{t("terms.collected")}</h4>
  <ul class="kinds">
    {#each offered as kind (kind)}
      <li>
        <label class="kind">
          <input
            type="checkbox"
            checked={chosen.includes(kind)}
            disabled={busy}
            onchange={(e) => toggle(kind, e.currentTarget.checked)}
          />
          <span class="kind-title">{t(KINDS[kind].title)}</span>
        </label>
        <p class="kind-text">{t(KINDS[kind].text)}</p>
      </li>
    {/each}
  </ul>
  <p>{t("terms.collected.install")}</p>

  <h4>{t("terms.never")}</h4>
  <p>{t("terms.never.text")}</p>

  <h4>{t("terms.why")}</h4>
  <p>{t("terms.why.text")}</p>

  <h4>{t("terms.where")}</h4>
  <p>{t("terms.where.text")}</p>

  <h4>{t("terms.off")}</h4>
  <p>{t("terms.off.text")}</p>

  {#if installId}
    <h4 id="telemetry-id-label">{t("terms.id.label")}</h4>
    <div class="id-row">
      <code class="id" aria-labelledby="telemetry-id-label">{installId}</code>
      <button disabled={busy} onclick={copyId}>{copied ? t("terms.id.copied") : t("terms.id.copy")}</button>
    </div>
    <p class="note">{t("terms.id.note")}</p>
    {#if copyError}<p class="warn" role="alert">{copyError}</p>{/if}
    {#if canDelete && ondelete}
      <button class="link" disabled={busy} onclick={ondelete}>{t("telemetry.delete")}</button>
    {/if}
  {/if}

  <h4>{t("terms.without")}</h4>
  <p>{t("terms.without.text")}</p>

  {#if !anyChosen}<p class="note" id="telemetry-pick">{t("terms.pickOne")}</p>{/if}
  <div class="actions">
    <button class="accept" disabled={busy || !anyChosen} aria-describedby={anyChosen ? undefined : "telemetry-pick"} onclick={() => onaccept([...chosen])}>
      {t("terms.accept")}
    </button>
    <button disabled={busy} onclick={ondecline}>{t("terms.decline")}</button>
  </div>
</div>

<style>
  .terms {
    margin: 6px 0;
    padding: 8px 10px;
    max-height: 60vh;
    overflow-y: auto;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    font-size: var(--fs-sm);
    user-select: text;
  }
  p,
  ul {
    margin: 0;
  }
  .kinds {
    padding: 0;
    list-style: none;
  }
  .kinds li {
    margin: 0 0 8px;
  }
  .kind {
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    font-weight: 600;
  }
  .kind-text {
    margin: 2px 0 0 22px;
    color: var(--text-muted);
  }
  .disclosure {
    margin: 4px 0;
    padding: 4px 6px;
    border-left: 2px solid var(--accent);
    color: var(--text);
  }
  .note {
    color: var(--text-muted);
    margin: 4px 0;
  }
  .warn {
    color: var(--warn);
  }
  .id-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }
  .id {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: var(--fs-xs);
    overflow-wrap: anywhere;
  }
  .actions {
    position: sticky;
    bottom: -8px;
    display: flex;
    gap: 8px;
    margin: 10px -10px -8px;
    padding: 8px 10px;
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
  .accept {
    color: var(--accent);
  }
</style>
