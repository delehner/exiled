<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { i18n, t } from "./i18n/index.svelte";
  import { APP_ICON } from "./appIcon";
  import { HIGHLIGHT_GLYPH, HIGHLIGHT_KEYS, highlightText, pillRows, promptLines, type GuidePrompt } from "./activeGuide";

  // One prompt of the active guide (change `active-guide`) in the mini HUD, the same layout
  // for every kind: exiled's eye, two lines (a bright title, a muted detail) and ✓ ✕. A
  // click on the text opens the Guide tab when the prompt has one. Rust places it 20% down
  // the game and keeps it until ✓, ✕ or the log resolves it; this only draws it,
  // reports its drawn size once (`hud_guide_fit`: Rust then sizes the window to it and shows
  // it; it never resizes again for the same pill, so there is no resize loop) and offers
  // the Guide tab on the text. Nothing here is sent to the game.
  // The pill is drawn at its full width whatever the window's size (no max-width tied to
  // the window): a window still at an older view's size must not make it measure narrow.
  // A place (zone, town, map, content area; change `guide-full-highlights`) lists its
  // highlights under the title: the first three (not done first, then by priority) with a
  // glyph per kind, done ones ticked, and "+N" that opens the rest. The rest is laid out
  // from the start (zero height, hidden), so the width never changes; the page measures
  // both heights once with the fit, and opening asks Rust for the measured height first
  // (`hud_guide_expand`, one window move, no new measure), so nothing is cut or flickers.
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

  const rows = $derived(pillRows(prompt.highlights ?? []));
  const allDone = $derived(rows.shown.length > 0 && rows.shown.every((h) => h.done));
  let expanded = $state(false);
  let busy = false;

  let pill = $state<HTMLElement | null>(null);
  // Measured once per pill, after the fonts are in (a fallback font would measure narrow),
  // on the next frame. No ResizeObserver: the window's resize must never measure again.
  // The height with every highlight is the short one plus the hidden rows' own heights.
  $effect(() => {
    const el = pill;
    if (!el) return;
    let cancelled = false;
    const fontsReady = document.fonts?.ready ?? Promise.resolve();
    fontsReady.then(() =>
      requestAnimationFrame(() => {
        if (cancelled) return;
        const r = el.getBoundingClientRect();
        let extra = 0;
        el.querySelectorAll<HTMLElement>(".row.more").forEach((row) => (extra += row.scrollHeight));
        invoke("hud_guide_fit", { id, width: r.width, height: r.height, expandedHeight: r.height + extra }).catch(() => {});
      }),
    );
    return () => {
      cancelled = true;
    };
  });

  // Opening: the window grows first (Rust, measured height), then the rows show. Closing:
  // the rows hide first, then the window shrinks on the next frame (a shrink the per-second
  // budget refused is retried by Rust until the window is short again).
  async function toggle() {
    if (busy) return;
    busy = true;
    try {
      if (!expanded) {
        const ok = await invoke<boolean>("hud_guide_expand", { id, expanded: true }).catch(() => false);
        if (ok) expanded = true;
      } else {
        expanded = false;
        await new Promise((r) => requestAnimationFrame(() => r(null)));
        await invoke("hud_guide_expand", { id, expanded: false }).catch(() => false);
      }
    } finally {
      busy = false;
    }
  }

  const openGuide = () => invoke("hud_open_guide").catch((e) => console.warn("could not open the guide", e));
  // The prompt stays until one of these (or the log shows it done): ✓ marks the step done
  // in the guide, ✕ hides it until the next zone or level.
  const done = () => invoke("active_guide_done", { key: prompt.key }).catch((e) => console.warn("could not mark it done", e));
  const dismiss = () =>
    invoke("active_guide_dismiss", { key: prompt.key }).catch((e) => console.warn("could not dismiss it", e));
</script>

