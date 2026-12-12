<script lang="ts">
  import { t } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { rows } from "./craftFlow";
  import Chip from "./ui/Chip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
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
  <h5 class="x-cap">{t("craft.cmp.title")} <span class="x-badge count">{t("craft.cmp.count", { have, add: lines.length - have })}</span></h5>
  <ul>
    {#each lines as l}
      <li>
        <Chip tone={l.have ? "ok" : "magic"} glyph={l.have ? "✓" : "+"} dashed={!l.have} caps={false} label={l.have ? t("craft.cmp.haveWord") : t("craft.cmp.addWord")}>{l.stat.template}</Chip>
        {#if l.step !== null}
          <button class="how link" onclick={() => onselect(l.step!)}>{l.how}<LucideIcon name="chevron-right" size={16} /></button>
        {:else}
          <span class="how">{l.how}</span>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  .cmp {
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    background: var(--surface);
  }
  h5 {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-2);
    font-weight: 400;
  }
  .count {
    font-family: var(--font-ui);
    letter-spacing: 0;
    text-transform: none;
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
    gap: var(--gap-1) var(--gap-2);
    padding: var(--gap-1) 0;
  }
  .how {
    text-align: left;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  button.how {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    min-height: var(--badge-h);
    padding: 0 4px 0 10px;
    font-family: var(--font-ui);
    font-weight: 400;
    letter-spacing: 0;
    color: var(--primary-strong);
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
    border-radius: calc(var(--badge-h) / 2);
  }
</style>
