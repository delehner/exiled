<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { i18n, setLocale, t } from "./lib/i18n/index.svelte";
  import GameIcon from "./lib/GameIcon.svelte";
  import { gameName } from "./lib/i18n/gameNames.svelte";
  import { iconOf, loadMoney, short } from "./lib/moneyStore.svelte";
  import { APP_ICON } from "./lib/appIcon";
  import { iconSummary, shortAmount, summary, TOAST_KEYS, toastIcon, TREND_ICON } from "./lib/hud";
  import LucideIcon from "./lib/ui/LucideIcon.svelte";
  import type { HudIcon, HudShown } from "./lib/types";
  import GuidePill from "./lib/GuidePill.svelte";
  import PickPrompt from "./lib/PickPrompt.svelte";
  import IconAction from "./lib/ui/IconAction.svelte";

  // The mini HUD (src-tauri/src/hud.rs): the pill of an F2 press near the cursor (exiled's
  // eye, the gear arrow and the short price; the rest in its tooltip), the inventory icons,
  // a toast of a hotkey press, the guide window or the "which character?" question. Each has
  // a window of its own running this page (change independent-overlay-windows), so they
  // open and close on their own; this page draws only the `hud` events addressed to its
  // window. Rust places, sizes, shows and hides the windows; this page reports the pill's
  // drawn size (`hud_fit`), so the window is exactly the pill. A click on the pill opens the
  // overlay on that item (`hud_open`). No window takes the focus, and nothing here is sent
  // to the game.
  let shown = $state<HudShown | null>(null);
  let fading = $state(false);
  let lastLocale: string | null | undefined;
  const me = getCurrentWindow().label;
  // An event for another HUD window (the design preview's fixtures name none).
  const mine = (target: string | null | undefined) => !target || target === me;

  function apply(next: HudShown | null) {
    if (next && !mine(next.window)) return;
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
      listen<string | null>("hud-fade", (e) => {
        if (mine(e.payload)) fading = true;
      }),
    ];
    invoke<HudShown | null>("get_hud")
      .then((s) => {
        if (s && !shown) apply(s);
      })
      .catch((e) => console.warn("could not read the mini HUD", e));
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  // A press waiting for the trade rate limit (`trade-wait`, seconds left; 0 = over): the
  // loading pill counts it down instead of failing (B3; queued by Pricer::queued).
  let waitUntil = $state(0);
  let nowMs = $state(Date.now());
  const waitSecs = $derived(Math.max(0, Math.ceil((waitUntil - nowMs) / 1000)));
  $effect(() => {
    const unlisten = listen<number>("trade-wait", (e) => {
      waitUntil = e.payload > 0 ? Date.now() + e.payload * 1000 : 0;
      nowMs = Date.now();
    });
    return () => void unlisten.then((f) => f());
  });
  $effect(() => {
    if (waitUntil <= Date.now()) return;
    const timer = setInterval(() => {
      nowMs = Date.now();
      if (nowMs >= waitUntil) clearInterval(timer);
    }, 250);
    return () => clearInterval(timer);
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

  // The inventory icons: the window covers the equipment and the grid, and lets clicks
  // through except on the icons. Rust hit-tests the cursor against where they are drawn
  // (`hud_icons_fit`, CSS pixels from the window's corner), so a click elsewhere reaches the
  // game; a click on an icon opens that press's stored result (`inventory_open`).
  let grid = $state<HTMLDivElement | null>(null);
  function fitIcons() {
    if (!grid || view?.kind !== "inventory") return;
    const rects = [...grid.querySelectorAll<HTMLElement>(".tag")].map((el) => {
      const r = el.getBoundingClientRect();
      return [r.left, r.top, r.width, r.height];
    });
    invoke("hud_icons_fit", { rects }).catch(() => {});
  }
  $effect(() => {
    void shown;
    fitIcons();
  });
  $effect(() => {
    if (!grid) return;
    const observer = new ResizeObserver(() => fitIcons());
    observer.observe(grid);
    grid.querySelectorAll(".tag").forEach((el) => observer.observe(el));
    return () => observer.disconnect();
  });
  const openIcon = (icon: HudIcon) =>
    invoke("inventory_open", { id: icon.id, slot: icon.slot }).catch((e) => console.warn("could not open the item", e));
  // The verdict's tone on the v2 badge (.x-badge.good / .amber), as in the overlay's chips.
  const TONE: Record<string, string> = { upgrade: "good", same: "", worse: "amber" };
  const iconLabel = (icon: HudIcon) => `${iconSummary(icon)}. ${t("hud.open")}`;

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
    class="pill x-badge {TONE[view.verdict?.trend ?? 'same']} {view.verdict?.trend ?? ''}"
    class:fading
    title={`${label}\n${t("hud.open")}`}
    aria-label={`${label}. ${t("hud.open")}`}
    onclick={open}
    onpointerenter={() => hold(true)}
    onpointerleave={() => hold(false)}
  >
    <img class="x-logo eye" class:pulse={view.loading} src={APP_ICON} alt="" width="20" height="20" draggable="false" />
    {#if view.verdict}
      <span class="trend {view.verdict.trend}"><LucideIcon name={TREND_ICON[view.verdict.trend]} size={16} stroke={2.5} /></span>
    {/if}
    {#if view.loading && waitSecs > 0}
      <span class="wait" title={t("trade.waiting", { seconds: waitSecs })}>{t("hud.wait", { seconds: waitSecs })}</span>
    {/if}
    {#if !view.loading}
      {#if view.price}
        <span class="price">{@render amount(view.price.each.amount, view.price.each.unit)}</span>
      {:else}
        <span class="none" aria-hidden="true"><LucideIcon name="minus" size={16} /></span>
      {/if}
    {/if}
  </button>
{:else if view?.kind === "toast"}
  <div class="toast" class:fading class:good={view.toast === "filled" || view.toast === "calibrated" || view.toast === "open_inventory" || view.toast === "values_on" || view.toast === "values_off"}>
    <span class="g"><LucideIcon name={toastIcon(view.toast)} size={18} /></span>
    <span class="t">{t(TOAST_KEYS[view.toast])}</span>
  </div>
{:else if view?.kind === "inventory"}
  <div class="grid" class:fading bind:this={grid}>
    {#each view.icons as icon (`${icon.id ?? icon.slot}:${icon.area.join(",")}`)}
      <span
        class="cell"
        class:equipped={icon.equipped}
        style:left="{icon.area[0]}%"
        style:top="{icon.area[1]}%"
        style:width="{icon.area[2]}%"
        style:height="{icon.area[3]}%"
      >
        <button class="tag x-badge {TONE[icon.trend ?? 'same']} {icon.trend ?? ''}" title={iconLabel(icon)} aria-label={iconLabel(icon)} onclick={() => openIcon(icon)}>
          <img class="x-logo eye" src={APP_ICON} alt="" width="18" height="18" draggable="false" />
          {#if icon.trend}<b class="ti"><LucideIcon name={TREND_ICON[icon.trend]} size={14} stroke={2.75} /></b>{/if}
          {#if icon.price}<span class="price">{@render amount(icon.price.amount, icon.price.unit)}</span>{/if}
          {#if !icon.trend && !icon.price}<b class="none" aria-hidden="true"><LucideIcon name="minus" size={14} /></b>{/if}
        </button>
      </span>
    {/each}
    {#if view.notice}
      <!-- F10 with the panel open: the icons are drawn again at once, the words over them. -->
      <div class="notice" aria-hidden="true">
        <span class="g"><LucideIcon name={toastIcon(view.notice)} size={18} /></span>
        <span class="t">{t(TOAST_KEYS[view.notice])}</span>
      </div>
    {/if}
  </div>
{:else if view?.kind === "guide"}
  {#key view.id}<GuidePill id={view.id} prompt={view.prompt} {fading} layout={view.layout ?? "horizontal"} unlocked={view.unlocked ?? false} />{/key}
{:else if view?.kind === "pick"}
  {#key view.id}<PickPrompt id={view.id} choices={view.choices} {fading} />{/key}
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
  /* In-game windows use the overlay's own primitives (change hud-main-design): the F2 pill and
     the inventory icons are the v2 badge (.x-badge, tinted .good / .amber by the verdict), with
     exiled's eye as the header draws it (.x-logo); text never under --hud-fs-sm (14 px). */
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
    gap: var(--gap-2);
    color: var(--text);
    font-family: var(--font-ui);
    animation: in var(--dur) ease-out;
    transition: opacity 0.25s ease-in;
  }
  /* The toast: drawn at its own size in the top-left corner of its window (hud.rs
     TOAST_BOX, the largest toast), its words wrapping instead of being cut (QA B12). */
  .toast {
    display: inline-flex;
    max-width: 100vw;
    max-height: 100vh;
    min-height: 40px;
    border: 1px solid var(--line-strong);
    box-shadow: var(--frame-sm);
  }
  /* The pill: drawn at its own size in the top-left corner, and the window takes exactly
     that size (hud_fit), so its shadows stay inside. */
  .pill {
    position: fixed;
    top: 0;
    left: 0;
    width: max-content;
    height: var(--badge-h);
    min-height: 0;
    gap: 6px;
    margin: 0;
    padding: 0 10px 0 3px;
    font-size: var(--hud-fs);
    font-weight: 400;
    letter-spacing: normal;
    line-height: 1;
    color: var(--text);
    box-shadow: var(--frame-sm);
    cursor: pointer;
  }
  /* The badge's tint over an opaque --surface: the window is transparent over the game. */
  .pill.good,
  .tag.good {
    background: linear-gradient(var(--good-bg), var(--good-bg)), var(--surface);
  }
  .pill.amber,
  .tag.amber {
    background: linear-gradient(var(--amber-bg), var(--amber-bg)), var(--surface);
  }
  .pill:hover,
  .tag:hover {
    border-color: var(--primary);
    box-shadow: var(--frame-sm), inset 0 0 6px -1px var(--glow);
  }
  .pill:focus-visible,
  .tag:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .eye {
    width: var(--hud-eye);
    height: var(--hud-eye);
  }
  .eye.pulse {
    animation: pulse 1.1s ease-in-out infinite;
  }
  .fading {
    opacity: 0;
  }
  .trend,
  .tag .ti {
    flex: none;
    display: inline-grid;
    place-items: center;
  }
  .upgrade > b,
  .trend.upgrade {
    color: var(--good);
  }
  .same > b,
  .trend.same {
    color: var(--text-muted);
  }
  .worse > b,
  .trend.worse {
    color: var(--amber);
  }
  .wait {
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    color: var(--text-2);
  }
  .price {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-variant-numeric: tabular-nums;
    font-weight: 700;
    color: var(--primary-strong);
  }
  .price abbr {
    text-decoration: none;
    color: var(--text-muted);
  }
  .none {
    display: inline-grid;
    color: var(--text-muted);
  }
  /* The toast: the overlay's undo toast (--toast-bg, a Lucide icon), compact. */
  .toast {
    padding: var(--gap-1) var(--gap-3);
    font-size: var(--hud-fs);
    background: var(--toast-bg);
    border-color: var(--amber-line);
    border-radius: var(--card-radius);
  }
  .toast.good {
    border-color: var(--primary);
  }
  .toast .g {
    flex: none;
    display: inline-grid;
    color: var(--amber);
  }
  .toast.good .g {
    color: var(--good);
  }
  .toast .t {
    overflow-wrap: anywhere;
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
    position: relative;
    width: 100vw;
    height: 100vh;
    transition: opacity 0.25s ease-in;
    animation: in var(--dur) ease-out;
  }
  /* F10's "Values: on/off" over the icons (the toast's look), at the top of the equipment;
     never takes clicks (Rust hit-tests the icons only). */
  .notice {
    position: absolute;
    top: 4px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--badge-h);
    padding: 0 var(--gap-3);
    white-space: nowrap;
    pointer-events: none;
    font-family: var(--font-ui);
    font-size: var(--hud-fs);
    color: var(--text);
    background: var(--toast-bg);
    border: 1px solid var(--primary);
    border-radius: var(--card-radius);
    box-shadow: var(--frame-sm);
    animation: in var(--dur) ease-out;
  }
  .notice .g {
    display: inline-grid;
    color: var(--good);
  }
  /* A grid cell or an equipment slot, placed by Rust in percent of the window. */
  .cell {
    position: absolute;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    container-type: inline-size;
    pointer-events: none;
  }
  /* The inventory icon: the same v2 badge as the F2 pill, a little lower, in the cell's
     bottom-right corner; a button (only the icons take clicks: Rust hit-tests them). */
  .tag {
    position: absolute;
    right: 2px;
    bottom: 2px;
    margin: 0;
    gap: 3px;
    max-width: calc(100% - 4px);
    min-height: 0;
    height: var(--hud-badge-h);
    padding: 0 7px 0 3px;
    overflow: hidden;
    font-family: var(--font-ui);
    font-size: var(--hud-fs);
    font-weight: 400;
    letter-spacing: normal;
    line-height: 1;
    color: var(--text);
    cursor: pointer;
    pointer-events: auto;
    box-shadow: var(--frame-sm);
  }
  /* An equipped slot's icon: a little inset from the slot's frame. */
  .equipped .tag {
    right: 5px;
    bottom: 5px;
  }
  .tag b {
    font-weight: 700;
  }
  .tag b.none {
    color: var(--text-muted);
  }
  /* A 1080p cell or a ring (about 53–60 px) has room for the arrow and the price only: the
     eye goes, the text keeps its size. */
  @container (max-width: 74px) {
    .tag .eye {
      display: none;
    }
    .tag {
      padding-left: 6px;
    }
  }
  /* A 1080p cell or ring (about 53 px): with a price, the trend shows in the badge's tint only,
     the price and its currency keep their size; without one, the arrow stays. */
  @container (max-width: 62px) {
    .tag:has(.price) .ti {
      display: none;
    }
    .tag {
      gap: 2px;
      padding: 0 4px;
      right: 1px;
    }
    .equipped .tag {
      right: 2px;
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
    top: var(--gap-4);
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    padding: var(--gap-1) var(--gap-1) var(--gap-1) var(--gap-3);
    font-size: var(--fs-body);
    color: var(--text);
    background: var(--toast-bg);
    border: 1px solid var(--primary);
    border-radius: var(--card-radius);
    box-shadow: var(--frame-sm);
    cursor: default;
  }
  .step {
    font-family: var(--font-display);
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
