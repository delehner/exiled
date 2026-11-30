<script lang="ts">
  // Placeholder for runtime game icons (item, class, ascendancy): a framed tile with a generic glyph.
  export type Shape = "ring" | "bow" | "helm" | "armour" | "gloves" | "boots" | "amulet" | "belt" | "class" | "empty";
  const PATHS: Record<Shape, string> = {
    ring: "M12 9a6 6 0 100 12 6 6 0 000-12z M9 7l3-3 3 3-3 2z",
    bow: "M7 3c9 3 9 15 0 18 M7 3v18 M7 12h13 M17 9l3 3-3 3",
    helm: "M5 18V11a7 7 0 0114 0v7h-4v-4H9v4z",
    armour: "M8 4l-4 3 2 4 2-1v10h8V10l2 1 2-4-4-3-4 2z",
    gloves: "M7 20v-9l-2-3 2-1 2 3V5h2v6V4h2v7V5h2v8l3-2 1 2-4 7z",
    boots: "M8 4h6v9l5 3v4H6v-4h2z",
    amulet: "M6 4c0 8 12 8 12 0 M12 12l4 4-4 5-4-5z",
    belt: "M3 9h18v6H3z M10 8h4v8h-4z",
    class: "M12 3a4 4 0 100 8 4 4 0 000-8z M4 21c0-5 3-8 8-8s8 3 8 8z",
    empty: "M6 12h12",
  };
  let {
    shape,
    rarity = "rare",
    size = 56,
    label,
  }: { shape: Shape; rarity?: "rare" | "unique" | "magic" | "none"; size?: number; label?: string } = $props();
</script>

<span
  class="tile {rarity}"
  class:empty={shape === "empty"}
  style:--s="{size}px"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
>
  <svg viewBox="0 0 24 24" width="62%" height="62%" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" focusable="false"
    ><path d={PATHS[shape]} /></svg
  >
</span>

<style>
  .tile {
    --c: var(--r-rare);
    flex: none;
    display: inline-grid;
    place-items: center;
    width: var(--s);
    height: var(--s);
    color: var(--c);
    background: radial-gradient(circle at 50% 35%, var(--surface-active), var(--surface-sunken));
    border: 1px solid var(--c);
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 2px var(--surface-sunken), 0 0 12px -6px var(--c);
  }
  .unique {
    --c: var(--r-unique);
  }
  .magic {
    --c: var(--r-magic);
  }
  .none {
    --c: var(--line-strong);
  }
  .empty {
    --c: var(--line-strong);
    background: transparent;
    border-style: dashed;
    box-shadow: none;
    opacity: 0.75;
  }
</style>
