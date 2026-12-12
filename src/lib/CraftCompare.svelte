<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { rows } from "./craftFlow";
  import Chip from "./ui/Chip.svelte";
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
      <li>
        <Chip tone={l.have ? "ok" : "magic"} glyph={l.have ? "✓" : "+"} dashed={!l.have} caps={false} label={l.have ? t("craft.cmp.haveWord") : t("craft.cmp.addWord")}>{l.stat.template}</Chip>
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
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 8px;
    padding: 2px 0;
  }
  .how {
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
