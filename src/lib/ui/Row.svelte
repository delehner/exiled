<script lang="ts">
  import type { Snippet } from "svelte";
  import LucideIcon from "./LucideIcon.svelte";
  import { lucideOf, type AnyIcon } from "./lucide";

  // The overlay's list row, with the anatomy of the guide's map pill: a leading icon, a bright
  // title ("Subject · key facts") over a muted detail line, and icon-only actions on the right.
  // `onclick` makes the icon and text one click target (a button), separate from the actions,
  // so buttons never nest. `tone` tints the border (hot: the current or chosen one).
  let {
    icon,
    lead,
    title,
    detail,
    actions,
    children,
    onclick,
    label,
    tone = "neutral",
    selected = false,
    flat = false,
    as = "div",
    class: cls = "",
    ...rest
  }: {
    icon?: AnyIcon;
    lead?: Snippet;
    title?: string | Snippet;
    detail?: string | Snippet;
    actions?: Snippet;
    children?: Snippet;
    onclick?: () => void;
    label?: string;
    tone?: "neutral" | "hot" | "ok" | "warn" | "error";
    selected?: boolean;
    flat?: boolean;
    as?: "div" | "li";
    class?: string;
    [key: string]: unknown;
  } = $props();
</script>

<svelte:element this={as} class="row {tone} {cls}" class:selected class:flat class:click={!!onclick} {...rest}>
  {#if onclick}
    <button type="button" class="hit" {onclick} aria-label={label} aria-pressed={selected || undefined}>{@render body()}</button>
  {:else}
    <div class="hit">{@render body()}</div>
  {/if}
  {#if actions}<span class="acts">{@render actions()}</span>{/if}
</svelte:element>

{#snippet body()}
  {#if lead}<span class="lead">{@render lead()}</span>{:else if icon}<span class="lead"><LucideIcon name={lucideOf(icon)} size={20} /></span>{/if}
  <span class="text">
    {#if title}<span class="title">{#if typeof title === "string"}{title}{:else}{@render title()}{/if}</span>{/if}
    {#if detail}<span class="detail">{#if typeof detail === "string"}{detail}{:else}{@render detail()}{/if}</span>{/if}
    {#if children}{@render children()}{/if}
  </span>
{/snippet}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--ui-gap);
    min-width: 0;
    margin: 0;
    padding: var(--ui-pad-y) var(--ui-pad-x);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
    box-shadow: var(--frame-sm);
    list-style: none;
  }
  .row.flat {
    background: transparent;
    border-color: transparent;
    box-shadow: none;
    padding-left: 0;
    padding-right: 0;
  }
  .row.hot,
  .row.selected {
    border-color: var(--ui-border-hot);
  }
  .row.selected {
    background: var(--ui-surface-hot);
  }
  .row.ok {
    border-color: color-mix(in srgb, var(--success) 60%, transparent);
  }
  .row.warn {
    border-color: var(--warn-line);
  }
  .row.error {
    border-color: color-mix(in srgb, var(--danger) 60%, transparent);
  }
  .hit {
    display: flex;
    align-items: center;
    gap: var(--ui-gap);
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 0;
    text-align: left;
    font: inherit;
    color: inherit;
    background: none;
    border: 0;
    border-radius: 0;
    box-shadow: none;
  }
  button.hit {
    justify-content: flex-start;
    cursor: pointer;
  }
  button.hit:hover:not(:disabled) {
    color: inherit;
    box-shadow: none;
  }
  .row.click:hover {
    border-color: var(--ui-border-hot);
  }
  button.hit:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .lead {
    flex: none;
    display: grid;
    place-items: center;
    width: 24px;
    min-height: 24px;
    color: var(--primary);
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
  }
  .title {
    font-size: var(--fs-body);
    line-height: 1.3;
    color: var(--ui-title);
    overflow-wrap: anywhere;
  }
  .detail {
    font-size: var(--fs-secondary);
    line-height: 1.3;
    color: var(--ui-detail);
    overflow-wrap: anywhere;
  }
  .acts {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }
</style>
