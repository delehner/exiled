<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { formatNumber, t, type MessageKey } from "../i18n/index.svelte";
  import { textOf } from "../i18n/text";
  import { slotName } from "../i18n/names";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import type { LucideName } from "../ui/lucide";
  import type { BuildVerdict } from "../domain";
  import { verdictGain } from "./range";

  // "Melhor que <slot> +ganho" for the active build (change overlay-ia-personagem-hub, B.2), with
  // the reason one click away. Memory only: `get_build_verdict` reads the last check, the build
  // and the crafting data; no Ctrl+C, no clipboard read, no trade search.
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
  const TONE = { upgrade: "good", crafting_base: "good", useful: "amber", not_useful: "red" } as const;
  const ICON: Record<BuildVerdict["kind"], LucideName> = {
    upgrade: "trending-up",
    crafting_base: "hammer",
    useful: "minus",
    not_useful: "trending-down",
  };
  const gain = $derived(verdict?.kind === "upgrade" ? verdictGain(verdict.reason_text?.params) : null);
  const title = $derived(
    !verdict ? "" : verdict.kind === "upgrade" && verdict.slot ? t("price.verdict.better", { slot: slotName(verdict.slot) }) : t(LABEL[verdict.kind]),
  );
</script>

{#if verdict}
  <details class="verdict {TONE[verdict.kind]}" data-testid="price-verdict">
    <summary>
      <span class="ico"><LucideIcon name={ICON[verdict.kind]} size={24} /></span>
      <span class="txt">{title}</span>
      {#if gain !== null}<span class="gain">{gain > 0 ? "+" : ""}{formatNumber(gain, { maximumFractionDigits: 2 })}</span>{/if}
      <LucideIcon name="chevron-down" size={18} />
    </summary>
    <p>{textOf(verdict.reason_text, verdict.reason)}</p>
  </details>
{/if}

<style>
  .verdict {
    --c: var(--good);
    --bg: var(--good-bg);
    margin: 0;
    background: var(--bg);
    border: 1px solid color-mix(in srgb, var(--c) 55%, transparent);
    border-radius: var(--card-radius);
    font-size: var(--fs-body);
  }
  .verdict.amber {
    --c: var(--amber);
    --bg: var(--amber-bg);
  }
  .verdict.red {
    --c: var(--red);
    --bg: var(--red-bg);
  }
  summary {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 56px;
    padding: 0 var(--screen-pad);
    color: var(--text);
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  summary > :global(svg:last-child) {
    color: var(--text-muted);
    transition: transform var(--dur) ease;
  }
  details[open] summary > :global(svg:last-child) {
    transform: rotate(180deg);
  }
  .ico {
    display: inline-flex;
    color: var(--c);
  }
  .txt {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-label);
  }
  .gain {
    font-family: var(--font-display);
    font-size: var(--fs-num-sm);
    font-weight: 700;
    color: var(--c);
    font-variant-numeric: tabular-nums;
  }
  p {
    margin: 0;
    padding: 0 var(--screen-pad) var(--gap-3);
    color: var(--text-2);
  }
</style>
