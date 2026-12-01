<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { i18n, t } from "./i18n/index.svelte";
  import { APP_ICON } from "./appIcon";
  import { promptLines, type GuidePrompt } from "./activeGuide";

  // One prompt of the active guide (change `active-guide`) in the mini HUD: exiled's eye
  // and one line (two for a map's notes), the same eye pill as the F2 badge. Rust places it
  // at the top center of the game, fades it and queues the next one; this only draws it,
  // reports its drawn size once (`hud_guide_fit`: Rust then sizes the window to it and shows
  // it; it never resizes again for the same pill, so there is no resize loop) and offers
  // "see in the guide" when the prompt has one. Nothing here is sent to the game.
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
    return [...lines, ...full].join("\n");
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

<div
  bind:this={pill}
  class="pill {prompt.category}"
  class:two={lines.length > 1}
  class:fading
  role="status"
  {title}
>
  <img class="eye" src={APP_ICON} alt="" width="18" height="18" draggable="false" />
  <span class="text">
    {#each lines as line, i (i)}
      <span class="line" class:sub={i > 0}>{line}</span>
    {/each}
  </span>
  {#if prompt.guide}
    <button class="see" onclick={openGuide}>{t("activeGuide.see")}</button>
  {/if}
  <span class="acts">
    <button class="act ok" onclick={done} title={t("activeGuide.doneHint")} aria-label={t("activeGuide.done")}>
      <svg viewBox="0 0 12 12" width="11" height="11" aria-hidden="true"><path d="M2.2 6.4 4.8 9 9.8 3.2" /></svg>
    </button>
    <button
      class="act no"
      onclick={dismiss}
      title={t("activeGuide.dismissHint")}
      aria-label={t("activeGuide.dismiss")}
    >
      <svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true"><path d="M3 3l6 6M9 3 3 9" /></svg>
    </button>
  </span>
</div>

<style>
  /* The eye pill (same shape as the F2 badge): drawn at its own size in the top-left
     corner; the window takes exactly that size. */
  .pill {
    position: fixed;
    top: 0;
    left: 0;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 6px;
    width: max-content;
    min-height: 24px;
    margin: 0;
    padding: 2px 4px 2px 2px;
    color: var(--text);
    font-family: var(--font-ui);
    font-size: var(--fs-sm);
    line-height: 1.2;
    white-space: nowrap;
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  .pill.two {
    border-radius: 14px;
    padding-top: 3px;
    padding-bottom: 3px;
  }
  .pill.level,
  .pill.reminder {
    border-color: var(--primary);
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
  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding-right: 4px;
  }
  .line {
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 72ch;
  }
  .sub {
    color: var(--text-muted);
    font-size: var(--fs-xs, var(--fs-sm));
  }
  .see {
    flex: none;
    margin: 0;
    padding: 1px 8px;
    min-height: 0;
    font-size: var(--fs-xs, var(--fs-sm));
    line-height: 1.4;
    color: var(--primary-strong, var(--primary));
    background: var(--surface-sunken, transparent);
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    cursor: pointer;
  }
  .see:hover {
    border-color: var(--primary);
  }
  .see:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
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
    color: var(--text-muted);
    background: transparent;
    border: 1px solid transparent;
    border-radius: 50%;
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
