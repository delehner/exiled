<script lang="ts">
  import IconAction from "./ui/IconAction.svelte";
  import Section from "./ui/Section.svelte";
  import Hint from "./Hint.svelte";
  import { t, type MessageKey } from "./i18n/index.svelte";
  // The assistant's section of the settings: the player's own API key (BYOK, kept in the
  // Windows Credential Manager by the Rust side; this view never reads it back), the
  // model, and the two opt-ins, both off by default (ADR 0009).
  import { invoke } from "@tauri-apps/api/core";
  import type { Settings } from "./types";
  import Chip from "./ui/Chip.svelte";
  import Setting from "./Setting.svelte";
  import { deferDestructive, flush, isPending, undo } from "./undo.svelte";

  interface Props {
    settings: Settings;
    loaded: boolean;
    save: (next: Settings) => Promise<boolean>;
  }

  let { settings, loaded, save }: Props = $props();

  // Suggestions only; any id Anthropic accepts can be typed.
  const MODELS: { id: string; label: MessageKey }[] = [
    { id: "claude-sonnet-5-5", label: "assistant.model.sonnet" },
    { id: "claude-haiku-5-5", label: "assistant.model.haiku" },
    { id: "claude-opus-5-5", label: "assistant.model.opus" },
  ];

  let keySaved = $state<boolean | null>(null);
  // While "Remove key" can still be undone, the key is shown as removed (src/lib/undo.svelte.ts).
  const hasKey = $derived(keySaved && isPending("api-key") ? false : keySaved);
  let keyInput = $state("");
  let modelInput = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    void undo.revision;
    invoke<boolean>("has_api_key")
      .then((h) => (keySaved = h))
      .catch((e: unknown) => (error = errorText(e)));
  });

  $effect(() => {
    modelInput = settings.assistant_model;
  });

  async function saveKey() {
    if (!keyInput.trim() || busy) return;
    busy = true;
    error = null;
    try {
      await flush("api-key");
      await invoke("set_api_key", { key: keyInput });
      keyInput = "";
      keySaved = true;
    } catch (e: unknown) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function removeKey() {
    error = null;
    void deferDestructive("api-key", t("undo.apiKey"), async () => {
      await invoke("clear_api_key");
      keySaved = false;
    }, { onError: (e) => (error = errorText(e)) });
  }


  function openKeysPage() {
    invoke("open_api_key_page").catch((e: unknown) => (error = errorText(e)));
  }

  function onModel() {
    const model = modelInput.trim();
    if (model !== settings.assistant_model) save({ ...settings, assistant_model: model });
  }
</script>

<Section id="assistant-title" title={t("assistant.title")} />
<div role="group" aria-labelledby="assistant-title">
  <p class="note">{t("assistant.intro.short")} <Hint tip={t("assistant.intro")} name={t("common.moreInfo")} /></p>

  <div class="row">
    {#if hasKey === null}
      <span class="muted">{t("assistant.checkingKey")}</span>
    {:else if hasKey}
      <span>{t("assistant.keySaved")}</span>
      <IconAction icon="trash" tone="danger" label={t("assistant.removeKey")} disabled={busy} onclick={removeKey} />
    {:else}
      <span class="muted">{t("assistant.noKey")}</span>
      <IconAction icon="external" label={t("assistant.getKey")} onclick={openKeysPage} />
    {/if}
  </div>
  {#if hasKey === false}
    <label class="row path">
      {t("assistant.apiKey")}
      <input
        type="password"
        bind:value={keyInput}
        disabled={busy}
        autocomplete="off"
        spellcheck="false"
        placeholder={t("assistant.pasteKey")}
        onkeydown={(e) => e.key === "Enter" && saveKey()}
      />
      <IconAction icon="check" tone="ok" label={t("assistant.save")} disabled={busy || !keyInput.trim()} onclick={saveKey} />
    </label>
  {/if}

  <label class="row path">
    {t("assistant.model")}
    <input
      type="text"
      list="assistant-models"
      bind:value={modelInput}
      disabled={!loaded}
      onchange={onModel}
      placeholder="claude-sonnet-5-5"
      spellcheck="false"
    />
  </label>
  <datalist id="assistant-models">
    {#each MODELS as model (model.id)}<option value={model.id}>{t(model.label)}</option>{/each}
  </datalist>

  <Setting visible id="assistant-trade-note" short={t("assistant.trade.short")}>
    <label class="row">
      <input
        aria-describedby="assistant-trade-note"
        type="checkbox"
        checked={settings.assistant_trade}
        disabled={!loaded}
        onchange={(e) => save({ ...settings, assistant_trade: e.currentTarget.checked })}
      />
      {t("assistant.trade")}
      <Chip tone="warn" glyph="▲">{t("settings.tag.sends")}</Chip>
    </label>
    {#snippet note()}{t("assistant.trade.note")}{#if !settings.trade_enabled}{" "}{t("assistant.itIsOff")}{/if}{/snippet}
  </Setting>

  <Setting visible id="assistant-progress-note" short={t("assistant.progress.short")}>
    <label class="row">
      <input
        aria-describedby="assistant-progress-note"
        type="checkbox"
        checked={settings.assistant_share_progress}
        disabled={!loaded}
        onchange={(e) => save({ ...settings, assistant_share_progress: e.currentTarget.checked })}
      />
      {t("assistant.progress")}
      <Chip tone="warn" glyph="▲">{t("settings.tag.sends")}</Chip>
    </label>
    {#snippet note()}{t("assistant.progress.note")}{#if !settings.log_enabled}{" "}{t("assistant.itIsOff")}{/if}{/snippet}
  </Setting>

  <Setting visible id="assistant-passives-note" short={t("assistant.passives.short")}>
    <label class="row">
      <input
        aria-describedby="assistant-passives-note"
        type="checkbox"
        checked={settings.assistant_share_passives}
        disabled={!loaded}
        onchange={(e) => save({ ...settings, assistant_share_passives: e.currentTarget.checked })}
      />
      {t("assistant.passives")}
      <Chip tone="warn" glyph="▲">{t("settings.tag.sends")}</Chip>
    </label>
    {#snippet note()}{t("assistant.passives.note")}{#if !settings.log_enabled}{" "}{t("assistant.itIsOff")}{/if}{/snippet}
  </Setting>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 0;
  }
  .path input {
    flex: 1;
    min-width: 0;
    padding: 1px 4px;
    font: inherit;
    font-size: var(--fs-xs);
    color: inherit;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
</style>
