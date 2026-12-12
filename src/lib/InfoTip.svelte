<script lang="ts">
  import type { Snippet } from "svelte";
  import InfoPanel from "./InfoPanel.svelte";

  // An (i) button that opens a short note right below it: the explanation stays one tap
  // away instead of taking space. Escape closes it; `label` names the button for screen readers.
  let {
    label,
    children,
    open = $bindable(false),
    panel = true,
    controls,
  }: { label: string; children?: Snippet; open?: boolean; panel?: boolean; controls?: string } = $props();

  const ownId = `tip-${Math.random().toString(36).slice(2, 9)}`;
  const id = $derived(controls ?? ownId);
</script>

<span class="infotip">
  <button
    type="button"
    class="i"
    aria-expanded={open}
    aria-controls={open ? (panel ? ownId : id) : undefined}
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
  {#if open && panel && children}<InfoPanel id={ownId}>{@render children()}</InfoPanel>{/if}
</span>

<style>
  .infotip {
    display: contents;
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
    vertical-align: middle;
    color: var(--info);
    border-color: var(--info);
  }
  .i[aria-expanded="true"] {
    color: var(--btn-ink);
    background: var(--info);
  }
</style>
