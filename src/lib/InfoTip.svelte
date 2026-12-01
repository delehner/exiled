<script lang="ts">
  import type { Snippet } from "svelte";

  // An (i) button that opens a short note right below it: the explanation stays one tap
  // away instead of taking space. Escape closes it; `label` names the button for screen readers.
  let { label, children, open = $bindable(false) }: { label: string; children: Snippet; open?: boolean } = $props();

  const id = `tip-${Math.random().toString(36).slice(2, 9)}`;
</script>

<span class="infotip">
  <button
    type="button"
    class="i"
    aria-expanded={open}
    aria-controls={id}
    aria-label={label}
    title={label}
    onclick={() => (open = !open)}
    onkeydown={(e) => {
      if (e.key === "Escape" && open) {
        open = false;
        e.stopPropagation();
      }
    }}>i</button
  >
  {#if open}<span {id} class="panel" role="note">{@render children()}</span>{/if}
</span>

<style>
  .infotip {
    display: inline;
  }
  .i {
    width: 1.5rem;
    height: 1.5rem;
    padding: 0;
    border-radius: 50%;
    font-family: var(--font-display);
    font-size: var(--fs-xs);
    font-weight: 700;
    line-height: 1;
    vertical-align: middle;
    color: var(--info);
    border-color: var(--info);
  }
  .i[aria-expanded="true"] {
    color: var(--btn-ink);
    background: var(--info);
  }
  .panel {
    display: block;
    margin: var(--space-2) 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-left: 3px solid var(--info);
    border-radius: var(--radius);
    background: var(--surface-sunken);
    font-family: var(--font-ui);
    font-size: var(--fs-sm);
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
