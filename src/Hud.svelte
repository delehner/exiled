<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { i18n, setLocale, t } from "./lib/i18n/index.svelte";
  import Money from "./lib/Money.svelte";
  import Icon, { type IconName } from "./lib/Icon.svelte";
  import GuidePill from "./lib/GuidePill.svelte";
  import { sourceName, summary, TOAST_KEYS, TREND_GLYPH, TREND_KEYS } from "./lib/hud";
  import type { HudShown, QuoteSource } from "./lib/types";

  // The mini HUD (src-tauri/src/hud.rs): the badge of an F2 press near the cursor, or a
  // toast of a hotkey press. Rust places, sizes, shows and hides the window; this page only
  // draws what the `hud` event says. A click on the badge opens the overlay on that item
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

  const SOURCE_ICON: Record<QuoteSource, IconName> = {
    trade: "buy",
    poe2scout: "price",
    "poe.ninja": "wealth",
    pin: "edit",
  };

  const view = $derived(shown?.view ?? null);
  const label = $derived.by(() => {
    void i18n.locale;
    return view ? summary(view) : "";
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

{#if view?.kind === "item"}
  <button
    class="badge"
    class:fading
    title={t("hud.open")}
    aria-label={`${label}. ${t("hud.open")}`}
    onclick={open}
    onpointerenter={() => hold(true)}
    onpointerleave={() => hold(false)}
  >
    {#if view.verdict}
      <span class="trend {view.verdict.trend}" title={t(TREND_KEYS[view.verdict.trend])}>{TREND_GLYPH[view.verdict.trend]}</span>
    {/if}
    <span class="body">
      <span class="name r-{view.rarity}">{view.name}</span>
      <span class="price">
        {#if view.loading}
          <span class="spin" title={t("hud.loading")}></span>
        {:else if view.price}
          <Money amount={view.price.each.amount} unit={view.price.each.unit} />
          {#if view.price.stack && view.price.total}
            <span class="x">×{view.price.stack} =</span>
            <span class="total"><Money amount={view.price.total.amount} unit={view.price.total.unit} /></span>
          {/if}
          <span class="src" title={`${sourceName(view.price.source)} · ${view.price.league}`}><Icon name={SOURCE_ICON[view.price.source]} size={14} /></span>
        {:else}
          <span class="none" title={t("hud.noPrice")}>—</span>
        {/if}
      </span>
    </span>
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
          {#if cell.trend}<b>{TREND_GLYPH[cell.trend]}</b>{/if}
          {#if cell.price}<Money amount={cell.price.amount} unit={cell.price.unit} />{/if}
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
      <button onclick={cancelCalibration}>{t("hud.calibrate.cancel")}</button>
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
  .badge,
  .toast {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100vw;
    height: 100vh;
    padding: 0 var(--space-3) 0 var(--space-2);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame-sm);
    color: var(--text);
    font-family: var(--font-ui);
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  .badge {
    cursor: pointer;
    text-align: left;
  }
  .badge:hover {
    border-color: var(--primary);
    box-shadow: inset 0 0 0 2px var(--surface), 0 0 12px -2px var(--glow);
  }
  .badge:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .fading {
    opacity: 0;
  }
  .trend {
    flex: none;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 1px solid currentColor;
    border-radius: var(--radius);
    font-size: var(--fs-xl);
    font-weight: 700;
    line-height: 1;
    background: color-mix(in srgb, currentColor 12%, var(--surface-sunken));
  }
  .trend.upgrade {
    color: var(--success);
  }
  .trend.same {
    color: var(--text-muted);
  }
  .trend.worse {
    color: var(--caution);
  }
  .body {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    gap: 1px;
  }
  .name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text);
  }
  .r-rare {
    color: var(--r-rare);
  }
  .r-unique {
    color: var(--r-unique);
  }
  .r-magic {
    color: var(--r-magic);
  }
  .r-currency,
  .r-gem {
    color: var(--r-currency);
  }
  .price {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 20px;
    font-size: var(--fs-md);
    font-variant-numeric: tabular-nums;
    color: var(--r-currency);
    white-space: nowrap;
  }
  .x,
  .none {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
  .total {
    color: var(--text);
  }
  .src {
    margin-left: auto;
    color: var(--text-muted);
  }
  .spin {
    width: 14px;
    height: 14px;
    border: 2px solid var(--line-strong);
    border-top-color: var(--primary);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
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
  }
  .tag {
    position: absolute;
    right: 1px;
    bottom: 1px;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    max-width: calc(100% - 2px);
    padding: 0 3px;
    overflow: hidden;
    white-space: nowrap;
    font-size: var(--fs-2xs);
    line-height: 1.3;
    color: var(--r-currency);
    background: var(--bg-soft);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .tag b {
    font-weight: 700;
  }
  .tag.upgrade {
    border-color: var(--success);
  }
  .tag.upgrade b {
    color: var(--success);
  }
  .tag b.none {
    color: var(--text-muted);
  }
  .tag.same b {
    color: var(--text-muted);
  }
  .tag.worse {
    border-color: var(--caution);
  }
  .tag.worse b {
    color: var(--caution);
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
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame-sm);
    cursor: default;
  }
  .step {
    color: var(--primary-strong);
    font-weight: 700;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes in {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .badge,
    .toast {
      animation: none;
      transition: none;
    }
    .spin {
      animation-duration: 2.4s;
    }
  }
</style>
