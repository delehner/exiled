<script lang="ts">
  import Coin from "./Coin.svelte";
  import Tile from "./Tile.svelte";
  import Icon from "../../../src/lib/Icon.svelte";
  import { tr, num } from "./tr";

  type Step = "essence" | "orb" | "omen" | "bones" | "chaos";
  interface Plan {
    id: string;
    best: boolean;
    name: string;
    mean: number;
    p10: number;
    p50: number;
    p90: number;
    risk: "low" | "medium" | "high";
    steps: Step[];
  }

  const buy = 900;
  const plans: Plan[] = [
    { id: "p", best: true, name: "", mean: 420, p10: 105, p50: 347, p90: 1151, risk: "low", steps: ["essence", "orb", "omen", "bones"] },
    { id: "f", best: false, name: "", mean: 640, p10: 410, p50: 590, p90: 980, risk: "medium", steps: ["essence", "orb", "orb"] },
    { id: "c", best: false, name: "", mean: 9400, p10: 2350, p50: 6100, p90: 21000, risk: "high", steps: ["orb", "chaos", "chaos", "chaos"] },
  ];
  const craftBest = plans[0];
  const cheaper = buy > craftBest.mean;
  const saving = Math.round((1 - craftBest.mean / buy) * 100);

  const MIN = 80;
  const MAX = 30000;
  const pos = (v: number) => ((Math.log(v) - Math.log(MIN)) / (Math.log(MAX) - Math.log(MIN))) * 100;

  const STEP_PATH: Record<Step, string> = {
    essence: "M12 3c4 5 6 8 6 11a6 6 0 01-12 0c0-3 2-6 6-11z",
    orb: "M12 4a8 8 0 100 16 8 8 0 000-16z M8 12h8",
    omen: "M12 3l2.5 6 6.5.5-5 4.5 1.5 6.5-5.5-3.5L6.5 20.5 8 14 3 9.5 9.5 9z",
    bones: "M7 7a2 2 0 11-3-1l12 12a2 2 0 113 1z",
    chaos: "M12 3l9 9-9 9-9-9z M12 8v8 M8 12h8",
  };

  let info = $state(false);
  let open = $state<string | null>(null);

  const mods = [
    { text: "#% increased Physical Damage", have: true },
    { text: "#% increased Attack Speed", have: false },
    { text: "Adds # to # Physical Damage", have: false },
    { text: "+#% to Critical Hit Chance", have: false },
  ];

  const L = $derived(
    tr({
      en: {
        buy: "Buy",
        craft: "Craft",
        cheaper: "Cheaper",
        save: `${saving}% less on average`,
        buyNote: "Recommended tier on trade",
        craftNote: "Average of the best plan",
        why: "How these numbers are computed",
        notes: [
          "Estimates from game data (no real spawn weights), data 0.4.1, prices from poe2scout (Standard).",
          "Using crafting data from Nov 27, 2026; no newer data online yet.",
          "These numbers come from few simulated attempts: treat them as approximate.",
        ],
        plans: "Plans",
        range: "Typical range (p10 to p90), tick = median",
        best: "Best",
        risk: { low: "Low risk", medium: "Medium risk", high: "High risk" },
        steps: { essence: "Essence", orb: "Orb", omen: "Omen", bones: "Bones", chaos: "Chaos Orb" },
        names: ["Best policy from the fractured base", "Fractured base + Haste", "Chaos spam"],
        mods: "What the plan adds",
        have: "already on the base",
        add: "plan adds",
        details: "Show steps",
        mean: "average",
        target: "Gale Thrower, Siege Crossbow",
        scale: "log scale",
      },
      "pt-BR": {
        buy: "Comprar",
        craft: "Craftar",
        cheaper: "Mais barato",
        save: `${saving}% menos em média`,
        buyNote: "Tier recomendado no trade",
        craftNote: "Média do melhor plano",
        why: "Como esses números são calculados",
        notes: [
          "Estimativas a partir dos dados do jogo (sem pesos reais de surgimento), dados 0.4.1, preços poe2scout (Standard).",
          "Usando dados de criação de 27 de nov. de 2026; ainda não há dados mais novos online.",
          "Estes números vêm de poucas tentativas simuladas: trate como aproximados.",
        ],
        plans: "Planos",
        range: "Faixa típica (p10 a p90), traço = mediana",
        best: "Melhor",
        risk: { low: "Risco baixo", medium: "Risco médio", high: "Risco alto" },
        steps: { essence: "Essência", orb: "Orbe", omen: "Presságio", bones: "Ossos", chaos: "Chaos Orb" },
        names: ["Melhor política a partir da base fraturada", "Base fraturada + Haste", "Spam de Chaos"],
        mods: "O que o plano adiciona",
        have: "já na base",
        add: "o plano adiciona",
        details: "Ver passos",
        mean: "média",
        target: "Gale Thrower, Siege Crossbow",
        scale: "escala log",
      },
    }),
  );
