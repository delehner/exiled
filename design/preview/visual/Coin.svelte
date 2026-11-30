<script lang="ts">
  // Placeholder for the runtime currency icon (<Money> from the icons work).
  let { unit = "ex", size = 28 }: { unit?: "ex" | "div" | "c"; size?: number } = $props();
</script>

<svg class="coin {unit}" width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" focusable="false">
  <circle cx="16" cy="16" r="14" class="rim" />
  <circle cx="16" cy="16" r="10.5" class="face" />
  {#if unit === "div"}
    <path d="M16 7l6 9-6 9-6-9z" class="mark" />
  {:else if unit === "c"}
    <path d="M11 12l5-4 5 4-3 4 3 4-5 4-5-4 3-4z" class="mark" />
  {:else}
    <path d="M10 19l6-8 6 8" class="mark line" />
  {/if}
</svg>

<style>
  .coin {
    flex: none;
    filter: drop-shadow(0 1px 3px rgb(0 0 0 / 0.6));
  }
  .rim {
    fill: var(--primary);
  }
  .ex .face {
    fill: var(--secondary-deep);
  }
  .div .face {
    fill: var(--surface-active);
  }
  .c .face {
    fill: var(--surface-2);
  }
  .mark {
    fill: var(--primary-strong);
  }
  .mark.line {
    fill: none;
    stroke: var(--primary-strong);
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
