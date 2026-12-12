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
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { slotIcon } from "./character/slots";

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
  <div class="head">
    <h3 id="compare-title" class="x-cap">{t("compare.title")}</h3>
    <Hint tip={t("compare.note")} />
  </div>
  {#if slots.length > 1}
    <div class="x-seg slots" role="group" aria-label={t("cost.slot")}>
      {#each slots as s}
        <button type="button" aria-pressed={slot === s} onclick={() => (slot = s)}><LucideIcon name={slotIcon(s)} size={18} />{slotName(s)}</button>
      {/each}
    </div>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {:else if result}
    {@const c = result.comparison}
    {@const tone = c.score > 0.0001 ? "good" : c.score < -0.0001 ? "red" : ""}
    <div class="x-card verdict {tone}">
      <p class="vl">
        <LucideIcon name={c.score > 0.0001 ? "trending-up" : c.score < -0.0001 ? "trending-down" : "equal"} size={22} />
        <span>{t(c.score > 0.0001 ? "compare.better" : c.score < -0.0001 ? "compare.worse" : "compare.same", {
          slot: slotName(c.slot),
          item: result.target_name,
          score: (c.score >= 0 ? "+" : "") + formatNumber(c.score, { minimumFractionDigits: 2, maximumFractionDigits: 2 }),
        })}</span>
      </p>
      {#if c.meets_target}<span class="x-badge good"><LucideIcon name="check" size={16} />{t("compare.meets")}</span>{:else}<span class="x-badge amber"><LucideIcon name="triangle-alert" size={16} />{t("compare.misses")}</span>{/if}
    </div>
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
  {:else}
    <p class="x-sec">{t("compare.comparing")}</p>
  {/if}
</section>

<style>
  .compare {
    display: grid;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
  h3.x-cap {
    margin: 0;
    padding: 0;
    background: none;
  }
  .slots {
    margin: 0;
  }
  p {
    margin: 0;
  }
  .verdict {
    display: grid;
    justify-items: start;
    gap: var(--gap-2);
  }
  .verdict.good {
    border-color: var(--good);
  }
  .verdict.red {
    border-color: var(--red);
  }
  .vl {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text);
  }
  .vl :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .good .vl :global(svg) {
    color: var(--good);
  }
  .red .vl :global(svg) {
    color: var(--red);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--fs-secondary);
    font-variant-numeric: tabular-nums;
  }
  th {
    text-align: left;
    font-weight: normal;
    color: var(--text-muted);
  }
  td,
  th {
    padding: 4px;
    border-bottom: 1px solid var(--line-soft);
  }
  td.stat {
    color: var(--text);
  }
  td.up {
    color: var(--good);
  }
  td.down {
    color: var(--red);
  }
  .error {
    color: var(--red);
  }
</style>
