<script lang="ts" module>
  /** Original 24×24 stroke icons (no game art). */
  const PATHS = {
    price: "M12 3l2.6 2.2 3.4-.4.6 3.4 2.9 1.8-1.3 3.2 1.3 3.2-2.9 1.8-.6 3.4-3.4-.4L12 21l-2.6-2.2-3.4.4-.6-3.4-2.9-1.8L3.8 12 2.5 8.8l2.9-1.8.6-3.4 3.4.4z M9.5 14.5c.6.9 1.5 1.2 2.5 1.2 1.4 0 2.3-.7 2.3-1.7 0-2.3-4.6-1.2-4.6-3.6 0-1 .9-1.7 2.2-1.7 1 0 1.8.4 2.3 1.1 M12 7.2v1.4 M12 15.7v1.3",
    build: "M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z M12 8v8 M8.5 11.5h7",
    guide: "M4 6l5-2 6 2 5-2v14l-5 2-6-2-5 2z M9 4v14 M15 6v14",
    upgrades: "M12 20V5 M6 11l6-6 6 6 M5 20h14",
    wealth: "M4 19h16 M6 16V11 M10 16V7 M14 16v-6 M18 16V5",
    agent: "M5 5h14v10H10l-4 4v-4H5z M9 10h.01 M12 10h.01 M15 10h.01",
    craft: "M14 4l6 6-3 3-6-6z M11 7l-7 7 3 3 7-7 M4 20h7",
    settings:
      "M12 9a3 3 0 100 6 3 3 0 000-6z M19.4 13.5l1.6 1.2-1.8 3.1-1.9-.7a7 7 0 01-2 1.2l-.3 2h-3.6l-.3-2a7 7 0 01-2-1.2l-1.9.7-1.8-3.1 1.6-1.2a7 7 0 010-2.3L3.4 10l1.8-3.1 1.9.7a7 7 0 012-1.2l.3-2h3.6l.3 2a7 7 0 012 1.2l1.9-.7L20.6 10 19 11.2a7 7 0 01.4 2.3z",
    close: "M6 6l12 12 M18 6L6 18",
    back: "M15 5l-7 7 7 7",
    compare: "M7 4v16 M17 4v16 M4 8h6 M14 16h6",
    pointer: "M6 3l12 9-5 1 3 6-2 1-3-6-4 4z",
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"><path d={PATHS[name]} /></svg
>

<style>
  .icon {
    flex: none;
    display: block;
    stroke-width: var(--icon-stroke, 1.8);
  }
</style>
