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
    trash: "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13 M10 11v6 M14 11v6",
    swap: "M4 8h13 M14 5l3 3-3 3 M20 16H7 M10 13l-3 3 3 3",
    refresh: "M20 11a8 8 0 00-14.5-4.5L4 8 M4 4v4h4 M4 13a8 8 0 0014.5 4.5L20 16 M20 20v-4h-4",
    import: "M12 4v11 M7 10l5 5 5-5 M5 20h14",
    plus: "M12 5v14 M5 12h14",
    copy: "M9 9h11v11H9z M5 15H4V4h11v1",
    external: "M14 4h6v6 M20 4l-9 9 M18 14v6H4V6h6",
    target: "M12 3a9 9 0 100 18 9 9 0 000-18z M12 8a4 4 0 100 8 4 4 0 000-8z M12 11.5v1",
    tree: "M12 4a2 2 0 100 4 2 2 0 000-4z M6 16a2 2 0 100 4 2 2 0 000-4z M18 16a2 2 0 100 4 2 2 0 000-4z M12 8v4 M12 12l-6 4 M12 12l6 4",
    save: "M5 4h11l3 3v13H5z M8 4v5h7V4 M8 20v-6h8v6",
    stop: "M7 7h10v10H7z",
    play: "M8 5l11 7-11 7z",
    search: "M10 4a6 6 0 100 12 6 6 0 000-12z M15 15l5 5",
    folder: "M3 6h6l2 2h10v11H3z",
    key: "M8 11a4 4 0 100 8 4 4 0 000-8z M11 13l9-9 M17 7l3 3 M15 9l2 2",
    reset: "M4 12a8 8 0 108-8 M4 4v5h5",
    send: "M4 12l16-8-6 16-3-6z M11 14l9-10",
    skip: "M5 6l8 6-8 6z M17 6v12",
    equals: "M5 9h14 M5 15h14",
    empty: "M12 4a8 8 0 100 16 8 8 0 000-16z M6.5 17.5l11-11",
    portal: "M6 20V10a6 6 0 0112 0v10 M4 20h16 M9 20v-6a3 3 0 016 0v6",
    link: "M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1 M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1",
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
