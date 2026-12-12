<script lang="ts">
  // The always-visible "Switch character" pill and its one-click picker (change
  // character-profiles). The player's choice is the active profile; the game log only confirms
  // a known character or puts the overlay in the neutral "which character?" state.
  import { t } from "./i18n/index.svelte";
  import Hint from "./Hint.svelte";
  import Icon from "./Icon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import CharacterChoices from "./CharacterChoices.svelte";
  import { gear } from "./gear.svelte";
  import { picker } from "./pickerState.svelte";
  import { activeProfile } from "./logCharacter";
  import type { LogProgress } from "./types";

  let { progress }: { progress: LogProgress | null } = $props();

  const active = $derived(activeProfile(gear.info));
  const unsure = $derived(!active && (gear.info?.unsure || progress?.unsure === true));
  const freshStart = $derived(!active && progress?.hint === "fresh_start");

  function close() {
    picker.open = false;
  }
</script>

<div class="who">
  <button
    type="button"
    class="pill"
    class:unsure={!active}
    aria-expanded={picker.open}
    aria-label={t("app.char.switch")}
    title={t("app.char.switch")}
    data-testid="character-pill"
    onclick={() => (picker.open ? close() : (picker.open = true))}
  >
    <Icon name="swap" size={12} />
    {#if active}
      <span class="name">{active.name}</span>{#if active.level}<span class="sub">{t("app.log.level", { level: active.level })}</span>{/if}
    {:else}
      <span>{t("app.char.which")}</span>
    {/if}
  </button>
  {#if unsure}<Hint tip={t("app.char.unsure.tip")} />{/if}
  {#if freshStart}<span class="fresh">{t("app.char.freshStart")}</span>{/if}
</div>

{#if picker.open}
  <div class="panel" role="group" aria-label={t("app.char.picker")}>
    <div class="choices"><CharacterChoices {progress} ondone={close} /></div>
    <IconAction icon="close" label={t("app.log.picker.cancel")} onclick={close} />
  </div>
{/if}

<style>
  .who {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-2);
    font-size: var(--fs-xs);
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 22px;
    max-width: 100%;
    padding: 1px var(--ui-pad-x) 1px 8px;
    font-size: var(--ui-detail-fs);
    line-height: 1.3;
    color: var(--primary);
    background: transparent;
    border: 1px solid var(--primary);
    border-radius: var(--ui-radius-pill);
  }
  .pill.unsure {
    color: var(--caution);
    border-color: var(--caution);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    color: var(--ui-detail);
  }
  .fresh {
    color: var(--caution);
  }
  .panel {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: start;
    gap: var(--space-2);
    margin: 0 0 var(--space-3);
    font-size: var(--fs-xs);
  }
</style>
