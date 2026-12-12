<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import { textOf } from "./i18n/text";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { BuildVerdict } from "./domain";

  // "For your build" as a colored chip with the reason behind a click: green for an upgrade
  // or a good craft base, yellow for useful, orange for not useful.
  //
  // Policy: memory only (`get_build_verdict` reads the last check, the build and the crafting
  // data if loaded). No new Ctrl+C, no clipboard read, no trade search.
  let { check }: { check: unknown } = $props();

  let verdict = $state<BuildVerdict | null>(null);

  $effect(() => {
    void check;
    let stale = false;
    verdict = null;
    invoke<BuildVerdict | null>("get_build_verdict")
      .then((v) => {
        if (!stale) verdict = v;
      })
      .catch((e) => console.warn("could not check the item for the build", e));
    return () => (stale = true);
  });

  const LABEL: Record<BuildVerdict["kind"], MessageKey> = {
    upgrade: "verdict.upgrade",
    useful: "verdict.useful",
    crafting_base: "verdict.craftingBase",
    not_useful: "verdict.notUseful",
  };
  const TONE = { upgrade: "good", crafting_base: "good", useful: "mid", not_useful: "warn" } as const;
</script>

{#if verdict}
  <details class="chip {TONE[verdict.kind]}">
    <summary>
      <span class="arrow" aria-hidden="true"><LucideIcon name="trending-up" size={16} /></span>
      <span class="k">{t("hub.build")}</span>
      <strong>{t(LABEL[verdict.kind])}</strong>
    </summary>
    <p>{textOf(verdict.reason_text, verdict.reason)}</p>
  </details>
{/if}

<style>
  .chip {
    --c: var(--success);
    border: 1px solid var(--c);
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--c) 12%, var(--surface-sunken));
    font-size: var(--fs-secondary);
  }
  .chip.mid {
    --c: var(--caution);
  }
  .chip.warn {
    --c: var(--warn);
  }
  summary {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 40px;
    padding: 4px var(--space-3);
    cursor: pointer;
    list-style: none;
    color: var(--text);
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  .arrow {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 50%;
    border: 1px solid var(--c);
    color: var(--c);
  }
  .k {
    color: var(--text-muted);
  }
  strong {
    color: var(--c);
  }
  p {
    margin: 0;
    padding: 0 var(--space-3) var(--space-2);
    color: var(--text-2);
  }
</style>
