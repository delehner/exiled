<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { i18n, t } from "./i18n/index.svelte";
  import { APP_ICON } from "./appIcon";
  import { HIGHLIGHT_KEYS, highlightText, pillRows, promptLines, type GuidePrompt } from "./activeGuide";
  import { HIGHLIGHT_ICON } from "./hud";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import type { GuideLayout } from "./types";

  // One prompt of the active guide (change `active-guide`) in the mini HUD, the same layout
  // for every kind: exiled's eye, two lines (a bright title, a muted detail) and ✓ ✕. A
  // click on the text opens the Guide tab when the prompt has one. Rust places it (where the
  // player left it, else 20% down the game) and keeps it until ✓, ✕ or the log resolves it;
  // this only draws it, reports its drawn size once (`hud_guide_fit`: Rust then sizes the
  // window to it and shows it; it never resizes again for the same pill, so there is no
  // resize loop) and offers the Guide tab on the text. Nothing here is sent to the game.
  // The pill is drawn at its full width whatever the window's size (no max-width tied to
  // the window): a window still at an older view's size must not make it measure narrow.
  // A place (zone, town, map, content area; change `guide-full-highlights`) lists its
  // highlights under the title: the first three (not done first, then by priority) with a
  // glyph per kind, done ones ticked, and "+N" that opens the rest. The rest is laid out
  // from the start (zero height, hidden), so the width never changes; the page measures
  // both heights once with the fit, and opening asks Rust for the measured height first
  // (`hud_guide_expand`, one window move, no new measure), so nothing is cut or flickers.
  // Change `guide-window`: a click on a row ticks or unticks it (`active_guide_tick`); the
  // layout button switches to a narrow, tall panel with every highlight (Rust shows it
  // again as a new pill); "Move" unlocks the window: dragging it (or the panel's bottom
  // grip) reports the pointer to Rust (`hud_guide_drag`), which moves the window inside
  // the game and saves the place. The window never takes the focus.
  let {
    id,
    prompt,
    fading = false,
    layout = "horizontal",
    unlocked = false,
  }: { id: number; prompt: GuidePrompt; fading?: boolean; layout?: GuideLayout; unlocked?: boolean } = $props();

  const vertical = $derived(layout === "vertical");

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

  // The vertical panel lists every highlight; the pill the first three and "+N".
  const rows = $derived.by(() => {
    const all = prompt.highlights ?? [];
    return vertical ? { shown: all, more: [] } : pillRows(all);
  });
  const allDone = $derived(rows.shown.length > 0 && rows.shown.every((h) => h.done));
  let expanded = $state(false);
  let busy = false;
  // The panel fills its window once Rust sized it (the rows scroll if it is shorter).
  let fitted = $state(false);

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
        invoke("hud_guide_fit", { id, width: r.width, height: r.height, expandedHeight: r.height + extra })
          .catch(() => {})
          .finally(() => {
            if (!cancelled) fitted = true;
          });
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
  // in the guide, ✕ hides it until the next zone or level (the zone guide hotkey brings it back).
  const done = () => invoke("active_guide_done", { key: prompt.key }).catch((e) => console.warn("could not mark it done", e));
  const dismiss = () =>
    invoke("active_guide_dismiss", { key: prompt.key }).catch((e) => console.warn("could not dismiss it", e));
  // A click on a row: done or not, whatever the log says (kept for the character).
  const tick = (hid: string, now: boolean) =>
    invoke("active_guide_tick", { id: hid, done: !now }).catch((e) => console.warn("could not tick it", e));
  const switchLayout = () =>
    invoke("hud_guide_layout", { layout: vertical ? "horizontal" : "vertical" }).catch((e) => console.warn("could not switch the layout", e));
  const toggleMove = () => invoke("hud_guide_unlock", { id, unlocked: !unlocked }).catch((e) => console.warn("could not unlock it", e));

  // The drag: the pointer's screen position goes to Rust, in order (one call at a time,
  // moves coalesced to the latest), and Rust moves the window.
  let drag: { resize: boolean; pointer: number } | null = $state(null);
  let chain: Promise<unknown> = Promise.resolve();
  let latest: [number, number] | null = null;
  let queued = false;
  function send(phase: "start" | "move" | "end", resize: boolean, x: number, y: number) {
    if (!Number.isFinite(x) || !Number.isFinite(y)) return;
    if (phase === "move") {
      latest = [x, y];
      if (queued) return;
      queued = true;
      chain = chain
        .then(() => {
          queued = false;
          const at = latest;
          latest = null;
          return at ? invoke("hud_guide_drag", { id, phase, resize, x: at[0], y: at[1] }) : undefined;
        })
        .catch(() => {});
      return;
    }
    chain = chain.then(() => invoke("hud_guide_drag", { id, phase, resize, x, y })).catch(() => {});
  }
  function startDrag(e: PointerEvent, resize: boolean) {
    if (!unlocked || e.button !== 0 || drag) return;
    if (!resize && (e.target as HTMLElement | null)?.closest("button")) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    drag = { resize, pointer: e.pointerId };
    send("start", resize, e.screenX, e.screenY);
  }
  function moveDrag(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    send("move", drag.resize, e.screenX, e.screenY);
  }
  function endDrag(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    const resize = drag.resize;
    drag = null;
    send("end", resize, e.screenX, e.screenY);
  }
