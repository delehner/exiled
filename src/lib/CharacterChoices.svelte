<script module lang="ts">
  let instances = 0;
</script>

<script lang="ts">
  // The one-click character choices (change character-profiles): the pill's picker and the
  // Character tab's "which character?" block share them. `detailed` lists each known character
  // with class, level, league and when it was last seen.
  import { invoke } from "@tauri-apps/api/core";
  import { formatDate, t } from "./i18n/index.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import NumberField from "./ui/NumberField.svelte";
  import { CLASS_SUGGESTIONS } from "./classes";
  import { gear } from "./gear.svelte";
  import { pickCharacter, pickerOptions } from "./logCharacter";
  import type { GearCharacter, LogProgress } from "./types";

  let {
    progress,
    detailed = false,
    ondone,
  }: { progress: LogProgress | null; detailed?: boolean; ondone?: () => void } = $props();

  const options = $derived(pickerOptions(progress, gear.info));
  const freshStart = $derived(!gear.info?.active && progress?.hint === "fresh_start");

  /** The class list's id, unique per instance (the pill and the Character tab can both show it). */
  const listId = `class-suggestions-${++instances}`;
  let newOpen = $state(false);
  let newName = $state("");
  let newClass = $state("");
  let newLevel = $state<number | null>(null);
  let error = $state<string | null>(null);

  const deps = { invoke: (cmd: string, args: Record<string, unknown>) => invoke(cmd, args) };

  async function run(f: () => Promise<unknown>) {
    error = null;
    try {
      await f();
      newOpen = false;
      ondone?.();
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
  /** "Deadeye · level 87 · Dawn of the Hunt · last seen Dec 9". */
  function details(c: GearCharacter): string {
    return [
      c.class,
      c.level ? t("app.log.level", { level: c.level }) : null,
      c.league ?? t("character.noLeague"),
      c.updated_at ? t("character.lastSeen", { date: formatDate(c.updated_at * 1000, { month: "short", day: "numeric" }) }) : null,
    ]
      .filter(Boolean)
      .join(" · ");
  }
</script>

{#snippet who(c: GearCharacter, note: string | null)}
  {#if detailed}
    <span class="nm">{c.name}</span>
    <span class="sub">{details(c)}{#if note}{" · "}{note}{/if}</span>
  {:else}
    {c.name} · {c.class}{#if c.level}{" · "}{t("app.log.level", { level: c.level })}{/if}
    {#if note}<span class="sub">({note})</span>{/if}
  {/if}
{/snippet}

<div class="opts" class:detailed>
  {#each options as o, i (i)}
    {#if o.kind === "suggested"}
      <button type="button" class="opt hot" onclick={() => pick(o.character.name)} title={o.character.name}>
        {@render who(o.character, t("app.char.suggested"))}
      </button>
    {:else if o.kind === "ask"}
      <span class="ask">
        <button type="button" class="opt hot" onclick={() => answer(true)} title={t("app.log.confirm", { name: o.name, class: o.class, level: o.level })}>
          {o.name} · {o.class} · {t("app.log.level", { level: o.level })}
        </button>
        <IconAction icon="close" label={t("app.log.confirm.no")} onclick={() => answer(false)} />
      </span>
    {:else if o.kind === "known"}
      <button type="button" class="opt" onclick={() => pick(o.character.name)} title={o.character.name} data-testid="pick-character">
        {@render who(o.character, null)}
      </button>
    {:else if o.kind === "unplaced"}
      <button type="button" class="opt old" onclick={() => pick(o.character.name)} title={t("app.char.unplaced")}>
        {@render who(o.character, t("app.char.unplaced"))}
      </button>
    {:else if o.kind === "new"}
      <button type="button" class="opt" class:hot={freshStart} onclick={startNew}>+ {t("app.char.new")}</button>
    {:else}
      <button type="button" class="opt" onclick={none}>{t("app.char.none")}</button>
    {/if}
  {/each}
</div>
{#if newOpen}
  <form class="new" onsubmit={(e) => { e.preventDefault(); saveNew(); }}>
    <label>
      {t("app.char.new.name")}
      <input type="text" bind:value={newName} maxlength="40" autocomplete="off" />
    </label>
    <label>
      {t("app.log.picker.class")}
      <input type="text" list={listId} bind:value={newClass} maxlength="40" />
    </label>
    <datalist id={listId}>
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

<style>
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
  .sub {
    color: var(--ui-detail);
  }
  .detailed {
    flex-direction: column;
    align-items: stretch;
  }
  .detailed .opt {
    display: grid;
    gap: 2px;
    justify-items: start;
    text-align: left;
    border-radius: var(--ui-radius);
    padding: var(--space-1) var(--space-2);
  }
  .detailed .nm {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .detailed .sub {
    overflow-wrap: anywhere;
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
