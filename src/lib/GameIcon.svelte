<script lang="ts">
  import type { Snippet } from "svelte";
  import { iconSource } from "./gameIcon";

  // An icon from the game's CDN, or what `fallback` shows while it loads, when there is no
  // URL, or when it is not available (offline, not cached, refused). Mounted only in the
  // views that show it, so nothing is fetched for a view that is not open.
  let {
    url,
    alt,
    size = "24px",
    fallback,
  }: {
    url: string | null | undefined;
    /** Text for screen readers: the name of what the icon shows. */
    alt: string;
    /** CSS length of the square icon (20–32px in the overlay, or `1.2em` inline). */
    size?: string;
    fallback?: Snippet;
  } = $props();

  let src = $state<string | null>(null);

  $effect(() => {
    const current = url;
    src = null;
    if (!current) return;
    let live = true;
    iconSource(current).then((found) => {
      if (live) src = found;
    });
    return () => {
      live = false;
    };
  });
</script>

{#if src}
  <img class="game-icon" {src} {alt} width="24" height="24" decoding="async" draggable="false" style:width={size} style:height={size} />
{:else if fallback}
  {@render fallback()}
{/if}

<style>
  .game-icon {
    flex: none;
    display: inline-block;
    vertical-align: -0.2em;
    object-fit: contain;
  }
</style>
