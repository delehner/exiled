<script lang="ts" module>
  /** Original 24×24 stroke icons (no game art). */
  const PATHS = {
    price: "M5 7a7 3 0 0014 0 7 3 0 00-14 0z M5 7v5a7 3 0 0014 0V7 M5 12v5a7 3 0 0014 0v-5",
    build: "M12 4l7 3v5c0 4-3 6-7 8-4-2-7-4-7-8V7z M12 9v6 M9 12h6",
    guide: "M4 6l6-2 4 2 6-2v14l-6 2-4-2-6 2z M10 4v14 M14 6v14",
    upgrades: "M12 18V4 M6 10l6-6 6 6 M6 20h12",
    wealth: "M4 20h16 M7 16v-4 M12 16V6 M17 16V9",
    agent: "M4 4h16v12h-8l-4 4v-4H4z M8 10h.01 M12 10h.01 M16 10h.01",
    craft: "M3 6h15a3 3 0 01-3 3h-2l1 4v1h2v3H7v-3h2v-1l1-4H8a5 5 0 01-5-3z",
    settings:
      "M9.6 6L10.3 3.2L13.7 3.2L14.4 6L16 6.9L18.8 6.1L20.5 9.1L18.4 11.1L18.4 12.9L20.5 14.9L18.8 17.9L16 17.1L14.4 18L13.7 20.8L10.3 20.8L9.6 18L8 17.1L5.2 17.9L3.5 14.9L5.6 12.9L5.6 11.1L3.5 9.1L5.2 6.1L8 6.9z M12 9a3 3 0 100 6 3 3 0 000-6z",
    close: "M6 6l12 12 M18 6L6 18",
    back: "M14 6l-6 6 6 6",
    compare: "M8 4v16 M16 4v16 M4 8h8 M12 16h8",
    pointer: "M6 3l12 9-5 1 3 6-2 1-3-6-4 4z",
    filters: "M4 5h16l-6 8v6l-4-2v-4z",
    listings: "M4 6h16 M4 12h16 M4 18h16 M7 4v4 M7 10v4 M7 16v4",
    buy: "M3 4h2l2 11h11l2-8H6 M9 20h.01 M17 20h.01",
    edit: "M4 20h4L19 9l-4-4L4 16z M13 7l4 4",
    check: "M5 12l5 5 9-10",
    undo: "M9 14L4 9l5-5 M4 9h10a6 6 0 010 12h-3",
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 18 }: { name: IconName; size?: number } = $props();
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
  style:--icon-stroke={size < 16 ? "1.5px" : "1.75px"}
  aria-hidden="true"
  focusable="false"><path d={PATHS[name]} vector-effect="non-scaling-stroke" /></svg
>

<style>
  .icon {
    flex: none;
    display: block;
    stroke-width: var(--icon-stroke);
  }
</style>
