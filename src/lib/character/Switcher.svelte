<script lang="ts">
  // "Trocar personagem" (change overlay-ia-personagem-hub, mockup 02), opened by the strip's
  // "Trocar": the active profile marked "Ativo", one click selects another (highlighted), the
  // primary button switches to it. Archiving hides the profile at once with "Arquivado [Desfazer]";
  // `forget_character` (which deletes its gear, no way back) only runs when the toast closes.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "../i18n/index.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import Emblem, { monogram } from "../shell/Emblem.svelte";
  import NewCharacter from "./NewCharacter.svelte";
  import { gear } from "../gear.svelte";
  import { picker } from "../pickerState.svelte";
  import { pickCharacter } from "../logCharacter";
  import { archiveLater, archivedNames, settleBeforeSwitch } from "./pending.svelte";
  import type { GearCharacter, LogProgress } from "../types";

  let { progress = null }: { progress?: LogProgress | null } = $props();
  /** A level-up the log asks about ("Is X you?"): answered here too, with a character active. */
  const ask = $derived(progress?.confirm && progress.confirm.name !== gear.info?.active ? progress.confirm : null);

  const hidden = $derived(archivedNames());
  const active = $derived(gear.info?.active ?? null);
  const rows = $derived.by(() => {
    const info = gear.info;
    const own = (info?.characters ?? []).filter((c) => !hidden.has(c.name));
    const old = (info?.unplaced ?? []).filter((c) => !hidden.has(c.name) && !own.some((k) => k.name === c.name));
    const list: { c: GearCharacter; unplaced: boolean }[] = [
      ...own.filter((c) => c.name === active).map((c) => ({ c, unplaced: false })),
      ...own.filter((c) => c.name !== active).map((c) => ({ c, unplaced: false })),
      ...old.map((c) => ({ c, unplaced: true })),
    ];
    return list;
  });

  let chosen = $state<string | null>(null);
  // The first other profile is selected, so the primary button works in one click.
  const selected = $derived(
    chosen && rows.some((r) => r.c.name === chosen && r.c.name !== active) ? chosen : (rows.find((r) => r.c.name !== active)?.c.name ?? null),
  );
  let newOpen = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const close = () => (picker.open = false);

  async function run(f: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = null;
    try {
      await settleBeforeSwitch();
      await f();
      close();
    } catch (e) {
      error = t("app.log.picker.error", { message: String(e) });
    } finally {
      busy = false;
    }
  }
  const switchTo = () => {
    if (selected) void run(() => pickCharacter({ name: selected }, { invoke: (cmd, args) => invoke(cmd, args) }));
  };
  function archive(name: string) {
    archiveLater(name, t("char.archived"));
  }
</script>

<section class="switcher" aria-labelledby="switch-title" data-testid="character-switch">
  <div class="x-between head">
    <h2 id="switch-title" class="x-title">{t("char.switchTitle")}</h2>
    <button type="button" class="icon" onclick={close} aria-label={t("app.log.picker.cancel")} title={t("app.log.picker.cancel")}
      ><LucideIcon name="x" size={22} /></button
    >
  </div>

  {#if ask}
    <div class="x-card hot row" data-testid="switch-ask">
      <Emblem text={monogram(ask.class, ask.name)} level={ask.level} size={60} />
      <span class="who">
        <span class="nm" title={ask.name}>{ask.name}</span>
        <span class="tags"><span class="x-badge good"><LucideIcon name="radio" size={16} />{t("char.inGame")}</span></span>
      </span>
      <button type="button" class="x-chip yes" disabled={busy} onclick={() => run(() => invoke("answer_log_character", { yes: true }))}
        ><LucideIcon name="play" size={18} />{t("char.playAs", { name: ask.name })}</button
      >
      <button type="button" class="icon" disabled={busy} onclick={() => run(() => invoke("answer_log_character", { yes: false }))} aria-label={t("char.notMe")} title={t("char.notMe")}
        ><LucideIcon name="x" size={22} /></button
      >
    </div>
  {/if}

  <ul class="list">
    {#each rows as r (r.c.name)}
      {@const isActive = r.c.name === active}
      {@const isSel = r.c.name === selected}
      <li class="x-card row" class:hot={isSel} class:dim={r.unplaced}>
        <button
          type="button"
          class="pick"
          disabled={isActive || busy}
          aria-pressed={isActive ? undefined : isSel}
          onclick={() => (chosen = r.c.name)}
          data-testid="switch-row"
        >
          <Emblem text={monogram(r.c.class, r.c.name)} level={r.c.level} size={60} />
          <span class="who">
            <span class="nm" title={r.c.name}>{r.c.name}</span>
            <span class="tags">
              {#if isActive}<span class="x-badge good"><LucideIcon name="check" size={16} />{t("char.active")}</span>
              {:else if r.unplaced}<span class="x-badge"><LucideIcon name="archive" size={16} />{t("character.noLeague")}</span>
              {:else if r.c.class}<span class="x-badge gold">{r.c.class}</span>{/if}
            </span>
          </span>
          {#if isSel}<span class="mark"><LucideIcon name="circle-check" size={28} /></span>{/if}
        </button>
        {#if !isActive}
          <button
            type="button"
            class="icon"
            disabled={busy}
            onclick={() => archive(r.c.name)}
            aria-label={t("char.archive", { name: r.c.name })}
            title={t("char.archive", { name: r.c.name })}
            data-testid="archive-character"><LucideIcon name="archive" size={22} /></button
          >
        {/if}
      </li>
    {/each}
  </ul>

  {#if selected}
    <button type="button" class="x-btn" disabled={busy} onclick={switchTo} data-testid="switch-to"
      ><LucideIcon name="arrow-left-right" size={20} />{t("char.switchTo", { name: selected })}</button
    >
  {/if}

  <p class="more">
    <button type="button" class="x-chip" aria-expanded={newOpen} onclick={() => (newOpen = !newOpen)}
      ><LucideIcon name="user-round-plus" size={18} />{t("char.new")}</button
    >
    {#if active}
      <button type="button" class="x-chip" disabled={busy} onclick={() => run(() => invoke("set_active_character", { name: null }))}
        >{t("app.char.none")}</button
      >
    {/if}
  </p>
  {#if newOpen}<NewCharacter ondone={close} oncancel={() => (newOpen = false)} />{/if}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
</section>

<style>
  .head .x-title {
    margin: 0;
  }
  .head {
    margin: 0 0 var(--gap-3);
  }
  .list {
    margin: 0 0 var(--gap-3);
    padding: 0;
    list-style: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    padding: var(--gap-2) var(--gap-3);
  }
  .row.dim {
    opacity: 0.85;
  }
  .pick {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: var(--gap-3);
    min-height: 72px;
    padding: 0;
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
    text-align: left;
    color: var(--text);
    background: none;
    border: 0;
    box-shadow: none;
  }
  .pick:disabled {
    opacity: 1;
    cursor: default;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  .nm {
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--text);
  }
  .tags {
    display: flex;
  }
  .mark {
    flex: none;
    color: var(--text);
  }
  .icon {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
    box-shadow: none;
  }
  .icon:hover:not(:disabled) {
    color: var(--primary-strong);
    border-color: var(--line-strong);
  }
  .yes {
    flex: none;
    min-height: var(--tap);
  }
  .more {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
    margin: var(--gap-3) 0;
  }
  .more .x-chip {
    min-height: var(--tap);
  }
  .bad {
    color: var(--red);
  }
</style>
