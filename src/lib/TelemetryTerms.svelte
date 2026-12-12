<script lang="ts">
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import type { TelemetryDataType } from "./domain";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { LucideName } from "./ui/lucide";
  import Toggle from "./settings/Toggle.svelte";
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

  const KINDS: Record<TelemetryDataType, { title: MessageKey; short: MessageKey; text: MessageKey; icon: LucideName }> = {
    crafting_outcomes: { title: "terms.craft.title", short: "terms.craft.short", text: "terms.craft.text", icon: "hammer" },
    app_usage: { title: "terms.usage.title", short: "terms.usage.short", text: "terms.usage.text", icon: "mouse-pointer-2" },
    gameplay: { title: "terms.gameplay.title", short: "terms.gameplay.short", text: "terms.gameplay.text", icon: "gamepad-2" },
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
  <h3 id="telemetry-terms-title" class="x-cap">{t("terms.title", { version })}</h3>
  <p class="intro">{t("telemetry.disclosure.short")}</p>

  <!-- One row per kind of data, off by default (spec usage-telemetry): icon, name, one line,
       the switch. The full terms are one click away, below. -->
  <ul class="kinds" aria-label={t("terms.collected")}>
    {#each offered as kind (kind)}
      <li>
        <span class="ico"><LucideIcon name={KINDS[kind].icon} size={22} /></span>
        <label class="lbl" for="tt-{kind}">
          <span class="kt">{t(KINDS[kind].title)}</span>
          <span class="ks">{t(KINDS[kind].short)}</span>
        </label>
        <Toggle id="tt-{kind}" checked={chosen.includes(kind)} disabled={busy} onchange={(on) => toggle(kind, on)} />
      </li>
    {/each}
  </ul>

  <details class="full">
    <summary class="x-chip"><LucideIcon name="file-text" size={18} />{t("terms.read")}<LucideIcon name="chevron-down" size={16} /></summary>
    <div class="body">
      <p>{t("terms.intro")}</p>
      <p class="disclosure">{t("telemetry.disclosure")}</p>
      <h4>{t("terms.collected")}</h4>
      {#each offered as kind (kind)}
        <p><b>{t(KINDS[kind].title)}</b>: {t(KINDS[kind].text)}</p>
      {/each}
      <p>{t("terms.collected.install")}</p>
      <h4>{t("terms.never")}</h4>
      <p>{t("terms.never.text")}</p>
      <h4>{t("terms.why")}</h4>
      <p>{t("terms.why.text")}</p>
      <h4>{t("terms.where")}</h4>
      <p>{t("terms.where.text")}</p>
      <h4>{t("terms.off")}</h4>
      <p>{t("terms.off.text")}</p>
      <h4>{t("terms.without")}</h4>
      <p>{t("terms.without.text")}</p>
    </div>
  </details>

  {#if installId}
    <div class="id-row">
      <span class="ico"><LucideIcon name="key-round" size={22} /></span>
      <span class="lbl">
        <span class="kt" id="telemetry-id-label">{t("terms.id.label")}</span>
        <code class="id" aria-labelledby="telemetry-id-label">{installId}</code>
      </span>
      <button type="button" class="x-chip tap" disabled={busy} onclick={copyId}><LucideIcon name={copied ? "check" : "copy"} size={18} />{copied ? t("terms.id.copied") : t("terms.id.copy")}</button>
    </div>
    <p class="note">{t("terms.id.note")}</p>
    {#if copyError}<p class="warn" role="alert">{copyError}</p>{/if}
    {#if canDelete && ondelete}
      <button type="button" class="x-chip tap del" disabled={busy} onclick={ondelete}><LucideIcon name="trash-2" size={18} />{t("telemetry.delete")}</button>
    {/if}
  {/if}

  {#if !anyChosen}<p class="note" id="telemetry-pick">{t("terms.pickOne")}</p>{/if}
  <div class="actions">
    <button type="button" class="x-btn" disabled={busy || !anyChosen} aria-describedby={anyChosen ? undefined : "telemetry-pick"} onclick={() => onaccept([...chosen])}>
      <LucideIcon name="check" size={20} />{t("terms.accept")}
    </button>
    <button type="button" class="x-chip tap" disabled={busy} onclick={ondecline}>{t("terms.decline")}</button>
  </div>
</div>

<style>
  .terms {
    display: grid;
    gap: var(--gap-3);
    margin: var(--gap-3) 0 0;
    padding: var(--gap-3) var(--gap-4);
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    font-size: var(--fs-body);
    user-select: text;
  }
  h3.x-cap {
    margin: 0;
    padding: 0;
    background: none;
  }
  p,
  ul {
    margin: 0;
  }
  .intro,
  .note {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .kinds {
    padding: 0;
    list-style: none;
  }
  .kinds li,
  .id-row {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
    padding: var(--gap-1) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .ico {
    flex: none;
    display: inline-grid;
    color: var(--primary-strong);
  }
  .lbl {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    cursor: pointer;
  }
  .kt {
    font-size: var(--fs-label);
    color: var(--text);
  }
  .ks {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .full summary {
    display: inline-flex;
    min-height: var(--tap);
    cursor: pointer;
    list-style: none;
  }
  .full summary::-webkit-details-marker {
    display: none;
  }
  .full summary > :global(svg:last-child) {
    color: var(--text-muted);
    transition: transform var(--dur) ease;
  }
  .full[open] summary > :global(svg:last-child) {
    transform: rotate(180deg);
  }
  .body {
    display: grid;
    gap: var(--gap-2);
    max-height: 50vh;
    margin-top: var(--gap-2);
    padding-right: 4px;
    overflow-y: auto;
    font-size: var(--fs-secondary);
    color: var(--text-2);
  }
  .body h4 {
    margin: var(--gap-2) 0 0;
    font-size: var(--fs-body);
    color: var(--primary-strong);
  }
  .disclosure {
    padding-left: var(--gap-2);
    border-left: 2px solid var(--primary);
    color: var(--text);
  }
  .warn {
    color: var(--amber);
  }
  .id {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: var(--fs-secondary);
    overflow-wrap: anywhere;
    color: var(--text-2);
  }
  .tap {
    min-height: var(--tap);
  }
  .del {
    justify-self: start;
    color: var(--red);
  }
  .actions {
    display: grid;
    gap: var(--gap-2);
  }
  .actions .x-chip {
    justify-self: center;
  }
</style>
