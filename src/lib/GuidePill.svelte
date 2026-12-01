<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { i18n, t } from "./i18n/index.svelte";
  import { APP_ICON } from "./appIcon";
  import { promptLines, type GuidePrompt } from "./activeGuide";

  // One prompt of the active guide (change `active-guide`) in the mini HUD, the same layout
  // for every kind: exiled's eye, two lines (a bright title, a muted detail) and ✓ ✕. A
  // click on the text opens the Guide tab when the prompt has one. Rust places it 20% down
  // the game and keeps it until ✓, ✕ or the log resolves it; this only draws it,
  // reports its drawn size once (`hud_guide_fit`: Rust then sizes the window to it and shows
  // it; it never resizes again for the same pill, so there is no resize loop) and offers
  // the Guide tab on the text. Nothing here is sent to the game.
  // The pill is drawn at its full width whatever the window's size (no max-width tied to
  // the window): a window still at an older view's size must not make it measure narrow.
  let { id, prompt, fading = false }: { id: number; prompt: GuidePrompt; fading?: boolean } = $props();

  const lines = $derived.by(() => {
    void i18n.locale;
    return promptLines(prompt);
  });

  // The full names behind the short ones of a map's line, for the tooltip.
  const title = $derived.by(() => {
    const b = prompt.body;
    const full = b.kind === "map" && b.boss ? [b.like ? `${b.boss} — ${b.like}` : b.boss] : [];
    return [...lines.filter(Boolean), ...full].join("\n");
  });

  let pill = $state<HTMLElement | null>(null);
  // Measured once per pill, after the fonts are in (a fallback font would measure narrow),
  // on the next frame. No ResizeObserver: the window's resize must never measure again.
  $effect(() => {
    const el = pill;
    if (!el) return;
    let cancelled = false;
    const fontsReady = document.fonts?.ready ?? Promise.resolve();
    fontsReady.then(() =>
      requestAnimationFrame(() => {
        if (cancelled) return;
        const r = el.getBoundingClientRect();
        invoke("hud_guide_fit", { id, width: r.width, height: r.height }).catch(() => {});
      }),
    );
    return () => {
      cancelled = true;
    };
  });

  const openGuide = () => invoke("hud_open_guide").catch((e) => console.warn("could not open the guide", e));
  // The prompt stays until one of these (or the log shows it done): ✓ marks the step done
  // in the guide, ✕ hides it until the next zone or level.
  const done = () => invoke("active_guide_done", { key: prompt.key }).catch((e) => console.warn("could not mark it done", e));
  const dismiss = () =>
    invoke("active_guide_dismiss", { key: prompt.key }).catch((e) => console.warn("could not dismiss it", e));
</script>

<div bind:this={pill} class="pill {prompt.category}" class:fading role="status" {title}>
  <img class="eye" src={APP_ICON} alt="" width="18" height="18" draggable="false" />
  {#if prompt.guide}
    <button class="copy open" onclick={openGuide} title={t("activeGuide.openGuide")} aria-label={`${lines.filter(Boolean).join(". ")}. ${t("activeGuide.openGuide")}`}>
      <span class="line">{lines[0]}</span>
      <span class="line sub">{lines[1] || "\u00a0"}</span>
    </button>
  {:else}
    <span class="copy">
      <span class="line">{lines[0]}</span>
      <span class="line sub">{lines[1] || "\u00a0"}</span>
    </span>
  {/if}
  <span class="acts">
    <button class="act ok" onclick={done} title={t("activeGuide.doneHint")} aria-label={t("activeGuide.done")}>
      <svg viewBox="0 0 12 12" width="11" height="11" aria-hidden="true"><path d="M2.2 6.4 4.8 9 9.8 3.2" /></svg>
    </button>
    <button class="act no" onclick={dismiss} title={t("activeGuide.dismissHint")} aria-label={t("activeGuide.dismiss")}>
      <svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true"><path d="M3 3l6 6M9 3 3 9" /></svg>
    </button>
  </span>
</div>

<style>
  /* The eye pill (same shape as the F2 badge), one layout for every kind: the same
     height, padding, fonts, colours and widest line (longer lines end in an ellipsis; the
     tooltip has them whole). Drawn at its own size in the top-left corner; the window
     takes exactly that size. */
  .pill {
    position: fixed;
    top: 0;
    left: 0;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 6px;
    width: max-content;
    min-width: 300px;
    height: 38px;
    margin: 0;
    padding: 3px 4px 3px 3px;
    color: var(--text);
    font-family: var(--font-ui);
    font-size: var(--fs-sm);
    font-weight: 400;
    letter-spacing: normal;
    line-height: 1.2;
    white-space: nowrap;
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius-pill);
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  .fading {
    opacity: 0;
  }
  .eye {
    flex: none;
    display: block;
    width: 18px;
    height: 18px;
    border-radius: 50%;
  }
  .copy {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    gap: 0;
    min-width: 0;
    margin: 0;
    padding: 0 4px 0 0;
    font: inherit;
    letter-spacing: inherit;
    line-height: inherit;
    color: inherit;
    text-align: left;
    background: none;
    border: 0;
    border-radius: 0;
  }
  .copy.open:hover {
    color: inherit;
    box-shadow: none;
  }
  .copy.open {
    cursor: pointer;
  }
  .copy.open:hover .line:first-child {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 2px;
  }
  .copy.open:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
    border-radius: 4px;
  }
  .line {
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 60ch;
  }
  .sub {
    color: var(--text-muted);
    font-size: var(--fs-xs, var(--fs-sm));
  }
  .acts {
    flex: none;
    display: flex;
    gap: 2px;
  }
  .act {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    margin: 0;
    padding: 0;
    min-height: 0;
    font: inherit;
    letter-spacing: inherit;
    color: var(--text-muted);
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--ui-radius-pill);
    cursor: pointer;
  }
  .act svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .act.ok:hover {
    color: var(--success);
    border-color: currentColor;
  }
  .act.no:hover {
    color: var(--text);
    border-color: var(--line-strong);
  }
  .act:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  @keyframes in {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .pill {
      animation: none;
      transition: none;
    }
  }
</style>
