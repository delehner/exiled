<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { CheckEvent } from "./lib/types";
  import { APP_ICON } from "./lib/appIcon";

  // The launcher only shows or hides the overlay (`toggle_overlay`, like the show/hide
  // hotkey). It is our own window: nothing here is ever sent to the game.
  let overlayVisible = $state(false);
  let pulse = $state(false);
  let pulseTimer: ReturnType<typeof setTimeout> | undefined;

  const DRAG_THRESHOLD = 4;
  let down: { x: number; y: number } | null = null;

  $effect(() => {
    const unlisten = [
      listen<boolean>("overlay-visible", (e) => (overlayVisible = e.payload)),
      // A price check result: pulse so the player notices the overlay.
      listen<CheckEvent>("check", (e) => {
        if (e.payload.status === "parsed") return;
        pulse = false;
        clearTimeout(pulseTimer);
        requestAnimationFrame(() => (pulse = true));
        pulseTimer = setTimeout(() => (pulse = false), 2400);
      }),
    ];
    return () => {
      clearTimeout(pulseTimer);
      unlisten.forEach((p) => p.then((f) => f()));
    };
  });

  const toggle = () => invoke("toggle_overlay").catch((e) => console.warn("could not toggle the overlay", e));

  function onPointerDown(e: PointerEvent) {
    if (e.button === 0) down = { x: e.clientX, y: e.clientY };
  }

  // Moving past a few pixels drags the launcher; a plain click toggles the overlay.
  function onPointerMove(e: PointerEvent) {
    if (!down) return;
    if (Math.abs(e.clientX - down.x) > DRAG_THRESHOLD || Math.abs(e.clientY - down.y) > DRAG_THRESHOLD) {
      down = null;
      getCurrentWindow()
        .startDragging()
        .catch((err) => console.warn("could not move the launcher", err));
    }
  }

  function onPointerUp() {
    if (down) toggle();
    down = null;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      toggle();
    }
  }
</script>

<button
  class="launcher"
  class:open={overlayVisible}
  class:pulse
  title="exiled: show or hide the overlay (drag to move)"
  aria-label={overlayVisible ? "Hide the exiled overlay" : "Show the exiled overlay"}
  aria-pressed={overlayVisible}
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onkeydown={onKey}
>
  <img src={APP_ICON} alt="" width="30" height="30" draggable="false" />
</button>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
    user-select: none;
  }
  .launcher {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    margin: 2px;
    padding: 0;
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 2px var(--surface), inset 0 0 0 3px rgb(255 230 180 / 0.06);
    cursor: pointer;
    opacity: 0.85;
    transition: opacity var(--dur), border-color var(--dur), box-shadow var(--dur);
  }
  .launcher:hover,
  .launcher.open {
    opacity: 1;
    border-color: var(--primary);
    box-shadow: inset 0 0 0 2px var(--surface), 0 0 12px -2px var(--glow);
  }
  .launcher:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  img {
    display: block;
    pointer-events: none;
  }
  .pulse {
    opacity: 1;
    border-color: var(--ember);
    animation: pulse 0.8s ease-in-out 3;
  }
  @keyframes pulse {
    50% {
      box-shadow: 0 0 0 3px var(--ember-glow) inset;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .pulse {
      animation: none;
      box-shadow: 0 0 0 2px var(--ember-glow) inset;
    }
  }
</style>
