<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "./i18n/index.svelte";

  // The explanation behind a short label, one tap, hover or key press away instead of taking
  // space: an (i) button, or `label` itself as the trigger, opens a floating note. The note is
  // always in the DOM and tied to the trigger with `aria-describedby`, so screen readers read it
  // without opening; Escape or a click elsewhere closes it.
  let {
    tip,
    children,
    label = "",
    name = "",
  }: { tip?: string; children?: Snippet; label?: string; name?: string } = $props();

  const id = `hint-${Math.random().toString(36).slice(2, 9)}`;
  let open = $state(false);
  let pinned = false;
  let root = $state<HTMLElement | null>(null);
  let pop = $state<HTMLElement | null>(null);
  let shift = $state(0);

  $effect(() => {
    if (!open || !pop) return;
    shift = 0;
    const r = pop.getBoundingClientRect();
    const over = r.right - (window.innerWidth - 8);
    shift = over > 0 ? -Math.min(over, Math.max(0, r.left - 8)) : 0;
  });

  function show() {
    open = true;
  }
  function hide() {
    if (!pinned) open = false;
  }
  function toggle() {
    pinned = !pinned;
    open = pinned;
  }
  function close() {
    pinned = false;
    open = false;
  }
</script>

<svelte:window
  onclick={(e) => {
    if (open && root && !root.contains(e.target as Node)) close();
  }}
/>

<span class="hint" bind:this={root} onmouseenter={show} onmouseleave={hide} role="presentation">
  <button
    type="button"
    class={label ? "txt" : "i"}
    aria-label={label ? undefined : name || t("common.moreInfo")}
    aria-describedby={id}
    aria-expanded={open}
    onclick={toggle}
    onfocus={show}
    onblur={hide}
    onkeydown={(e) => {
      if (e.key === "Escape" && open) {
        close();
        e.stopPropagation();
      }
    }}>{label || "i"}</button
  >
  <span {id} role="tooltip" class="pop" hidden={!open} bind:this={pop} style:margin-left="{shift}px"
    >{#if children}{@render children()}{:else}{tip}{/if}</span
  >
</span>

<style>
  .hint {
    position: relative;
    display: inline-block;
    vertical-align: middle;
  }
  .i {
    width: 1.5rem;
    height: 1.5rem;
    padding: 0;
    border-radius: 50%;
    font-family: var(--font-display);
    font-size: var(--fs-secondary);
    font-weight: 700;
    line-height: 1;
    color: var(--info);
    border-color: var(--info);
    background: transparent;
  }
  .i[aria-expanded="true"] {
    color: var(--btn-ink);
    background: var(--info);
  }
  .txt {
    padding: 0;
    font: inherit;
    color: inherit;
    background: none;
    border: 0;
    border-bottom: 1px dotted var(--text-faint);
    border-radius: 0;
    cursor: help;
  }
  .pop {
    position: absolute;
    z-index: 30;
    top: calc(100% + 4px);
    left: 0;
    width: max-content;
    max-width: min(20rem, calc(100vw - 2rem));
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line-strong);
    border-left: 3px solid var(--info);
    border-radius: var(--radius);
    background: var(--surface-sunken);
    box-shadow: var(--shadow);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-style: normal;
    font-weight: 400;
    letter-spacing: 0;
    line-height: var(--line-height);
    text-align: left;
    text-transform: none;
    white-space: normal;
    color: var(--text-2);
  }
  .pop[hidden] {
    display: none;
  }
</style>
