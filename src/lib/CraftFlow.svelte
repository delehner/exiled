<script lang="ts">
  import { formatNumber, t, type MessageKey } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { textOf } from "./i18n/text";
  import { rows } from "./craftFlow";
  import CraftIcon from "./CraftIcon.svelte";
  import Chip from "./ui/Chip.svelte";
  import InfoTip from "./InfoTip.svelte";
  import Hint from "./Hint.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { iconOf } from "./moneyStore.svelte";
  import type { CraftPlanSummary, CraftTarget, FlowStep } from "./domain";
  // The plan as a vertical diagram: the base, every step (a node you can focus and open), and
  // the target. The main line is the happy path; branches the plan only takes after a miss are
  // dashed. Opening a node explains why the step is there, its odds, which mods it can add and
  // what a miss means. Numbers are the simulation's, per attempt from a fresh base.
  let {
    plan,
    target,
    baseName,
    money,
    pct,
    selected = $bindable(null),
  }: {
    plan: CraftPlanSummary;
    target: CraftTarget;
    baseName: string;
    money: (v: number | null | undefined) => string;
    pct: (p: number | null | undefined) => string;
    selected: number | null;
  } = $props();

  const list = $derived(rows(plan.flow ?? []));
  /** A policy's flow: its branches say how the step above turned out. */
  const isPolicy = $derived((plan.flow ?? []).some((s) => s.branch_chance !== null && s.branch_chance !== undefined));
  const isBranch = (s: FlowStep) => s.branch_chance !== null && s.branch_chance !== undefined;
  const outcome = (s: FlowStep) => (s.outcome ? t(OUTCOME[s.outcome], { chance: pct(s.branch_chance) }) : "");
  const attemptCost = $derived((plan.flow ?? []).reduce((sum, s) => sum + (s.cost ?? 0), 0));
  const fractured = $derived(target.stats.filter((s) => s.origin === "fractured").map((s) => s.template));
  let root = $state<HTMLElement | null>(null);

  const method = (s: FlowStep) => (s.method ?? "").split(" + ").map(gameName).join(" + ");
  // Only a single currency, essence or omen has its own icon; combined methods keep the glyph.
  const nodeIcon = (s: FlowStep) =>
    s.method && !s.method.includes(" + ") && (s.method_kind === "currency" || s.method_kind === "essence" || s.method_kind === "omen")
      ? iconOf(s.method)
      : null;
  const condition = (s: FlowStep) => (s.condition ? textOf(s.condition, "") : "");
  const num = (n: number) => formatNumber(n, { maximumFractionDigits: n >= 10 ? 0 : 1 });

  const KIND: Record<string, MessageKey> = {
    currency: "craft.flow.kind.currency",
    essence: "craft.flow.kind.essence",
    omen: "craft.flow.kind.omen",
    bones: "craft.flow.kind.bones",
    decision: "craft.flow.kind.decision",
    repeat: "craft.flow.kind.repeat",
    foresee: "craft.flow.kind.foresee",
    restart: "craft.flow.kind.restart",
    stop: "craft.flow.kind.stop",
    other: "craft.flow.kind.other",
  };
  const OUTCOME: Record<string, MessageKey> = {
    progress: "craft.flow.outcome.progress",
    same: "craft.flow.outcome.same",
    regress: "craft.flow.outcome.regress",
  };
  const kindLabel = (s: FlowStep) => t(KIND[s.method_kind ?? (s.kind === "use" || s.kind === "use_until" ? "currency" : s.kind)]);

  const WHY: Record<string, MessageKey> = {
    set_rarity: "craft.flow.why.setRarity",
    add_random: "craft.flow.why.addRandom",
    add_prefix: "craft.flow.why.addPrefix",
    add_suffix: "craft.flow.why.addSuffix",
    add_desecrated: "craft.flow.why.addDesecrated",
    remove_random: "craft.flow.why.removeRandom",
    fracture: "craft.flow.why.fracture",
    reroll: "craft.flow.why.reroll",
    foresee: "craft.flow.why.foresee",
  };

  /** What the step does, in plain words. */
  function why(s: FlowStep): string[] {
    const out: string[] = [];
    const cond = condition(s);
    if (s.kind === "decision") out.push(t("craft.flow.why.decision", { condition: cond }));
    else if (s.kind === "repeat") out.push(t("craft.flow.why.repeat", { condition: cond, count: s.max_uses ?? 1 }));
    else if (s.kind === "restart") out.push(t("craft.flow.why.restart"));
    else if (s.kind === "stop") out.push(t("craft.flow.why.stop"));
    else {
      for (const e of s.effects) {
        if (e === "add_guaranteed") {
          if (s.guaranteed.length) out.push(t("craft.flow.why.guaranteed", { mods: s.guaranteed.join("; ") }));
        } else if (WHY[e]) out.push(t(WHY[e]));
      }
      if (s.kind === "use_until") out.push(t("craft.flow.why.until", { condition: cond, count: s.max_uses ?? 1 }));
      if (s.kind === "foresee") out.push(t("craft.flow.why.previewUntil", { condition: cond }));
    }
    return out;
  }

  /** What a miss means at this step. */
  function miss(s: FlowStep): string {
    switch (s.kind) {
      case "use":
        return t("craft.flow.miss.use");
      case "use_until":
        return t("craft.flow.miss.useUntil", { count: s.max_uses ?? 1 });
      case "repeat":
        return t("craft.flow.miss.repeat", { count: s.max_uses ?? 1 });
      case "decision":
        return t("craft.flow.miss.decision");
      case "foresee":
        return t("craft.flow.miss.foresee");
      case "restart":
        return t("craft.flow.miss.restart");
      default:
        return t("craft.flow.miss.stop");
    }
  }

  const ADDS = ["add_random", "add_prefix", "add_suffix", "add_desecrated", "add_guaranteed"];
  const canAdd = (s: FlowStep) => s.effects.some((e) => ADDS.includes(e));

  const detail = $derived(list.find((r) => r.step.id === selected) ?? null);

  function toggle(id: number) {
    selected = selected === id ? null : id;
  }

  /** Up and Down move between the nodes, as Tab does. */
  function arrows(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const nodes = [...(root?.querySelectorAll<HTMLButtonElement>("button.node") ?? [])];
    const i = nodes.indexOf(e.target as HTMLButtonElement);
    if (i < 0) return;
    e.preventDefault();
    nodes[Math.min(Math.max(i + (e.key === "ArrowDown" ? 1 : -1), 0), nodes.length - 1)]?.focus();
  }
