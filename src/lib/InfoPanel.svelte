<script lang="ts">
  import type { Snippet } from "svelte";

  // The note an (i) button opens (InfoTip, Setting).
  let { id, children }: { id?: string; children: Snippet } = $props();
</script>

<span {id} class="panel" role="note">{@render children()}</span>

<style>
  .panel {
    display: block;
    flex-basis: 100%;
    margin: var(--space-2) 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-left: 3px solid var(--info);
    border-radius: var(--radius);
    background: var(--surface-sunken);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    letter-spacing: 0;
    line-height: var(--line-height);
    color: var(--text-2);
    text-align: left;
  }
  .panel :global(p) {
    margin: 0 0 var(--space-1);
  }
  .panel :global(p:last-child) {
    margin-bottom: 0;
  }
</style>
