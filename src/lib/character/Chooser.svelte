<script lang="ts">
  // Personagem with no active character (change overlay-ia-personagem-hub, mockup 01): "Quem é você?".
  // The character the game log sees comes first in a big card ("Jogar com <nome>", "no jogo agora"),
  // the other profiles in blocks (one click picks) and "Novo". Nothing from any profile's build or
  // gear shows here (isolation): only who they are.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "../i18n/index.svelte";
  import Rich from "../i18n/Rich.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import Emblem, { monogram } from "../shell/Emblem.svelte";
  import NewCharacter from "./NewCharacter.svelte";
  import { gear } from "../gear.svelte";
  import { currentHotkeys } from "../hotkeys.svelte";
  import { chooserModel, pickCharacter } from "../logCharacter";
  import { archivedNames, settleBeforeSwitch } from "./pending.svelte";
  import type { LogProgress } from "../types";

  let { progress }: { progress: LogProgress | null } = $props();

  const model = $derived(chooserModel(progress, gear.info, archivedNames()));
  const hero = $derived(model.hero);
  const heroName = $derived(hero ? (hero.kind === "known" ? hero.character.name : hero.name) : "");
  const heroClass = $derived(hero ? (hero.kind === "known" ? hero.character.class : hero.class) : "");
  const heroLevel = $derived(hero ? (hero.kind === "known" ? hero.character.level : hero.level) : null);
  const heroLeague = $derived(hero?.kind === "known" ? (hero.character.league ?? gear.info?.league ?? null) : (gear.info?.league ?? null));
  const inGame = $derived(hero ? hero.kind !== "known" || hero.inGame : false);

  let newOpen = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function run(f: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = null;
    try {
      await settleBeforeSwitch();
      await f();
    } catch (e) {
      error = t("app.log.picker.error", { message: String(e) });
    } finally {
      busy = false;
    }
  }
  const deps = { invoke: (cmd: string, args: Record<string, unknown>) => invoke(cmd, args) };
  const pick = (name: string, cls?: string, level?: number | null) => run(() => pickCharacter({ name, class: cls ?? null, level: level ?? null }, deps));

  function playHero() {
    if (!hero) return;
    if (hero.kind === "ask") void run(() => invoke("answer_log_character", { yes: true }));
    else if (hero.kind === "known") void pick(hero.character.name);
    else void pick(hero.name, hero.class, hero.level);
  }

  // The tab opens on the question: focus it, so a screen reader starts here.
  let block = $state<HTMLElement | null>(null);
  $effect(() => {
    block?.focus();
  });
</script>

<section class="chooser" aria-labelledby="chooser-title" tabindex="-1" bind:this={block} data-testid="character-which">
  <h2 id="chooser-title" class="x-title">{t("char.who")}</h2>

  {#if hero}
    <div class="x-card hot hero" data-testid="chooser-hero">
      <Emblem text={monogram(heroClass, heroName)} level={heroLevel} size={104} />
      <p class="name" title={heroName}>{heroName}</p>
      <p class="tags">
        {#if heroClass}<span class="x-badge gold">{heroClass}</span>{/if}
        {#if heroLeague}<span class="x-badge">{heroLeague}</span>{/if}
        {#if inGame}<span class="x-badge good"><LucideIcon name="radio" size={16} />{t("char.inGame")}</span>{/if}
      </p>
      <button type="button" class="x-btn" disabled={busy} onclick={playHero} data-testid="play-hero"
        ><LucideIcon name="play" size={20} />{t("char.playAs", { name: heroName })}</button
      >
      {#if hero.kind === "ask"}
        <button type="button" class="x-chip notme" disabled={busy} onclick={() => run(() => invoke("answer_log_character", { yes: false }))}
          >{t("char.notMe")}</button
        >
      {/if}
    </div>
  {/if}

  <ul class="tiles" aria-label={t("char.profiles")}>
    {#each model.others as o (o.character.name)}
      <li>
        <button
          type="button"
          class="x-tile tile"
          disabled={busy}
          title={o.unplaced ? `${o.character.name} · ${t("app.char.unplaced")}` : o.character.name}
          onclick={() => pick(o.character.name)}
          data-testid="pick-character"
        >
          <Emblem text={monogram(o.character.class, o.character.name)} level={o.character.level} size={52} />
          <span class="tn">{o.character.name}</span>
          {#if o.unplaced}<span class="x-sec">{t("character.noLeague")}</span>{/if}
        </button>
      </li>
    {/each}
    <li>
      <button
        type="button"
        class="x-tile empty tile"
        class:fresh={model.fresh}
        aria-expanded={newOpen}
        onclick={() => (newOpen = !newOpen)}
        data-testid="new-character-tile"><LucideIcon name="plus" size={28} stroke={1.5} /><span class="tn">{t("char.new")}</span></button
      >
    </li>
  </ul>

  {#if newOpen}<NewCharacter oncancel={() => (newOpen = false)} />{/if}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if currentHotkeys.pick_character}
    <p class="x-sec key"><Rich text={t("character.which.key")}>{#snippet key()}<kbd>{currentHotkeys.pick_character}</kbd>{/snippet}</Rich></p>
  {/if}
</section>

<style>
  /* Focused on open for screen readers only: the container never shows a ring. */
  .chooser:focus,
  .chooser:focus-visible {
    outline: none;
  }
  .hero {
    display: grid;
    justify-items: center;
    gap: var(--gap-2);
    padding: var(--gap-5) var(--screen-pad) var(--gap-4);
  }
  .name {
    max-width: 100%;
    margin: 0;
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-num-sm);
    font-weight: 700;
    line-height: 1.15;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--primary-strong);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    margin: 0 0 var(--gap-2);
  }
  .notme {
    min-height: var(--tap);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
    gap: var(--gap-3);
    margin: 0 0 var(--gap-3);
    padding: 0;
    list-style: none;
  }
  .tile {
    width: 100%;
    min-height: 128px;
    padding: var(--gap-3) var(--gap-2);
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
  }
  .tile:hover:not(:disabled) {
    border-color: var(--primary);
  }
  .tile.fresh {
    color: var(--primary-strong);
    border-color: var(--primary);
  }
  .tn {
    max-width: 100%;
    overflow: hidden;
    font-size: var(--fs-body);
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--text);
  }
  .empty .tn {
    color: var(--text-2);
  }
  .bad {
    color: var(--red);
  }
  .key {
    margin: var(--gap-2) 0 0;
  }
</style>