</script>

{#snippet row(h: (typeof rows.shown)[number], more: boolean)}
  <li class="row" class:more class:done={h.done} aria-hidden={more && !expanded ? "true" : undefined}>
    <button
      class="tick"
      onclick={() => tick(h.id, h.done)}
      title={`${highlightText(h)}\n${t("activeGuide.tickRow")}`}
      aria-pressed={h.done}
      tabindex={more && !expanded ? -1 : undefined}
    >
      <span class="glyph {h.kind}" role="img" aria-label={t(HIGHLIGHT_KEYS[h.kind])}><LucideIcon name={h.done ? "check" : HIGHLIGHT_ICON[h.kind]} size={16} stroke={2.25} /></span>
      <span class="text">{highlightText(h)}</span>
    </button>
  </li>
{/snippet}

<!-- The guide window is a compact sibling of the overlay (change hud-main-design): the main
     window's panel (.x-panel), its header bar (.x-head) with the eye (.x-logo) and a Cinzel
     title (.x-display), the header's icon buttons (IconAction), and body text at --fs-body. -->
<div
  bind:this={pill}
  class="pill x-panel {prompt.category}"
  class:list={rows.shown.length > 0}
  class:vertical
  class:fitted={vertical && fitted}
  class:unlocked
  class:dragging={drag !== null}
  class:expanded
  class:fading
  role="status"
  {title}
  onpointerdown={(e) => startDrag(e, false)}
  onpointermove={moveDrag}
  onpointerup={endDrag}
  onpointercancel={endDrag}
>
  <div class="bar x-head">
    <img class="x-logo eye" src={APP_ICON} alt="" width="24" height="24" draggable="false" />
    {#if prompt.guide}
      <button class="x-display head open" onclick={openGuide} title={t("activeGuide.openGuide")} aria-label={`${lines.filter(Boolean).join(". ")}. ${t("activeGuide.openGuide")}`}>{lines[0]}</button>
    {:else}
      <span class="x-display head">{lines[0]}</span>
    {/if}
    <span class="acts">
      <IconAction
        icon={vertical ? "arrow-left-right" : "list"}
        size={20}
        label={vertical ? t("activeGuide.horizontal") : t("activeGuide.vertical")}
        onclick={switchLayout}
      />
      <IconAction
        icon={unlocked ? "unlock" : "move"}
        size={20}
        pressed={unlocked}
        label={unlocked ? t("activeGuide.lock") : t("activeGuide.move")}
        tip={unlocked ? t("activeGuide.lock") : `${t("activeGuide.move")}: ${t("activeGuide.moveHint")}`}
        onclick={toggleMove}
      />
      <IconAction icon="check" tone="ok" size={20} label={t("activeGuide.done")} tip={t("activeGuide.doneHint")} onclick={done} />
      <IconAction icon="x" size={20} label={t("activeGuide.dismiss")} tip={t("activeGuide.dismissHint")} onclick={dismiss} />
    </span>
  </div>
  {#if lines[1] || rows.shown.length > 0}
    <div class="copy">
      {#if lines[1] && (vertical || rows.shown.length === 0)}
        {#if prompt.guide}
          <button class="line sub open" tabindex="-1" aria-hidden="true" onclick={openGuide}>{lines[1]}</button>
        {:else}
          <span class="line sub">{lines[1]}</span>
        {/if}
      {/if}
      {#if rows.shown.length > 0}
        <ul class="rows" aria-label={allDone ? t("activeGuide.allDone") : lines[0]}>
          {#each rows.shown as h (h.id)}{@render row(h, false)}{/each}
          {#each rows.more as h (h.id)}{@render row(h, true)}{/each}
        </ul>
      {/if}
      {#if rows.more.length > 0}
        <button class="x-chip toggle" onclick={toggle} aria-expanded={expanded}>
          <LucideIcon name={expanded ? "minus" : "plus"} size={16} />{expanded ? t("activeGuide.less") : t("activeGuide.more", { count: rows.more.length })}
        </button>
      {/if}
    </div>
  {/if}
  {#if vertical && unlocked}
    <!-- The panel's bottom edge: drag to resize (only while unlocked). -->
    <span
      class="grip"
      role="separator"
      aria-orientation="horizontal"
      title={t("activeGuide.resize")}
      onpointerdown={(e) => {
        e.stopPropagation();
        startDrag(e, true);
      }}
      onpointermove={moveDrag}
      onpointerup={endDrag}
      onpointercancel={endDrag}
    ></span>
  {/if}
</div>

<style>
  /* The main window in small (change hud-main-design): .x-panel frame, .x-head bar with the
     eye and a Cinzel title, IconAction buttons, body at --fs-body. Drawn at its own size in the
     top-left corner; the window takes exactly that size (hud_guide_fit). */
  .pill {
    position: fixed;
    top: 0;
    left: 0;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    width: max-content;
    min-width: 360px;
    max-width: 100vw;
    margin: 0;
    overflow: hidden;
    color: var(--text);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    letter-spacing: normal;
    line-height: var(--line-height);
    white-space: nowrap;
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  .fading {
    opacity: 0;
  }
  .bar {
    flex: none;
    gap: var(--gap-2);
    padding: 2px 4px 2px var(--gap-3);
  }
  .head {
    flex: 1;
    min-width: 0;
    max-width: 60ch;
    overflow: hidden;
    text-overflow: ellipsis;
    padding: 0;
    font-size: var(--fs-label);
    line-height: 1.3;
    text-align: left;
    background: none;
    border: 0;
    border-radius: 0;
  }
  .head.open {
    cursor: pointer;
  }
  .head.open:hover {
    color: var(--primary-strong);
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
    box-shadow: none;
  }
  .acts {
    flex: none;
    display: flex;
    gap: 0;
  }
  .copy {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--gap-1);
    min-height: 0;
    padding: var(--gap-2) var(--screen-pad) var(--gap-3);
  }
  .line {
    max-width: 60ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub {
    margin: 0;
    padding: 0;
    font: inherit;
    letter-spacing: inherit;
    color: var(--text-muted);
    text-align: left;
    background: none;
    border: 0;
    border-radius: 0;
  }
  .sub.open {
    cursor: pointer;
  }
  .sub.open:hover {
    color: var(--text);
    box-shadow: none;
  }
  .rows {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* Every row is one line (the window height is measured once: a row must never wrap,
     also after a tick reorders them); the full text is in its title. 90ch fits every
     highlight of the data (crates/guide data test `pill_rows_fit_on_one_line`). */
  .row {
    display: flex;
    white-space: nowrap;
    height: 26px;
    line-height: 26px;
    font-size: var(--fs-body);
    color: var(--text);
  }
  /* The whole row is the tick button (change `guide-window`). */
  .tick {
    display: flex;
    align-items: baseline;
    gap: var(--gap-2);
    min-width: 0;
    min-height: 0;
    margin: 0;
    padding: 0;
    font: inherit;
    letter-spacing: inherit;
    line-height: inherit;
    color: inherit;
    text-align: left;
    background: none;
    border: 0;
    border-radius: 0;
    cursor: pointer;
  }
  .tick:hover .text {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
  }
  .tick:hover {
    color: inherit;
    box-shadow: none;
  }
  .tick:focus-visible,
  .head.open:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
    border-radius: var(--radius-sm);
  }
  /* Laid out from the start for the width; zero height and hidden until opened. */
  .row.more {
    height: 0;
    overflow: hidden;
    visibility: hidden;
  }
  .expanded .row.more {
    height: 26px;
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
    display: inline-grid;
    place-items: center;
    align-self: center;
    width: 16px;
    color: var(--primary-strong);
  }
  .glyph.reward,
  .glyph.trial {
    color: var(--amber);
  }
  .glyph.danger,
  .glyph.boss {
    color: var(--red);
  }
  .row.done .glyph {
    color: var(--good);
  }
  .text {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    max-width: 90ch;
  }
  /* "+N": the main window's chip, compact. */
  .toggle {
    min-height: 30px;
    margin-top: var(--gap-1);
    padding: 0 10px;
    font-size: var(--fs-secondary);
    color: var(--text-2);
  }
  /* Unlocked (change `guide-window`): a gold dashed edge and the move cursor; the buttons
     keep theirs. */
  .pill.unlocked {
    outline: 1px dashed var(--primary-strong);
    outline-offset: -4px;
    cursor: move;
    touch-action: none;
    user-select: none;
  }
  .pill.dragging {
    cursor: grabbing;
  }
  /* The vertical panel: narrow and tall, every highlight on its own line (wrapping), the
     title and the detail wrapping too. Measured at its content's height; once Rust sized the
     window (the player's height, or the content's), it fills it and the rows scroll. */
  .pill.vertical {
    width: 360px;
    min-width: 0;
    white-space: normal;
  }
  .pill.vertical.fitted {
    height: 100vh;
  }
  .vertical .head,
  .vertical .line {
    max-width: none;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .vertical .copy {
    flex: 1;
  }
  .vertical .rows {
    gap: var(--gap-1);
    align-self: stretch;
  }
  .vertical.fitted .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .vertical .row {
    height: auto;
    line-height: 1.35;
    white-space: normal;
  }
  .vertical .glyph {
    align-self: flex-start;
    margin-top: 3px;
  }
  .vertical .text {
    max-width: none;
    white-space: normal;
    overflow: visible;
    overflow-wrap: anywhere;
  }
  .grip {
    position: absolute;
    left: 50%;
    bottom: 2px;
    width: 40px;
    height: 6px;
    margin-left: -20px;
    border-top: 2px solid var(--primary-strong);
    border-bottom: 2px solid var(--primary-strong);
    cursor: ns-resize;
    touch-action: none;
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
