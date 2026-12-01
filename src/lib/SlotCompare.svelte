<script lang="ts">
  import Hint from "./Hint.svelte";
  import { formatNumber, t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  // The last price-checked item side by side with a slot of the build: what the slot has
  // now (the PoB item until equipped gear can be registered), the candidate and what the
  // build wants, stat by stat. Data in memory only (`compare_with_slot`): no trade search,
  // no clipboard read.
  import { invoke } from "@tauri-apps/api/core";
  import type { SlotComparison } from "./domain";

  interface CompareResult {
    target_name: string;
    candidate_name: string;
    comparison: SlotComparison;
  }

  let { slots, initial }: { slots: string[]; initial?: string } = $props();

  // svelte-ignore state_referenced_locally
  let slot = $state(initial && slots.includes(initial) ? initial : slots[0]);
  let result = $state<CompareResult | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const wanted = slot;
    if (!wanted) return;
    error = null;
    invoke<CompareResult>("compare_with_slot", { slot: wanted })
      .then((r) => {
        if (slot === wanted) result = r;
      })
      .catch((e) => {
        if (slot !== wanted) return;
        result = null;
        error = String(e);
      });
  });

  function num(v: number | null): string {
    if (v === null) return "—";
    return Number.isInteger(v) ? String(v) : v.toFixed(1);
  }

  function diff(current: number | null, candidate: number | null): number | null {
    if (candidate === null && current === null) return null;
    return (candidate ?? 0) - (current ?? 0);
  }
</script>

<section class="compare" aria-labelledby="compare-title">
  <h3 id="compare-title">{t("compare.title")}</h3>
  {#if slots.length > 1}
    <div class="slots" role="radiogroup" aria-label={t("cost.slot")}>
      {#each slots as s}
        <button role="radio" aria-checked={slot === s} class:active={slot === s} onclick={() => (slot = s)}>{slotName(s)}</button>
      {/each}
    </div>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {:else if result}
    {@const c = result.comparison}
    <p class="verdict" class:better={c.score > 0.0001} class:worse={c.score < -0.0001}>
      {t(c.score > 0.0001 ? "compare.better" : c.score < -0.0001 ? "compare.worse" : "compare.same", {
        slot: slotName(c.slot),
        item: result.target_name,
        score: (c.score >= 0 ? "+" : "") + formatNumber(c.score, { minimumFractionDigits: 2, maximumFractionDigits: 2 }),
      })}
      {#if c.meets_target}· {t("compare.meets")}{:else}· {t("compare.misses")}{/if}
    </p>
    <table>
      <thead>
        <tr><th scope="col">{t("compare.stat")}</th><th scope="col">{t("compare.now")}</th><th scope="col">{result.candidate_name}</th><th scope="col">{t("compare.wants")}</th></tr>
      </thead>
      <tbody>
        {#each c.deltas as d}
          {@const delta = diff(d.current, d.candidate)}
          <tr>
            <td class="stat">{d.template}</td>
            <td>{num(d.current)}</td>
            <td class:up={delta !== null && delta > 0} class:down={delta !== null && delta < 0}>
              {num(d.candidate)}{#if delta !== null && delta !== 0}{" "}({delta > 0 ? "+" : ""}{num(delta)}){/if}
            </td>
            <td>{num(d.target)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <Hint tip={t("compare.note")} />
  {:else}
    <p class="muted">{t("compare.comparing")}</p>
  {/if}
</section>

<style>
  .compare {
    margin: 6px 0 10px;
  }
  .slots {
    display: flex;
    gap: 4px;
    margin-bottom: 4px;
  }
  .verdict {
    margin: 4px 0;
    font-size: var(--fs-sm);
  }
  .better {
    color: var(--success);
  }
  .worse {
    color: var(--danger);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-xs);
  }
  th {
    text-align: left;
    font-weight: normal;
    color: var(--text-muted);
  }
  td,
  th {
    padding: 1px 3px;
  }
  td.stat {
    color: var(--text-2);
  }
  td.up {
    color: var(--success);
  }
  td.down {
    color: var(--danger);
  }
</style>