</script>

<section class="craft" aria-label={L.target}>
  <header class="head">
    <Tile shape="bow" rarity="rare" size={48} label={L.target} />
    <div>
      <h2>Gale Thrower</h2>
      <p>Siege Crossbow</p>
    </div>
    <button class="info" aria-expanded={info} aria-controls="why" aria-label={L.why} title={L.why} onclick={() => (info = !info)}>i</button>
  </header>
  {#if info}
    <ul id="why" class="notes">
      {#each L.notes as n}<li>{n}</li>{/each}
    </ul>
  {/if}

  <div class="vs" role="group" aria-label="{L.buy} / {L.craft}">
    <div class="side" class:win={!cheaper}>
      <span class="k">{L.buy}</span>
      <span class="num"><Coin size={26} />{num(buy)}<small>ex</small></span>
      <span class="n">{L.buyNote}</span>
    </div>
    <span class="versus" aria-hidden="true">vs</span>
    <div class="side" class:win={cheaper}>
      {#if cheaper}<span class="ribbon">{L.cheaper}</span>{/if}
      <span class="k">{L.craft}</span>
      <span class="num"><Coin size={26} />{num(craftBest.mean)}<small>ex</small></span>
      <span class="n">{L.craftNote}</span>
    </div>
    {#if cheaper}<p class="save">▼ {L.save}</p>{/if}
  </div>

  <h3>{L.plans} <span class="sc">{L.scale}</span></h3>
  <ul class="legend" aria-label={L.range}>
    <li><i class="lg band"></i>p10 - p90</li>
    <li><i class="lg med"></i>p50</li>
    <li><i class="lg avg"></i>{L.mean}</li>
    <li><i class="lg buy"></i>{L.buy}</li>
  </ul>
  <ol class="plans">
    {#each plans as p, i (p.id)}
      <li class="plan" class:best={p.best}>
        <div class="top">
          <span class="rank" aria-hidden="true">{i + 1}</span>
          <span class="name">{L.names[i]}</span>
          {#if p.best}<span class="badge">{L.best}</span>{/if}
        </div>
        <div class="row">
          <span class="cost"><Coin size={22} />{num(p.mean)}<small>ex</small></span>
          <ul class="steps" aria-label={p.steps.map((s) => L.steps[s]).join(", ")}>
            {#each p.steps as s}
              <li title={L.steps[s]}>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true" focusable="false"><path d={STEP_PATH[s]} /></svg>
              </li>
            {/each}
          </ul>
          <span class="risk {p.risk}"><i aria-hidden="true"></i>{L.risk[p.risk]}</span>
        </div>
        <div class="rng" role="img" aria-label="{L.range}: {num(p.p10)} to {num(p.p90)}, {L.mean} {num(p.mean)}">
          <span class="track"></span>
          <span class="band" style:left="{pos(p.p10)}%" style:width="{pos(p.p90) - pos(p.p10)}%"></span>
          <span class="med" style:left="{pos(p.p50)}%"></span>
          <span class="avg" style:left="{pos(p.mean)}%"></span>
          <span class="buy" style:left="{pos(buy)}%"></span>
        </div>
        <p class="ends"><span>{num(p.p10)}</span><span>p50 {num(p.p50)}</span><span>{num(p.p90)}</span></p>
        <button class="more" aria-expanded={open === p.id} onclick={() => (open = open === p.id ? null : p.id)}>{L.details}</button>
        {#if open === p.id}
          <ol class="seq">
            {#each p.steps as s, j}<li><span>{j + 1}</span>{L.steps[s]}</li>{/each}
          </ol>
        {/if}
      </li>
    {/each}
  </ol>

  <h3>{L.mods}</h3>
  <ul class="mods">
    {#each mods as m}
      <li class:have={m.have} title={m.have ? L.have : L.add}>
        <span aria-hidden="true">{m.have ? "✓" : "+"}</span>{m.text}<span class="sr">{m.have ? L.have : L.add}</span>
      </li>
    {/each}
  </ul>
</section>

<style>
  .craft {
    display: grid;
    gap: var(--space-3);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .head h2 {
    margin: 0;
    font-size: var(--fs-xl);
  }
  .head p {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
  .info {
    margin-left: auto;
    width: 32px;
    height: 32px;
    padding: 0;
    border-radius: 50%;
    font-family: var(--font-display);
  }
  .notes {
    margin: 0;
    padding: var(--space-2) var(--space-3) var(--space-2) 28px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface-sunken);
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .vs {
    position: relative;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: stretch;
    gap: var(--space-2);
  }
  .side {
    position: relative;
    display: grid;
    gap: 4px;
    justify-items: center;
    padding: var(--space-4) var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    color: var(--text-2);
  }
  .side.win {
    border-color: var(--success);
    background: color-mix(in srgb, var(--success) 10%, var(--surface));
    box-shadow: 0 0 22px -10px var(--success);
  }
  .side .k {
    font-family: var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-size: var(--fs-sm);
    color: var(--heading-fg);
  }
  .num,
  .cost {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-display);
    font-weight: 700;
    font-variant-numeric: lining-nums tabular-nums;
    color: var(--text);
  }
  .num {
    font-size: 2rem;
    line-height: 1.1;
  }
  .win .num {
    color: var(--success);
  }
  .num small,
  .cost small {
    font-family: var(--font-ui);
    font-weight: 400;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .side .n {
    font-size: var(--fs-xs);
    text-align: center;
    color: var(--text-muted);
  }
  .ribbon {
    position: absolute;
    top: -10px;
    padding: 1px 10px;
    border-radius: 99px;
    background: var(--success);
    color: var(--btn-ink);
    font-size: var(--fs-xs);
    font-weight: 700;
  }
  .versus {
    align-self: center;
    color: var(--text-muted);
    font-family: var(--font-display);
    font-size: var(--fs-sm);
  }
  .save {
    grid-column: 1 / -1;
    margin: 0;
    text-align: center;
    color: var(--success);
    font-weight: 700;
    font-size: var(--fs-sm);
  }
  h3 {
    margin: var(--space-2) 0 0;
    font-size: var(--fs-md);
    color: var(--heading-fg);
  }
  .sc {
    font-family: var(--font-ui);
    font-weight: 400;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin: calc(-1 * var(--space-1)) 0 0;
    padding: 0;
    list-style: none;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .lg {
    display: inline-block;
    margin-right: 5px;
    vertical-align: middle;
  }
  .lg.band {
    width: 18px;
    height: 8px;
    background: color-mix(in srgb, var(--primary) 55%, transparent);
    border: 1px solid var(--primary);
    border-radius: 2px;
  }
  .lg.med {
    width: 3px;
    height: 14px;
    background: var(--focus);
  }
  .lg.avg {
    width: 8px;
    height: 8px;
    background: var(--text);
    transform: rotate(45deg);
  }
  .lg.buy {
    height: 14px;
    border-left: 2px dashed var(--info);
  }
  .plans {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: var(--space-2);
  }
  .plan {
    display: grid;
    gap: 6px;
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .plan.best {
    border-color: var(--primary);
    box-shadow: inset 3px 0 0 var(--primary);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .rank {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid var(--line-strong);
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .name {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-sm);
    color: var(--text);
  }
  .badge {
    padding: 0 8px;
    border-radius: 99px;
    background: var(--primary);
    color: var(--btn-ink);
    font-size: var(--fs-xs);
    font-weight: 700;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
  }
  .cost {
    font-size: 1.5rem;
  }
  .steps {
    display: flex;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .steps li {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    color: var(--primary-strong);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .risk {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .risk i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--c);
  }
  .low {
    --c: var(--success);
  }
  .medium {
    --c: var(--caution);
  }
  .high {
    --c: var(--danger);
  }
  .rng {
    position: relative;
    height: 22px;
    margin: 2px 0 0;
  }
  .rng span {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
  }
  .track {
    left: 50%;
    width: 100%;
    height: 4px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
  }
  .band {
    height: 10px;
    background: color-mix(in srgb, var(--primary) 55%, transparent);
    border: 1px solid var(--primary);
    border-radius: 3px;
    transform: translateY(-50%) !important;
  }
  .med {
    width: 3px;
    height: 20px;
    background: var(--focus);
  }
  .avg {
    width: 9px;
    height: 9px;
    background: var(--text);
    border: 1px solid var(--bg-solid);
    transform: translate(-50%, -50%) rotate(45deg) !important;
  }
  .buy {
    width: 0;
    height: 22px;
    border-left: 2px dashed var(--info);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .more {
    justify-self: start;
    padding: 0;
    background: none;
    border: 0;
    box-shadow: none;
    color: var(--link-fg);
    text-decoration: underline;
    font-size: var(--fs-xs);
  }
  .seq {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 2px;
    font-size: var(--fs-sm);
    color: var(--text-2);
  }
  .seq span {
    display: inline-block;
    width: 1.5em;
    color: var(--text-muted);
  }
  .mods {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .mods li {
    display: inline-flex;
    gap: 6px;
    padding: 3px 10px;
    border: 1px dashed var(--r-magic);
    border-radius: 99px;
    font-size: var(--fs-xs);
    color: var(--r-magic);
  }
  .mods li.have {
    border-style: solid;
    border-color: var(--success);
    color: var(--success);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