</script>

<div class="flow" bind:this={root} role="group" aria-label={t("craft.flow.label")}>
  {#if plan.flow_approximate || isPolicy}<p class="approx">
      {#if plan.flow_approximate}
        <Chip tone="warn" glyph="!">{t("craft.flow.approxShort")}</Chip>
        <InfoTip label={t("common.moreInfo")}
          ><p>{t("craft.flow.approx")}</p>{#if isPolicy}<p>{t("craft.flow.policyNote")}</p>{/if}</InfoTip
        >
      {:else}
        <Hint name={t("craft.flow.label")} tip={t("craft.flow.policyNote")} />
      {/if}
    </p>{/if}
  <div class="end base">
    <span class="x-cap">{t("craft.flow.start")}</span>
    <span>{baseName}</span>
    {#if fractured.length}<span class="sub">{t("craft.flow.startFractured", { mods: fractured.join("; ") })}</span>{/if}
  </div>
  <div class="edge" aria-hidden="true"></div>

  {#each list as r (r.step.id)}
    {@const s = r.step}
    <div class="row" class:miss={r.miss} style:--depth={Math.min(s.depth, 3)}>
      {#if s.outcome}
        <span class="branch">{outcome(s)}</span>
      {:else if r.branch && s.kind !== "other"}
        <span class="branch">{r.branch === "then" ? t("craft.flow.branch.then") : t("craft.flow.branch.otherwise")}</span>
      {/if}
      {#if s.kind === "other"}
        <p class="others">
          <CraftIcon kind={s.kind} method={null} />
          <span>{t("craft.flow.others", { chance: pct(s.branch_chance) })}</span>
        </p>
      {:else}
      <button
        class="node {s.kind}"
        class:open={selected === s.id}
        aria-expanded={selected === s.id}
        aria-controls={selected === s.id ? `flow-detail-${s.id}` : undefined}
        onclick={() => toggle(s.id)}
        onkeydown={arrows}
      >
        <span class="head">
          <CraftIcon kind={s.kind} method={s.method_kind} icon={nodeIcon(s)} name={method(s)} />
          <span class="name">
            {#if r.number}<span class="num">{r.number}.</span>{/if}
            {#if s.method}{method(s)}{:else}{kindLabel(s)}{#if condition(s)}: <span class="cond">{condition(s)}</span>{/if}{/if}
          </span>
          {#if s.method}<span class="x-badge tag">{kindLabel(s)}</span>{/if}
          <span class="chev" aria-hidden="true"><LucideIcon name={selected === s.id ? "chevron-down" : "chevron-right"} size={18} /></span>
        </span>
        {#if s.method || s.kind === "restart" || s.kind === "stop"}
          <span class="chips">
            {#if s.progress !== null && s.method && canAdd(s)}<span class="x-badge">{t("craft.flow.chip.progress", { chance: pct(s.progress) })}</span>{/if}
            {#if s.uses !== null && s.method}<span class="x-badge">{t("craft.flow.chip.uses", { count: num(s.uses) })}</span>{/if}
            {#if s.cost !== null}<span class="x-badge gold">{t("craft.flow.chip.cost", { cost: money(s.cost) })}</span>{/if}
            {#if s.kind === "restart" && s.ends_miss}<span class="x-badge red">{t("craft.flow.chip.ends", { chance: pct(s.ends_miss) })}</span>{/if}
            {#if s.kind === "stop" && s.ends_hit}<span class="x-badge good">{t("craft.flow.chip.ends", { chance: pct(s.ends_hit) })}</span>{/if}
          </span>
        {/if}
        {#if s.kind === "use_until" || s.kind === "foresee"}
          <span class="loop">
            {#if s.kind === "use_until"}{t("craft.flow.loop", { count: s.max_uses ?? 1 })}{#if condition(s)}{" · "}{t("craft.flow.until", { condition: condition(s) })}{/if}
            {:else}{t("craft.flow.previewLoop", { condition: condition(s) })}{/if}
          </span>
        {/if}
      </button>
      {/if}

      {#if selected === s.id && detail && s.kind !== "other"}
        <section class="detail" id="flow-detail-{s.id}" aria-label={t("craft.flow.detailOf", { name: s.method ? method(s) : kindLabel(s) })}>
          {#each why(s) as line}<p>{line}</p>{/each}
          {#if r.miss}<p class="aside">{t("craft.flow.offPath")}</p>{/if}
          {#if s.method}
            <dl>
              {#if s.reach !== null}<dt>{t("craft.flow.d.reach")}</dt><dd>{pct(s.reach)}</dd>{/if}
              {#if s.uses !== null}<dt>{t("craft.flow.d.uses")}</dt><dd>{num(s.uses)}</dd>{/if}
              {#if s.progress !== null && canAdd(s)}<dt>{t("craft.flow.d.progress")}</dt><dd>{pct(s.progress)}</dd>{/if}
              {#if s.taken !== null && s.taken !== undefined}<dt>{t("craft.flow.d.taken")}</dt><dd>{pct(s.taken)}</dd>{/if}
              {#if s.unit_cost !== null}<dt>{t("craft.flow.d.unit")}</dt><dd>{money(s.unit_cost)}</dd>{/if}
              {#if s.cost !== null}
                <dt>{t("craft.flow.d.cost")}</dt>
                <dd>{money(s.cost)}{#if attemptCost > 0}{" "}({pct(s.cost / attemptCost)}){/if}</dd>
              {/if}
            </dl>
          {/if}
          {#if s.pool.length}
            <h5>{t("craft.flow.pool")}</h5>
            <ul class="pool">
              {#each s.pool as m}
                <li class:wanted={m.wanted}>
                  <span class="label">{m.label}{#if m.wanted} <span class="star" title={t("craft.flow.wanted")}>★<span class="sr">{t("craft.flow.wanted")}</span></span>{/if}</span>
                  <span class="bar" aria-hidden="true"><span style:width="{Math.max(m.probability * 100, 2)}%"></span></span>
                  <span class="p">{pct(m.probability)}</span>
                </li>
              {/each}
            </ul>
            <p class="aside">{t("craft.flow.poolNote")}</p>
          {/if}
          {#if isBranch(s) && s.kind === "use"}
            <h5>{t("craft.flow.next")}</h5>
            <p>{t("craft.flow.next.policy")}</p>
          {:else}
            <h5>{t("craft.flow.miss")}</h5>
            <p>{miss(s)}</p>
          {/if}
          {#if s.kind !== "restart" && s.ends_miss !== null && s.ends_miss > 0}<p class="aside">{t("craft.flow.endsMiss", { chance: pct(s.ends_miss) })}</p>{/if}
          {#if s.kind !== "stop" && s.ends_hit !== null && s.ends_hit > 0}<p class="aside">{t("craft.flow.endsHit", { chance: pct(s.ends_hit) })}</p>{/if}
        </section>
      {/if}
      <div class="edge" aria-hidden="true"></div>
    </div>
  {/each}

  <div class="end goal">
    <span class="x-cap">{t("craft.flow.target")}</span>
    <ul>
      {#each target.stats as m}<li>{m.template}</li>{/each}
    </ul>
    {#if plan.success_chance !== null}
      <span class="sub"
        >{t("craft.flow.targetOdds", {
          chance: pct(plan.success_chance),
          tries: num(plan.expected_attempts ?? 1 / plan.success_chance),
        })}</span
      >
    {/if}
  </div>
</div>

<style>
  .flow {
    --rail: var(--primary);
    display: flex;
    flex-direction: column;
    margin: 0;
    font-size: var(--fs-body);
  }
  .approx {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-2);
  }
  .others {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--fs-secondary);
    color: var(--text-muted);
    border: 1px dashed var(--line-strong);
    border-radius: var(--card-radius);
  }
  .end {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--gap-2) var(--gap-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    background: var(--surface-2);
    color: var(--text);
  }
  .end.goal {
    border-color: color-mix(in srgb, var(--good) 60%, transparent);
  }
  .end ul {
    margin: 2px 0 0;
    padding-left: 18px;
    color: var(--r-magic);
  }
  .sub {
    display: block;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .edge {
    align-self: flex-start;
    width: 0;
    height: 12px;
    margin-left: 18px;
    border-left: 2px solid var(--rail);
  }
  .row {
    display: flex;
    flex-direction: column;
    padding-left: calc(var(--depth, 0) * 12px);
  }
  .row.miss {
    --rail: var(--line-strong);
  }
  .row.miss .edge {
    border-left-style: dashed;
  }
  .row.miss .node {
    border-style: dashed;
    background: var(--surface);
  }
  .branch {
    margin: 0 0 4px 4px;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .node {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: flex-start;
    gap: var(--gap-2);
    width: 100%;
    min-height: var(--tap);
    padding: var(--gap-2) var(--gap-3);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    letter-spacing: 0;
    text-align: left;
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    border-left: 3px solid var(--rail);
  }
  .node:hover,
  .node.open {
    background: var(--surface-active);
    border-color: var(--primary);
  }
  .node:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .node.restart {
    border-left-color: var(--red);
    background: var(--red-bg);
  }
  .node.restart .name {
    color: var(--red);
  }
  .node.stop {
    border-left-color: var(--good);
  }
  .node.stop .name {
    color: var(--good);
  }
  .head {
    display: flex;
    justify-content: flex-start;
    align-items: center;
    gap: var(--gap-2);
  }
  .name {
    flex: 1 1 8em;
    min-width: 0;
    overflow-wrap: anywhere;
    font-size: var(--fs-body);
  }
  .num {
    margin-right: 2px;
    color: var(--text-muted);
  }
  .cond {
    color: var(--r-rare);
  }
  .tag {
    flex: none;
    min-height: 24px;
    font-size: var(--fs-secondary);
  }
  .chev {
    flex: none;
    display: inline-grid;
    color: var(--text-muted);
  }
  .chips .x-badge {
    white-space: normal;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-start;
    gap: var(--gap-1) var(--gap-2);
  }
  .loop {
    font-size: var(--fs-secondary);
    color: var(--r-rare);
  }
  .detail {
    margin: var(--gap-1) 0 0 var(--gap-2);
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--fs-secondary);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    background: var(--surface-sunken);
  }
  .detail p {
    margin: 0 0 var(--gap-1);
    color: var(--text);
  }
  .detail .aside {
    color: var(--text-muted);
  }
  .detail h5 {
    margin: var(--gap-2) 0 2px;
    font-family: var(--font-display);
    font-size: var(--fs-secondary);
    font-weight: 400;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--primary);
  }
  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 10px;
    margin: var(--gap-1) 0;
    color: var(--text-2);
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .pool {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .pool li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 56px 48px;
    align-items: center;
    gap: var(--gap-2);
    padding: 2px 0;
    color: var(--r-magic);
  }
  .pool li:not(.wanted) {
    color: var(--text-muted);
  }
  .label {
    overflow-wrap: anywhere;
  }
  .star {
    position: relative;
    margin-left: 2px;
    color: var(--r-rare);
  }
  .bar {
    height: 6px;
    background: var(--surface);
    border-radius: var(--radius-sm);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--primary);
  }
  .p {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
