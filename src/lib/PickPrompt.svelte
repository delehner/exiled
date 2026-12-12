<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import { APP_ICON } from "./appIcon";
  import Emblem, { monogram } from "./shell/Emblem.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { pickChoiceLabel } from "./hud";
  import type { HudPickChoice } from "./types";

  // The in-game "which character?" question (change `auto-reconfirm-character`): after a
  // login whose first zone did not recognize the character, the player's own saved
  // characters (emblem, name, class, level; most recent first, the one the zone points at
  // marked), "another / new character" (opens the overlay's picker) and ✕. Rust places the
  // window (centered, 20% down the game), sizes it once to what this reports
  // (`hud_pick_fit`) and keeps it until an answer, ✕ or a proof from the log. The window is
  // not focusable: a click never takes the focus from the game. Nothing is sent to the game.
  let { id, choices, fading = false }: { id: number; choices: HudPickChoice[]; fading?: boolean } = $props();

  let box = $state<HTMLElement | null>(null);
  // Measured once per question, after the fonts are in, on the next frame (no
  // ResizeObserver: the window's resize must never measure again).
  $effect(() => {
    const el = box;
    if (!el) return;
    let cancelled = false;
    const fontsReady = document.fonts?.ready ?? Promise.resolve();
    fontsReady.then(() =>
      requestAnimationFrame(() => {
        if (cancelled) return;
        const r = el.getBoundingClientRect();
        invoke("hud_pick_fit", { id, width: r.width, height: r.height }).catch(() => {});
      }),
    );
    return () => {
      cancelled = true;
    };
  });

  let busy = $state(false);
  async function run(cmd: string, args: Record<string, unknown> = {}) {
    if (busy) return;
    busy = true;
    try {
      await invoke(cmd, args);
    } catch (e) {
      console.warn("could not answer the character question", e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="ask" class:fading bind:this={box} aria-label={t("hud.pick.title")} data-testid="hud-pick">
  <header>
    <img class="eye" src={APP_ICON} alt="" width="18" height="18" draggable="false" />
    <span class="title">{t("hud.pick.title")}</span>
    <IconAction icon="close" size={16} label={t("hud.pick.dismiss")} disabled={busy} onclick={() => run("hud_pick_dismiss", { id })} />
  </header>
  <ul>
    {#each choices as c (c.name)}
      <li>
        <button
          type="button"
          class="who"
          class:here={c.here}
          disabled={busy}
          title={pickChoiceLabel(c)}
          aria-label={pickChoiceLabel(c)}
          onclick={() => run("hud_pick_character", { name: c.name })}
        >
          <Emblem text={monogram(c.class, c.name)} size={28} />
          <span class="text">
            <span class="name">{c.name}</span>
            <span class="meta">{c.level ? `${c.class} · ${t("hud.pick.level", { level: c.level })}` : c.class}</span>
          </span>
          {#if c.here}<span class="x-badge gold here-tag"><LucideIcon name="map" size={12} />{t("hud.pick.here")}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
  <button type="button" class="other" disabled={busy} onclick={() => run("hud_pick_other", { id })}>
    <LucideIcon name="user-round-plus" size={16} /><span>{t("hud.pick.other")}</span>
  </button>
</section>

<style>
  /* In-game windows stay compact (13–14 px, v2 colours and badges). Drawn at its own size in
     the top-left corner; the window takes exactly that size. */
  .ask {
    position: fixed;
    top: 0;
    left: 0;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 260px;
    margin: 0;
    padding: 6px;
    color: var(--text);
    font-family: var(--font-ui);
    font-size: var(--hud-fs, 0.875rem);
    font-weight: 400;
    letter-spacing: normal;
    line-height: 1.2;
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius);
    box-shadow: var(--frame-sm);
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  .fading {
    opacity: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-left: 2px;
  }
  .eye {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 50%;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    color: var(--primary-strong);
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  button.who,
  button.other {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    margin: 0;
    padding: 3px 6px 3px 3px;
    color: inherit;
    font: inherit;
    font-weight: 400;
    letter-spacing: normal;
    text-align: left;
    background: none;
    border: 1px solid transparent;
    border-radius: var(--ui-radius);
    cursor: pointer;
  }
  button.who:hover,
  button.other:hover {
    border-color: var(--ui-border-hot);
    box-shadow: inset 0 0 6px -1px var(--glow);
  }
  button.who:focus-visible,
  button.other:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  button.who.here {
    border-color: var(--ui-border);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .name,
  .meta {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .meta {
    font-size: var(--hud-fs-sm, 0.8125rem);
    color: var(--text-muted);
  }
  .here-tag {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  button.other {
    justify-content: center;
    padding: 5px 6px;
    color: var(--text-muted);
    border-top: 1px solid var(--line);
    border-radius: 0 0 var(--ui-radius) var(--ui-radius);
  }
  button.other:hover {
    color: var(--text);
  }
  @keyframes in {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ask {
      animation: none;
      transition: none;
    }
  }
</style>
