<script lang="ts">
  // A translated message with markup inside: each `{name}` left in `text` is rendered by the
  // snippet (or plain value) of the same name, so translators move the markup with the words.
  import type { Snippet } from "svelte";

  let { text, ...parts }: { text: string; [name: string]: Snippet | string | number } = $props();

  const pieces = $derived(text.split(/(\{\w+\})/).filter((p) => p !== ""));
</script>

{#each pieces as piece, i (i)}{@const name = /^\{(\w+)\}$/.exec(piece)?.[1]}{@const part = name ? parts[name] : undefined}{#if typeof part === "function"}{@render part()}{:else if part !== undefined}{part}{:else}{piece}{/if}{/each}
