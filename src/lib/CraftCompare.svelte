<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { rows } from "./craftFlow";
  import type { CraftPlanSummary, StatTarget } from "./domain";
  // What the base already has and what the plan adds, mod by mod, with the step that adds it.
  let {
    plan,
    stats,
    onselect,
  }: { plan: CraftPlanSummary; stats: StatTarget[]; onselect: (id: number) => void } = $props();

  const steps = $derived(rows(plan.flow ?? []));

  interface Line {
    stat: StatTarget;
    have: boolean;
    how: string;
    step: number | null;
  }

  const lines = $derived<Line[]>(
    stats.map((stat) => {
      if (stat.origin === "fractured") return { stat, have: true, how: t("craft.cmp.base"), step: null };
      const giver = steps.find((r) => r.step.guaranteed.includes(stat.template));
      const bones = stat.origin === "desecrated" ? steps.find((r) => r.step.effects.includes("add_desecrated")) : undefined;
      const at = giver ?? bones;
      if (at) {
        const name = (at.step.method ?? "").split(" + ").map(gameName).join(" + ");
        return { stat, have: false, how: t("craft.cmp.fromStep", { number: at.number, name }), step: at.step.id };
      }
      return { stat, have: false, how: t("craft.cmp.random"), step: null };
    }),
  );
  const have = $derived(lines.filter((l) => l.have).length);
</script>

<section class="cmp" aria-label={t("craft.cmp.title")}>
  <h5>{t("craft.cmp.title")}</h5>
  <p class="count">{t("craft.cmp.count", { have, add: lines.length - have })}</p>
  <ul>
    {#each lines as l}
      <li class:have={l.have}>
        <span class="sym" aria-hidden="true">{l.have ? "✓" : "+"}</span>
        <span class="mod">{l.stat.template}</span>
        {#if l.step !== null}
          <button class="link how" onclick={() => onselect(l.step!)}>{l.how}</button>
        {:else}
          <span class="how">{l.how}</span>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .cmp {
    margin: 6px 0;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  h5 {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--heading-fg);
  }
  .count {
    margin: 2px 0 4px;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr);
    gap: 0 6px;
    padding: 1px 0;
    font-size: var(--fs-xs);
    color: var(--r-magic);
  }
  .sym {
    color: var(--r-rare);
  }
  li.have .sym {
    color: var(--success);
  }
  .mod {
    overflow-wrap: anywhere;
  }
  .how {
    grid-column: 2;
    text-align: left;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
  }
  button.how {
    padding: 0;
    color: var(--link-fg);
    text-decoration: underline;
    background: none;
    border: 0;
  }
</style>
