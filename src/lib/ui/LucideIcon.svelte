<script lang="ts">
  // One Lucide icon (src/lib/ui/lucide.ts, inlined, no npm package), change overlay-ia-personagem-hub.
  // Decorative by default (aria-hidden); pass `label` when the icon is the only content of a control
  // that has no aria-label of its own.
  import { LUCIDE, type LucideName } from "./lucide";

  let {
    name,
    size = 20,
    stroke = 2,
    label,
  }: { name: LucideName; size?: number; stroke?: number; label?: string } = $props();
</script>

<svg
  class="lucide"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
  focusable="false">{@html LUCIDE[name]}</svg
>

<style>
  .lucide {
    flex: none;
    display: block;
  }
</style>
