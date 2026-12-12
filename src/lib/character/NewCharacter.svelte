<script module lang="ts">
  let instances = 0;
</script>

<script lang="ts">
  // The small "new character" form (name, class, level) of the chooser and the switcher (change
  // overlay-ia-personagem-hub). Saving picks the new profile (`pick_log_character`).
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "../i18n/index.svelte";
  import NumberField from "../ui/NumberField.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import { CLASS_SUGGESTIONS } from "../classes";
  import { pickCharacter } from "../logCharacter";
  import { settleBeforeSwitch } from "./pending.svelte";

  let { ondone, oncancel }: { ondone?: () => void; oncancel?: () => void } = $props();

  const listId = `new-class-${++instances}`;
  let name = $state("");
  let cls = $state("");
  let level = $state<number | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  const ready = $derived(!!name.trim() && !!cls.trim() && !busy);

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!ready) return;
    busy = true;
    error = null;
    try {
      // A pending archive (even of this very name) finishes before the new profile is saved.
      await settleBeforeSwitch();
      await pickCharacter({ name, class: cls, level }, { invoke: (cmd, args) => invoke(cmd, args) });
      ondone?.();
    } catch (err) {
      error = t("app.log.picker.error", { message: String(err) });
    } finally {
      busy = false;
    }
  }
</script>

<form class="x-card new" onsubmit={save} data-testid="new-character">
  <label>
    <span>{t("app.char.new.name")}</span>
    <!-- svelte-ignore a11y_autofocus -->
    <input type="text" bind:value={name} maxlength="40" autocomplete="off" autofocus />
  </label>
  <label>
    <span>{t("app.log.picker.class")}</span>
    <input type="text" list={listId} bind:value={cls} maxlength="40" />
  </label>
  <datalist id={listId}>
    {#each CLASS_SUGGESTIONS as c (c)}<option value={c}></option>{/each}
  </datalist>
  <label class="lvl">
    <span>{t("app.log.picker.level")}</span>
    <NumberField min={1} max={100} size={3} bind:value={level} />
  </label>
  <div class="acts">
    <button type="submit" class="x-chip save" disabled={!ready}><LucideIcon name="check" size={18} />{t("app.log.picker.save")}</button>
    {#if oncancel}<button type="button" class="x-chip" onclick={oncancel}>{t("app.log.picker.cancel")}</button>{/if}
  </div>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
</form>

<style>
  .new {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    gap: var(--gap-3);
    align-items: end;
  }
  label {
    display: grid;
    gap: var(--gap-1);
    min-width: 0;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  input {
    min-width: 0;
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .lvl :global(input) {
    width: 4.5em;
  }
  .acts {
    grid-column: 1 / -1;
    display: flex;
    gap: var(--gap-2);
  }
  .acts button {
    min-height: var(--tap);
  }
  .save {
    color: var(--primary-strong);
    border-color: var(--primary);
  }
  .bad {
    grid-column: 1 / -1;
    margin: 0;
    color: var(--red);
  }
  @media (max-width: 440px) {
    .new {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
