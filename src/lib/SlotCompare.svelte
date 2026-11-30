<script lang="ts">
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
  <h3 id="compare-title">Compare to my slot</h3>
  {#if slots.length > 1}
    <div class="slots" role="radiogroup" aria-label="Slot">
      {#each slots as s}
        <button role="radio" aria-checked={slot === s} class:active={slot === s} onclick={() => (slot = s)}>{s}</button>
      {/each}
    </div>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {:else if result}
    {@const c = result.comparison}
    <p class="verdict" class:better={c.score > 0.0001} class:worse={c.score < -0.0001}>
      {#if c.score > 0.0001}Better than{:else if c.score < -0.0001}Worse than{:else}Same as{/if}
      the build's {c.slot} ({result.target_name}) · score {c.score >= 0 ? "+" : ""}{c.score.toFixed(2)}
      {#if c.meets_target}· meets every target{:else}· misses some targets{/if}
    </p>
    <table>
      <thead>
        <tr><th scope="col">Stat</th><th scope="col">Now</th><th scope="col">{result.candidate_name}</th><th scope="col">Build wants</th></tr>
      </thead>
      <tbody>
        {#each c.deltas as d}
          {@const delta = diff(d.current, d.candidate)}
          <tr>
            <td class="stat">{d.template}</td>
            <td>{num(d.current)}</td>
            <td class:up={delta !== null && delta > 0} class:down={delta !== null && delta < 0}>
              {num(d.candidate)}{#if delta !== null && delta !== 0} ({delta > 0 ? "+" : ""}{num(delta)}){/if}
            </td>
            <td>{num(d.target)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted">Stats and weights only (life counts 1.5×; resistances and attributes up to what the build has), never simulated damage.</p>
  {:else}
    <p class="muted">Comparing…</p>
  {/if}
</section>

<style>
  .compare {
    margin: 6px 0 10px;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 12px;
    color: #c8a46a;
  }
  .slots {
    display: flex;
    gap: 4px;
    margin-bottom: 4px;
  }
  button {
    padding: 1px 6px;
    font: inherit;
    font-size: 11px;
    color: #e8e2d6;
    background: #2a231a;
    border: 1px solid #5c4a32;
    border-radius: 4px;
    cursor: pointer;
  }
  button.active {
    color: #c8a46a;
    background: #3b2f1f;
  }
  button:focus-visible {
    outline: 2px solid #c8a46a;
    outline-offset: 1px;
  }
  .verdict {
    margin: 4px 0;
    font-size: 12px;
  }
  .better {
    color: #8fc77a;
  }
  .worse {
    color: #e07a6a;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 11px;
  }
  th {
    text-align: left;
    font-weight: normal;
    color: #9a9080;
  }
  td,
  th {
    padding: 1px 3px;
  }
  td.stat {
    color: #b8b0a0;
  }
  td.up {
    color: #8fc77a;
  }
  td.down {
    color: #e07a6a;
  }
  .muted {
    margin: 4px 0;
    font-size: 11px;
    color: #9a9080;
  }
  .error {
    margin: 4px 0;
    font-size: 11px;
    color: #e07a6a;
  }
</style>
