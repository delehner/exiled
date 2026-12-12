<script lang="ts">
  // The character strip under the header (change overlay-ia-personagem-hub), always visible: who
  // is being played (emblem with the level ring, name, ascendancy, league) and "Trocar". With no
  // active character it turns ember and says so; "Escolher" opens the picker (on the Personagem
  // tab the chooser is already the screen). Replaces the old pill and the log status line.
  // Data: the profile store (`gear.info`, change character-profiles); the picker is the same
  // `CharacterChoices` the old pill opened.
  import { t } from "../i18n/index.svelte";
  import Hint from "../Hint.svelte";
  import CharacterChoices from "../CharacterChoices.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import Emblem, { monogram } from "./Emblem.svelte";
  import { gear } from "../gear.svelte";
  import { picker } from "../pickerState.svelte";
  import { activeProfile } from "../logCharacter";
  import { nav } from "../nav.svelte";
  import type { LogProgress, LogStatus } from "../types";

  let { logStatus }: { logStatus: LogStatus } = $props();

  const progress = $derived<LogProgress | null>(logStatus.kind === "watching" ? logStatus.progress : null);
  const active = $derived(activeProfile(gear.info));
  const league = $derived(active ? (active.league ?? gear.info?.league ?? null) : null);
  const unsure = $derived(!active && (gear.info?.unsure || progress?.unsure === true));
  const freshStart = $derived(!active && progress?.hint === "fresh_start");
  /** On the Personagem tab with no character, the chooser is the screen itself. */
  const chooserShown = $derived(!!gear.info && !active && nav.route.view === "character");
  /** The game log cannot be read: said here, on every tab, with its reason in the tooltip. */
  const logProblem = $derived.by(() => {
    if (logStatus.kind === "not_found") return { text: t("app.log.notFound"), title: "" };
    if (logStatus.kind !== "watching") return null;
    if (logStatus.status.state === "file_missing") return { text: t("app.log.waiting"), title: logStatus.path };
    if (logStatus.status.state === "error")
      return { text: t("app.log.error", { message: logStatus.status.message }), title: logStatus.path };
    return null;
  });

  /** The zone the log is in, its area level in the tooltip. */
  const zone = $derived.by(() => {
    if (!progress?.area) return null;
    const lvl = progress.area_level ? ` ${t("app.log.areaLevel", { level: progress.area_level })}` : "";
    return { name: progress.area, title: `${progress.area}${lvl}` };
  });
  // The picker under the strip closes when the chooser takes over the screen (and stays closed
  // when it gives it back).
  $effect(() => {
    if (chooserShown) picker.open = false;
  });

  function toggle() {
    picker.open = !picker.open;
  }
  function close() {
    picker.open = false;
  }
</script>

<section class="strip" class:none={!active} aria-label={t("strip.label")} data-testid="character-strip">
  {#if active}
    <Emblem text={monogram(active.class, active.name)} level={active.level} />
    <div class="who">
      <div class="name" title={active.name} data-testid="strip-name">{active.name}</div>
      <div class="tags">
        {#if active.class}<span class="x-badge gold cls" title={active.class}><span class="t">{active.class}</span></span>{/if}
        {#if league}<span class="x-badge league" title={league}><span class="t">{league}</span></span>{/if}
        {#if zone}<span class="x-badge zone" title={zone.title} data-testid="strip-zone"><LucideIcon name="map" size={14} /><span class="t">{zone.name}</span></span>{/if}
      </div>
      {#if active.level}<span class="sr-only">{t("app.log.level", { level: active.level })}</span>{/if}
    </div>
    <button
      type="button"
      class="x-chip act"
      aria-expanded={picker.open}
      title={t("app.char.switch")}
      data-testid="character-pill"
      onclick={toggle}><LucideIcon name="arrow-left-right" size={18} />{t("strip.switch")}</button
    >
  {:else}
    <Emblem text="?" tone="ember" />
    <div class="who">
      <div class="name">{t("strip.none")}</div>
      {#if freshStart}<div class="x-sec fresh">{t("app.char.freshStart")}</div>{/if}
    </div>
    {#if unsure}<Hint tip={t("app.char.unsure.tip")} />{/if}
    {#if !chooserShown}
      <button
        type="button"
        class="x-chip act"
        aria-expanded={picker.open}
        title={t("app.char.which")}
        data-testid="character-pill"
        onclick={toggle}><LucideIcon name="user-round" size={18} />{t("strip.choose")}</button
      >
    {/if}
  {/if}
</section>

{#if logProblem}
  <p class="log-problem" role="status" title={logProblem.title}>
    <LucideIcon name="triangle-alert" size={18} /><span>{logProblem.text}</span>
  </p>
{/if}

{#if picker.open && !chooserShown}
  <div class="picker" role="group" aria-label={t("app.char.picker")}>
    <div class="choices"><CharacterChoices {progress} ondone={close} /></div>
    <button type="button" class="close" aria-label={t("app.log.picker.cancel")} title={t("app.log.picker.cancel")} onclick={close}>
      <LucideIcon name="x" size={20} />
    </button>
  </div>
{/if}

<style>
  .strip {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 68px;
    padding: var(--gap-2) var(--screen-pad);
    background: linear-gradient(90deg, var(--gold-wash), transparent 70%);
    border-bottom: 1px solid var(--line);
  }
  .strip.none {
    background: linear-gradient(90deg, var(--ember-wash), transparent 70%);
  }
  .who {
    flex: 1;
    min-width: 0;
  }
  .name {
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    line-height: 1.15;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--primary-strong);
  }
  .strip.none .name {
    color: var(--secondary);
  }
  .tags {
    display: flex;
    gap: 6px;
    margin-top: 4px;
    min-width: 0;
  }
  .tags .x-badge {
    min-width: 0;
  }
  .tags .cls {
    flex: 0 0 auto;
    max-width: 45%;
  }
  .t {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .league {
    flex: 0 1 auto;
  }
  .zone {
    flex: 0 2 auto;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .fresh {
    color: var(--secondary);
  }
  .act {
    flex: none;
    min-height: var(--tap);
  }
  .log-problem {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    padding: var(--gap-2) var(--screen-pad);
    font-size: var(--fs-secondary);
    color: var(--amber);
    background: var(--warn-bg);
    border-bottom: 1px solid var(--line);
  }
  .picker {
    flex: none;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: start;
    gap: var(--gap-2);
    max-height: 50vh;
    overflow-y: auto;
    padding: var(--gap-3) var(--screen-pad);
    background: var(--surface);
    border-bottom: 1px solid var(--line-strong);
  }
  .close {
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
  }
</style>
