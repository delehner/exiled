<script lang="ts">
  import type { Snippet } from "svelte";
  // The (i) of the item view: a short explanation that opens in place, for the person who
  // wants to know why a number is what it is. Native <details>, so keyboard and screen
  // readers work without script.
  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<details class="tip">
  <summary aria-label={label} title={label}><span aria-hidden="true">i</span></summary>
  <div class="body">{@render children()}</div>
</details>

<style>
  .tip {
    display: inline-block;
    vertical-align: middle;
  }
  summary {
    display: inline-grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 1px solid var(--text-muted);
    border-radius: 50%;
    font-size: var(--fs-xs);
    font-style: italic;
    font-weight: 700;
    color: var(--text-muted);
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:hover {
    color: var(--text);
    border-color: var(--text);
  }
  summary:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  .body {
    margin: var(--space-2) 0 0;
    padding: var(--space-2) var(--space-3);
    max-width: 36ch;
    font-size: var(--fs-xs);
    font-style: normal;
    color: var(--text-2);
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .body :global(p) {
    margin: 0;
  }
</style>
