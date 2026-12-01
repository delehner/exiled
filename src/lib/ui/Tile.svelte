<script lang="ts">
  import type { Snippet } from "svelte";

  // A framed tile in a grid (a Build cost slot, a tier, a total): the row's surface, border and
  // radius, with a `tone` bar along the bottom (need high/mid/ok), `selected` for the chosen one
  // and `dashed` for an empty place. With `onclick` it is a button; other attributes pass through.
  let {
    tone = "none",
    selected = false,
    dashed = false,
    onclick,
    class: cls = "",
    children,
    ...rest
  }: {
    tone?: "none" | "high" | "mid" | "ok" | "hot";
    selected?: boolean;
    dashed?: boolean;
    onclick?: () => void;
    class?: string;
    children: Snippet;
    [key: string]: unknown;
  } = $props();
</script>

{#if onclick}
  <button type="button" class="tile {tone} {cls}" class:selected class:dashed {onclick} {...rest}>{@render children()}</button>
{:else}
  <div class="tile {tone} {cls}" class:selected class:dashed {...rest}>{@render children()}</div>
{/if}

<style>
  .tile {
    --c: var(--ui-border-soft);
    display: grid;
    justify-items: center;
    align-content: center;
    gap: 2px;
    min-width: 0;
    margin: 0;
    padding: var(--ui-pad-y) 4px;
    font: inherit;
    font-size: var(--ui-detail-fs);
    color: var(--text-2);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-bottom: 3px solid var(--c);
    border-radius: var(--ui-radius);
    box-shadow: var(--frame-sm);
  }
  .tile.high {
    --c: var(--danger);
  }
  .tile.mid {
    --c: var(--warn);
  }
  .tile.ok {
    --c: var(--success);
  }
  .tile.hot {
    border-color: var(--ui-border-hot);
  }
  .tile.dashed {
    border-style: dashed;
    border-bottom-width: 1px;
    background: transparent;
    box-shadow: none;
    color: var(--ui-detail);
  }
  .tile.selected {
    border-color: var(--focus);
    border-bottom-color: var(--c);
    background: var(--ui-surface-hot);
    outline: 1px solid var(--focus);
    color: var(--text);
  }
  button.tile:hover:not(:disabled) {
    border-color: var(--ui-border-hot);
    border-bottom-color: var(--c);
    color: var(--text);
  }
</style>
