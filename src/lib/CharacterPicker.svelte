<script lang="ts">
  // The always-visible "Switch character" pill and its one-click picker (change
  // character-profiles). The player's choice is the active profile; the game log only confirms
  // a known character or puts the overlay in the neutral "which character?" state.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import Hint from "./Hint.svelte";
  import Icon from "./Icon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import NumberField from "./ui/NumberField.svelte";
  import { CLASS_SUGGESTIONS } from "./classes";
  import { gear } from "./gear.svelte";
  import { picker } from "./pickerState.svelte";
  import { activeProfile, pickCharacter, pickerOptions } from "./logCharacter";
  import type { LogProgress } from "./types";

  let { progress }: { progress: LogProgress | null } = $props();

  const active = $derived(activeProfile(gear.info));
  const unsure = $derived(!active && (gear.info?.unsure || progress?.unsure === true));
  const options = $derived(pickerOptions(progress, gear.info));
  const freshStart = $derived(!active && progress?.hint === "fresh_start");

  let newOpen = $state(false);
  let newName = $state("");
  let newClass = $state("");
  let newLevel = $state<number | null>(null);
  let error = $state<string | null>(null);

  const deps = { invoke: (cmd: string, args: Record<string, unknown>) => invoke(cmd, args) };

  function close() {
    picker.open = false;
    newOpen = false;
    error = null;
  }

  async function run(f: () => Promise<unknown>) {
    error = null;
    try {
      await f();
      close();
    } catch (e) {
      error = t("app.log.picker.error", { message: String(e) });
    }
  }

  const pick = (name: string) => run(() => pickCharacter({ name }, deps));
  const answer = (yes: boolean) => run(() => invoke("answer_log_character", { yes }));
  const none = () => run(() => invoke("set_active_character", { name: null }));
  function saveNew() {
    if (!newName.trim() || !newClass.trim()) return;
    void run(() => pickCharacter({ name: newName, class: newClass, level: newLevel }, deps));
  }
  function startNew() {
    newName = "";
    newClass = "";
    newLevel = null;
    newOpen = true;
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
    <div class="opts">
      {#each options as o, i (i)}
        {#if o.kind === "suggested"}
          <button type="button" class="opt hot" onclick={() => pick(o.character.name)} title={o.character.name}>
            {o.character.name} · {o.character.class}{#if o.character.level}{" · "}{t("app.log.level", { level: o.character.level })}{/if}
            <span class="sub">({t("app.char.suggested")})</span>
          </button>
        {:else if o.kind === "ask"}
          <span class="ask">
            <button type="button" class="opt hot" onclick={() => answer(true)} title={t("app.log.confirm", { name: o.name, class: o.class, level: o.level })}>
              {o.name} · {o.class} · {t("app.log.level", { level: o.level })}
            </button>
            <IconAction icon="close" label={t("app.log.confirm.no")} onclick={() => answer(false)} />
          </span>
        {:else if o.kind === "known"}
          <button type="button" class="opt" onclick={() => pick(o.character.name)} title={o.character.name}>
            {o.character.name} · {o.character.class}{#if o.character.level}{" · "}{t("app.log.level", { level: o.character.level })}{/if}
          </button>
        {:else if o.kind === "unplaced"}
          <button type="button" class="opt old" onclick={() => pick(o.character.name)} title={t("app.char.unplaced")}>
            {o.character.name} · {o.character.class} <span class="sub">({t("app.char.unplaced")})</span>
          </button>
        {:else if o.kind === "new"}
          <button type="button" class="opt" class:hot={freshStart} onclick={startNew}>+ {t("app.char.new")}</button>
        {:else}
          <button type="button" class="opt" onclick={none}>{t("app.char.none")}</button>
        {/if}
      {/each}
      <IconAction icon="close" label={t("app.log.picker.cancel")} onclick={close} />
    </div>
    {#if newOpen}
      <form class="new" onsubmit={(e) => { e.preventDefault(); saveNew(); }}>
        <label>
          {t("app.char.new.name")}
          <input type="text" bind:value={newName} maxlength="40" autocomplete="off" />
        </label>
        <label>
          {t("app.log.picker.class")}
          <input type="text" list="class-suggestions" bind:value={newClass} maxlength="40" />
        </label>
        <datalist id="class-suggestions">
          {#each CLASS_SUGGESTIONS as c (c)}<option value={c}></option>{/each}
        </datalist>
        <label>
          {t("app.log.picker.level")}
          <NumberField min={1} max={100} size={3} bind:value={newLevel} />
        </label>
        <IconAction icon="check" tone="ok" type="submit" label={t("app.log.picker.save")} disabled={!newName.trim() || !newClass.trim()} />
      </form>
    {/if}
    {#if error}<p class="bad">{error}</p>{/if}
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
    margin: 0 0 var(--space-3);
    font-size: var(--fs-xs);
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
  .opt {
    border-radius: var(--ui-radius-pill);
    font-size: var(--ui-detail-fs);
  }
  .opt.hot {
    border-color: var(--focus);
  }
  .opt.old {
    opacity: 0.85;
  }
  .ask {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  .new {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
  .new label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text-muted);
  }
  .new :global(input.num) {
    width: 5em;
  }
  .bad {
    color: var(--warn);
  }
</style>