{#snippet row(h: (typeof rows.shown)[number], more: boolean)}
  <li class="row" class:more class:done={h.done} aria-hidden={more && !expanded ? "true" : undefined}>
    <span class="glyph {h.kind}" title={t(HIGHLIGHT_KEYS[h.kind])} aria-label={t(HIGHLIGHT_KEYS[h.kind])}>{h.done ? "✓" : HIGHLIGHT_GLYPH[h.kind]}</span>
    <span class="text" title={highlightText(h)}>{highlightText(h)}</span>
  </li>
{/snippet}

<div bind:this={pill} class="pill {prompt.category}" class:list={rows.shown.length > 0} class:expanded class:fading role="status" {title}>
  <img class="eye" src={APP_ICON} alt="" width="18" height="18" draggable="false" />
  {#if rows.shown.length > 0}
    <div class="copy">
      {#if prompt.guide}
        <button class="line head open" onclick={openGuide} title={t("activeGuide.openGuide")} aria-label={`${lines[0]}. ${t("activeGuide.openGuide")}`}>{lines[0]}</button>
      {:else}
        <span class="line head">{lines[0]}</span>
      {/if}
      <ul class="rows" aria-label={allDone ? t("activeGuide.allDone") : lines[0]}>
        {#each rows.shown as h (h.id)}{@render row(h, false)}{/each}
        {#each rows.more as h (h.id)}{@render row(h, true)}{/each}
      </ul>
      {#if rows.more.length > 0}
        <button class="toggle" onclick={toggle} aria-expanded={expanded}>
          {expanded ? t("activeGuide.less") : t("activeGuide.more", { count: rows.more.length })}
        </button>
      {/if}
    </div>
  {:else if prompt.guide}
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
  /* A place with highlights: title, rows, "+N"; the acts stay at the top right. */
  .pill.list {
    align-items: flex-start;
    height: auto;
    min-height: 38px;
    padding: 5px 6px 5px 5px;
    border-radius: var(--ui-radius);
  }
  .pill.list .eye {
    margin-top: 1px;
  }
  .pill.list .acts {
    margin-top: -1px;
  }
  .head {
    margin: 0;
    padding: 0;
    font: inherit;
    font-weight: 600;
    letter-spacing: inherit;
    color: inherit;
    text-align: left;
    background: none;
    border: 0;
    border-radius: 0;
  }
  .head.open {
    cursor: pointer;
  }
  .head.open:hover {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 2px;
    box-shadow: none;
  }
  .rows {
    display: flex;
    flex-direction: column;
    margin: 2px 0 0;
    padding: 0;
    list-style: none;
  }
  /* Every row is one line (the window height is measured once: a row must never wrap,
     also after a tick reorders them); the full text is in its title. 90ch fits every
     highlight of the data (crates/guide data test `pill_rows_fit_on_one_line`). */
  .row {
    display: flex;
    align-items: baseline;
    gap: 5px;
    white-space: nowrap;
    height: 16px;
    line-height: 16px;
    font-size: var(--fs-xs, var(--fs-sm));
    color: var(--text);
  }
  /* Laid out from the start for the width; zero height and hidden until opened. */
  .row.more {
    height: 0;
    overflow: hidden;
    visibility: hidden;
  }
  .expanded .row.more {
    height: auto;
    visibility: visible;
  }
  .row.done {
    color: var(--text-muted);
  }
  .row.done .text {
    text-decoration: line-through;
    text-decoration-color: var(--line-strong);
  }
  .glyph {
    flex: none;
    width: 12px;
    text-align: center;
    color: var(--primary-strong, var(--text-muted));
    font-size: 11px;
  }
  .glyph.reward,
  .glyph.trial {
    color: var(--warning, var(--primary-strong));
  }
  .glyph.danger,
  .glyph.boss {
    color: var(--danger, var(--text));
  }
  .row.done .glyph {
    color: var(--success);
  }
  .text {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    max-width: 90ch;
  }
  .toggle {
    margin: 1px 0 0 17px;
    padding: 0;
    min-height: 0;
    font: inherit;
    font-size: var(--fs-xs, var(--fs-sm));
    letter-spacing: inherit;
    color: var(--text-muted);
    background: none;
    border: 0;
    cursor: pointer;
  }
  .toggle:hover {
    color: var(--text);
    box-shadow: none;
  }
  .toggle:focus-visible,
  .head.open:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
    border-radius: 4px;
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
