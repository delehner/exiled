<script lang="ts">
  import ConfirmAction from "./ui/ConfirmAction.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Row from "./settings/Row.svelte";
  import Toggle from "./settings/Toggle.svelte";
  import { t, type MessageKey } from "./i18n/index.svelte";
  // The assistant's section of the settings: the player's own API key (BYOK, kept in the
  // Windows Credential Manager by the Rust side; this view never reads it back), the
  // model, and the two opt-ins, both off by default (ADR 0009).
  import { invoke } from "@tauri-apps/api/core";
  import type { Settings } from "./types";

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

  let hasKey = $state<boolean | null>(null);
  let keyInput = $state("");
  let modelInput = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  $effect(() => {
    invoke<boolean>("has_api_key")
      .then((h) => (hasKey = h))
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
      await invoke("set_api_key", { key: keyInput });
      keyInput = "";
      hasKey = true;
    } catch (e: unknown) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function removeKey() {
    busy = true;
    error = null;
    try {
      await invoke("clear_api_key");
      hasKey = false;
    } catch (e: unknown) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function openKeysPage() {
    invoke("open_api_key_page").catch((e: unknown) => (error = errorText(e)));
  }

  function onModel() {
    const model = modelInput.trim();
    if (model !== settings.assistant_model) save({ ...settings, assistant_model: model });
  }
</script>

<!-- Ajustes › IA like Privacidade (C-ajustes-privacidade): one row per setting, icon, label, the
     control on the right, the "envia dados" badge and one line of what it sends. -->
<h3 id="assistant-title" class="x-title">{t("assistant.title")}</h3>
<div class="ai" role="group" aria-labelledby="assistant-title">
  <Row icon="lock" label={t("assistant.apiKey")} labelFor={hasKey === false ? "ai-key" : undefined} note={t("assistant.intro.short")} noteId="ai-key-note">
    {#snippet more()}{t("assistant.intro")}{/snippet}
    {#if hasKey === null}
      <span class="x-sec">{t("assistant.checkingKey")}</span>
    {:else if hasKey}
      <span class="x-badge good"><LucideIcon name="check" size={16} />{t("assistant.key.saved")}</span>
      <ConfirmAction label={t("assistant.removeKey")} disabled={busy} testid="remove-key" onconfirm={removeKey} />
    {:else}
      <span class="x-badge amber"><LucideIcon name="key-round" size={16} />{t("assistant.key.none")}</span>
    {/if}
  </Row>
  {#if hasKey === false}
    <div class="keyin">
      <input
        id="ai-key"
        type="password"
        bind:value={keyInput}
        disabled={busy}
        autocomplete="off"
        spellcheck="false"
        aria-describedby="ai-key-note"
        placeholder={t("assistant.pasteKey")}
        onkeydown={(e) => e.key === "Enter" && saveKey()}
      />
      <button type="button" class="x-chip tap" disabled={busy || !keyInput.trim()} onclick={saveKey}><LucideIcon name="check" size={18} />{t("assistant.save")}</button>
      <button type="button" class="x-chip tap" onclick={openKeysPage}><LucideIcon name="external-link" size={18} />{t("assistant.getKey")}</button>
    </div>
  {/if}

  <Row icon="bot" label={t("assistant.model")} labelFor="ai-model">
    <input
      id="ai-model"
      type="text"
      list="assistant-models"
      bind:value={modelInput}
      disabled={!loaded}
      onchange={onModel}
      placeholder="claude-sonnet-5-5"
      spellcheck="false"
    />
  </Row>
  <datalist id="assistant-models">
    {#each MODELS as model (model.id)}<option value={model.id}>{t(model.label)}</option>{/each}
  </datalist>

  <Row icon="search" label={t("assistant.trade.label")} labelFor="ai-trade" note={t("assistant.trade.short")} noteId="assistant-trade-note">
    {#snippet more()}{t("assistant.trade")}{" "}{t("assistant.trade.note")}{#if !settings.trade_enabled}{" "}{t("assistant.itIsOff")}{/if}{/snippet}
    {@render sends()}
    <Toggle id="ai-trade" checked={settings.assistant_trade} disabled={!loaded} describedby="assistant-trade-note" onchange={(on) => save({ ...settings, assistant_trade: on })} />
  </Row>

  <Row icon="map" label={t("assistant.progress.label")} labelFor="ai-progress" note={t("assistant.progress.short")} noteId="assistant-progress-note">
    {#snippet more()}{t("assistant.progress")}{" "}{t("assistant.progress.note")}{#if !settings.log_enabled}{" "}{t("assistant.itIsOff")}{/if}{/snippet}
    {@render sends()}
    <Toggle id="ai-progress" checked={settings.assistant_share_progress} disabled={!loaded} describedby="assistant-progress-note" onchange={(on) => save({ ...settings, assistant_share_progress: on })} />
  </Row>

  <Row icon="network" label={t("assistant.passives.label")} labelFor="ai-passives" note={t("assistant.passives.short")} noteId="assistant-passives-note">
    {#snippet more()}{t("assistant.passives")}{" "}{t("assistant.passives.note")}{#if !settings.log_enabled}{" "}{t("assistant.itIsOff")}{/if}{/snippet}
    {@render sends()}
    <Toggle id="ai-passives" checked={settings.assistant_share_passives} disabled={!loaded} describedby="assistant-passives-note" onchange={(on) => save({ ...settings, assistant_share_passives: on })} />
  </Row>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

{#snippet sends()}<span class="x-badge amber"><LucideIcon name="signal" size={16} />{t("settings.tag.sends")}</span>{/snippet}

<style>
  .x-title {
    margin: var(--gap-3) 0 var(--gap-2);
    padding: 0;
    background: none;
  }
  .keyin {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    padding: var(--gap-2) 0 var(--gap-2) 34px;
    border-bottom: 1px solid var(--line-soft);
  }
  .keyin input {
    flex: 1 1 100%;
    min-width: 0;
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .tap {
    min-height: var(--tap);
  }
  #ai-model {
    width: 12em;
  }
  .error {
    color: var(--red);
  }
</style>
