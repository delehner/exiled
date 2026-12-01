<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { i18n, setLocale, t } from "./lib/i18n/index.svelte";
  import GameIcon from "./lib/GameIcon.svelte";
  import { gameName } from "./lib/i18n/gameNames.svelte";
  import { iconOf, loadMoney, short } from "./lib/moneyStore.svelte";
  import { APP_ICON } from "./lib/appIcon";
  import { shortAmount, summary, TOAST_KEYS, TREND_GLYPH, TREND_KEYS } from "./lib/hud";
  import type { HudShown } from "./lib/types";
  import GuidePill from "./lib/GuidePill.svelte";
  import IconAction from "./lib/ui/IconAction.svelte";

  // The mini HUD (src-tauri/src/hud.rs): the pill of an F2 press near the cursor (exiled's
  // eye, the gear arrow and the short price; the rest in its tooltip), the inventory icons,
  // or a toast of a hotkey press. Rust places, sizes, shows and hides the window; this page
  // draws what the `hud` event says and reports the pill's drawn size (`hud_fit`), so the
  // window is exactly the pill. A click on the pill opens the overlay on that item
  // (`hud_open`). The window never takes the focus, and nothing here is sent to the game.
  let shown = $state<HudShown | null>(null);
  let fading = $state(false);
  let lastLocale: string | null | undefined;

  function apply(next: HudShown | null) {
    fading = false;
    shown = next;
    if (next && next.locale !== lastLocale) {
      lastLocale = next.locale;
      setLocale(next.locale);
    }
  }

  $effect(() => {
    const unlisten = [
      listen<HudShown>("hud", (e) => apply(e.payload)),
      listen("hud-fade", () => (fading = true)),
    ];
    invoke<HudShown | null>("get_hud")
      .then((s) => {
        if (s && !shown) apply(s);
      })
      .catch((e) => console.warn("could not read the mini HUD", e));
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  // The currency icons come with the rates; answered from memory while they are fresh.
  $effect(() => {
    loadMoney();
  });

  const view = $derived(shown?.view ?? null);
  const label = $derived.by(() => {
    void i18n.locale;
    return view ? summary(view) : "";
  });

  // The window takes the pill's drawn size: after every event (a new press starts at a first
  // size in Rust) and whenever the pill changes size (the price arrives, an icon loads).
  let pill = $state<HTMLButtonElement | null>(null);
  function fit() {
    if (!pill || view?.kind !== "item") return;
    const r = pill.getBoundingClientRect();
    invoke("hud_fit", { id: view.id, width: r.width, height: r.height }).catch(() => {});
  }
  $effect(() => {
    void shown;
    fit();
  });
  $effect(() => {
    if (!pill) return;
    const observer = new ResizeObserver(() => fit());
    observer.observe(pill);
    return () => observer.disconnect();
  });

  const open = () => invoke("hud_open").catch((e) => console.warn("could not open the overlay", e));
  const hold = (on: boolean) => invoke("hud_hold", { hold: on }).catch(() => {});

  // Calibration: the window covers the game's client area exactly, so a click's offset in
  // physical pixels is its place in the client area.
  function calibrateClick(e: MouseEvent) {
    if (e.button !== 0 || (e.target as Element).closest(".ask")) return;
    const scale = window.devicePixelRatio || 1;
    invoke("inventory_calibrate_click", { x: Math.round(e.clientX * scale), y: Math.round(e.clientY * scale) }).catch((err) =>
      console.warn("could not calibrate", err),
    );
  }
  const cancelCalibration = (e: MouseEvent) => {
    e.stopPropagation();
    invoke("inventory_calibrate_cancel").catch(() => {});
  };
</script>

{#snippet amount(value: number, unit: string)}<span class="amt">{shortAmount(value)}</span><GameIcon url={iconOf(unit)} alt={gameName(unit)} size="1em"
    >{#snippet fallback()}<abbr title={gameName(unit)}>{short(unit)}</abbr>{/snippet}</GameIcon
  >{/snippet}

{#if view?.kind === "item"}
  <button
    bind:this={pill}
    class="pill"
    class:fading
    title={`${label}\n${t("hud.open")}`}
    aria-label={`${label}. ${t("hud.open")}`}
    onclick={open}
    onpointerenter={() => hold(true)}
    onpointerleave={() => hold(false)}
  >
    <img class="eye" class:pulse={view.loading} src={APP_ICON} alt="" width="18" height="18" draggable="false" />
    {#if view.verdict}
      <span class="trend {view.verdict.trend}" aria-hidden="true">{TREND_GLYPH[view.verdict.trend]}</span>
    {/if}
    {#if !view.loading}
      {#if view.price}
        <span class="price">{@render amount(view.price.each.amount, view.price.each.unit)}</span>
      {:else}
        <span class="none" aria-hidden="true">—</span>
      {/if}
    {/if}
  </button>
{:else if view?.kind === "toast"}
  <div class="toast" class:fading class:good={view.toast === "filled" || view.toast === "calibrated" || view.toast === "open_inventory"}>
    <span class="g" aria-hidden="true">{view.toast === "filled" || view.toast === "calibrated" ? "✓" : view.toast === "open_inventory" ? "→" : "!"}</span>
    <span class="t">{t(TOAST_KEYS[view.toast])}</span>
  </div>
{:else if view?.kind === "inventory"}
  <div class="grid" class:fading style:--cols={view.columns} style:--rows={view.rows} aria-hidden="true">
    {#each view.cells as cell (`${cell.column}:${cell.row}`)}
      <span class="cell" style:grid-column={cell.column + 1} style:grid-row={cell.row + 1}>
        <span class="tag {cell.trend ?? ''}">
          <img class="eye" src={APP_ICON} alt="" width="12" height="12" draggable="false" />
          {#if cell.trend}<b>{TREND_GLYPH[cell.trend]}</b>{/if}
          {#if cell.price}<span class="price">{@render amount(cell.price.amount, cell.price.unit)}</span>{/if}
          {#if !cell.trend && !cell.price}<b class="none">·</b>{/if}
        </span>
      </span>
    {/each}
  </div>
{:else if view?.kind === "guide"}
  {#key view.id}<GuidePill id={view.id} prompt={view.prompt} {fading} />{/key}
{:else if view?.kind === "calibrate"}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="calibrate" onclick={calibrateClick}>
    <div class="ask">
      <span class="step">{view.step + 1}/2</span>
      <span>{t(view.step === 0 ? "hud.calibrate.first" : "hud.calibrate.last")}</span>
      <IconAction icon="close" label={t("hud.calibrate.cancel")} onclick={cancelCalibration} />
    </div>
  </div>
{/if}
<p class="sr" role="status" aria-live="polite">{label}</p>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
    user-select: none;
  }
  .pill,
  .toast {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text);
    font-family: var(--font-ui);
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  .toast {
    width: 100vw;
    height: 100vh;
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius);
    box-shadow: var(--frame-sm);
  }
  /* The pill: drawn at its own size in the top-left corner, and the window takes exactly
     that size (hud_fit), so its shadows stay inside. */
  .pill {
    position: fixed;
    top: 0;
    left: 0;
    width: max-content;
    height: 24px;
    gap: 5px;
    margin: 0;
    padding: 0 8px 0 2px;
    white-space: nowrap;
    font-size: var(--fs-sm);
    /* The HUD keeps its own type (hud_fit measures it): not the site's button font of theme.css. */
    font-weight: 400;
    letter-spacing: normal;
    line-height: 1;
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius-pill);
    cursor: pointer;
  }
  .pill:hover {
    border-color: var(--ui-border-hot);
    box-shadow: inset 0 0 6px -1px var(--glow);
  }
  .pill:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .eye {
    flex: none;
    display: block;
    width: 18px;
    height: 18px;
    border-radius: 50%;
  }
  .eye.pulse {
    animation: pulse 1.1s ease-in-out infinite;
  }
  .fading {
    opacity: 0;
  }
  .trend {
    flex: none;
    font-size: var(--fs-md);
    font-weight: 700;
  }
  .upgrade > b,
  .trend.upgrade {
    color: var(--success);
  }
  .same > b,
  .trend.same {
    color: var(--text-muted);
  }
  .worse > b,
  .trend.worse {
    color: var(--caution);
  }
  .price {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-variant-numeric: tabular-nums;
    color: var(--r-currency);
  }
  .price abbr {
    text-decoration: none;
    font-size: 0.85em;
    color: var(--text-muted);
  }
  .none {
    color: var(--text-muted);
  }
  .toast {
    padding: 0 var(--space-3);
    font-size: var(--fs-sm);
    color: var(--warn);
    border-color: var(--warn-line);
  }
  .toast.good {
    color: var(--success);
    border-color: var(--line-strong);
  }
  .toast .g {
    flex: none;
    font-weight: 700;
  }
  .toast .t {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(var(--cols), 1fr);
    grid-template-rows: repeat(var(--rows), 1fr);
    width: 100vw;
    height: 100vh;
    transition: opacity 0.25s ease-in;
    animation: in var(--dur) ease-out;
  }
  .cell {
    position: relative;
    min-width: 0;
    min-height: 0;
    container-type: inline-size;
  }
  /* The inventory icon: the same pill, smaller, in the cell's bottom-right corner. */
  .tag {
    position: absolute;
    right: 1px;
    bottom: 1px;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    max-width: calc(100% - 2px);
    height: 17px;
    padding: 0 4px 0 2px;
    overflow: hidden;
    white-space: nowrap;
    font-size: var(--fs-2xs);
    line-height: 1;
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius-pill);
  }
  .tag .eye {
    width: 12px;
    height: 12px;
  }
  .tag b {
    font-weight: 700;
  }
  .tag.upgrade {
    border-color: var(--success);
  }
  .tag b.none {
    color: var(--text-muted);
  }
  .tag.worse {
    border-color: var(--caution);
  }
  /* A 1080p cell (about 53 px) has room for the arrow and the price only. */
  @container (max-width: 66px) {
    .tag .eye {
      display: none;
    }
    .tag {
      padding-left: 4px;
    }
  }
  .calibrate {
    width: 100vw;
    height: 100vh;
    cursor: crosshair;
    background: color-mix(in srgb, var(--bg-solid) 30%, transparent);
  }
  .ask {
    position: absolute;
    top: var(--space-4);
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    font-size: var(--fs-md);
    color: var(--text);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius);
    box-shadow: var(--frame-sm);
    cursor: default;
  }
  .step {
    color: var(--primary-strong);
    font-weight: 700;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
      transform: scale(0.88);
    }
  }
  @keyframes in {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .pill,
    .toast {
      animation: none;
      transition: none;
    }
    .eye.pulse {
      animation-duration: 2.4s;
      transform: none;
    }
  }
</style>
