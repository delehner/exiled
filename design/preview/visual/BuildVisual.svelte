<script lang="ts">
  import Coin from "./Coin.svelte";
  import Tile, { type Shape } from "./Tile.svelte";
  import { tr, num } from "./tr";

  type Need = "ok" | "mid" | "high" | "none";
  interface Slot {
    area: string;
    key: string;
    en: string;
    pt: string;
    shape: Shape;
    rarity: "rare" | "unique" | "magic" | "none";
    item: string | null;
    need: Need;
    cost: [number, number, number];
  }
  const slots: Slot[] = [
    { area: "w1", key: "w1", en: "Weapon 1", pt: "Arma 1", shape: "bow", rarity: "rare", item: "Gale Thirst", need: "high", cost: [180, 620, 2400] },
    { area: "hm", key: "hm", en: "Helmet", pt: "Elmo", shape: "helm", rarity: "rare", item: "Corpse Visor", need: "ok", cost: [12, 45, 210] },
    { area: "w2", key: "w2", en: "Weapon 2", pt: "Arma 2", shape: "empty", rarity: "none", item: null, need: "none", cost: [0, 0, 0] },
    { area: "bd", key: "bd", en: "Body Armour", pt: "Armadura", shape: "armour", rarity: "rare", item: "Dusk Shell", need: "mid", cost: [25, 90, 480] },
    { area: "am", key: "am", en: "Amulet", pt: "Amuleto", shape: "amulet", rarity: "rare", item: "Beast Charm", need: "mid", cost: [20, 70, 300] },
    { area: "gl", key: "gl", en: "Gloves", pt: "Luvas", shape: "gloves", rarity: "rare", item: "Grip of Hollow Wind", need: "ok", cost: [8, 30, 140] },
    { area: "bt", key: "bt", en: "Boots", pt: "Botas", shape: "boots", rarity: "unique", item: "Wanderlust", need: "ok", cost: [3, 3, 3] },
    { area: "r1", key: "r1", en: "Ring 1", pt: "Anel 1", shape: "ring", rarity: "rare", item: "Storm Loop", need: "high", cost: [40, 160, 900] },
    { area: "bl", key: "bl", en: "Belt", pt: "Cinto", shape: "empty", rarity: "none", item: null, need: "none", cost: [0, 0, 0] },
    { area: "r2", key: "r2", en: "Ring 2", pt: "Anel 2", shape: "empty", rarity: "none", item: null, need: "none", cost: [0, 0, 0] },
  ];
  const TIERS = ["budget", "recommended", "ideal"] as const;
  let tier = $state<0 | 1 | 2>(1);
  let sel = $state("w1");

  const totals = $derived(TIERS.map((_, i) => slots.reduce((a, s) => a + s.cost[i], 0)));
  const total = $derived(totals[tier]);
  const filled = slots.filter((s) => s.item);
  const chosen = $derived(slots.find((s) => s.key === sel) ?? slots[0]);
  const sym = (n: Need) => (n === "high" ? "▲▲▲" : n === "mid" ? "▲▲" : n === "ok" ? "▲" : "");
  const DIV = 260;

  const L = $derived(
    tr({
      en: {
        class: "Ranger · Deadeye",
        lvl: "level 87",
        main: "Lightning Arrow",
        tiers: ["Budget", "Recommended", "Ideal"],
        tierLabel: "Gear level",
        total: "Build total",
        approx: "≈",
        share: "Where the cost goes",
        need: { high: "big upgrade", mid: "some upgrade", ok: "fine", none: "empty" },
        legend: "Upgrade need",
        empty: "empty slot",
        upgrades: "Upgrades",
        craft: "Craft",
        pricedAt: "priced 10 min ago",
        reprice: "Re-price all",
        item: "Item",
        skills: "Skills",
      },
      "pt-BR": {
        class: "Ranger · Deadeye",
        lvl: "nível 87",
        main: "Lightning Arrow",
        tiers: ["Econômico", "Recomendado", "Ideal"],
        tierLabel: "Nível do equipamento",
        total: "Total da build",
        approx: "≈",
        share: "Para onde vai o custo",
        need: { high: "grande melhoria", mid: "alguma melhoria", ok: "ok", none: "vazio" },
        legend: "Necessidade de melhoria",
        empty: "espaço vazio",
        upgrades: "Melhorias",
        craft: "Craft",
        pricedAt: "precificado há 10 min",
        reprice: "Precificar tudo de novo",
        item: "Item",
        skills: "Habilidades",
      },
    }),
  );
  const nameOf = (s: Slot) => tr({ en: s.en, "pt-BR": s.pt });
</script>

<section class="build" aria-label={L.class}>
  <header class="who">
    <Tile shape="class" rarity="unique" size={52} label={L.class} />
    <div>
      <h2>{L.class}</h2>
      <p><span class="pill">{L.lvl}</span><span class="pill skill">{L.main}</span></p>
    </div>
  </header>

  <div class="total">
    <p class="k">{L.total}</p>
    <p class="big" aria-live="polite" aria-label="{num(total)} Exalted Orb, {L.approx} {num(total / DIV)} Divine Orb">
      <Coin size={40} /><span class="n" aria-hidden="true">{num(total)}</span><span class="u" aria-hidden="true">ex</span>
    </p>
    <p class="alt">{L.approx} {num(total / DIV)} div · {L.pricedAt}</p>
    <div class="seg" role="radiogroup" aria-label={L.tierLabel}>
      {#each L.tiers as name, i}
        <button role="radio" aria-checked={tier === i} class:on={tier === i} onclick={() => (tier = i as 0 | 1 | 2)}>
          <span>{name}</span><b>{num(totals[i])}</b>
        </button>
      {/each}
    </div>
  </div>

  <div class="share" role="img" aria-label={L.share}>
    {#each filled as s}
      <span class="part {s.need}" style:flex-grow={s.cost[tier]} title="{nameOf(s)} {num(s.cost[tier])} ex"></span>
    {/each}
  </div>

  <div class="doll" role="group" aria-label={L.item}>
    {#each slots as s}
      <button
        class="slot {s.need}"
        class:sel={sel === s.key}
        style:grid-area={s.area}
        aria-pressed={sel === s.key}
        aria-label="{nameOf(s)}: {s.item ?? L.empty}{s.item ? `, ${L.need[s.need]}, ${num(s.cost[tier])} ex` : ''}"
        onclick={() => (sel = s.key)}
      >
        <Tile shape={s.shape} rarity={s.rarity} size={52} />
        <span class="sn">{nameOf(s)}</span>
        {#if s.item}
          <span class="price"><span class="arrows" aria-hidden="true">{sym(s.need)}</span>{num(s.cost[tier])}</span>
        {/if}
      </button>
    {/each}
  </div>

  <ul class="legend" aria-label={L.legend}>
    {#each ["high", "mid", "ok"] as n}
      <li class={n}><i aria-hidden="true"></i>{L.need[n as Need]}</li>
    {/each}
  </ul>

  {#if chosen.item}
    <div class="detail {chosen.need}">
      <Tile shape={chosen.shape} rarity={chosen.rarity} size={44} />
      <div class="dn">
        <strong>{chosen.item}</strong>
        <span>{nameOf(chosen)} · {L.need[chosen.need]}</span>
      </div>
      <div class="bars" aria-hidden="true">
        {#each chosen.cost as c, i}
          <span class="bar" class:on={tier === i} style:height="{Math.max(10, (c / Math.max(...chosen.cost)) * 38)}px"></span>
        {/each}
      </div>
      <div class="btns"><button>{L.upgrades}</button><button>{L.craft}</button></div>
    </div>
  {/if}
</section>

<style>
  .build {
    display: grid;
    gap: var(--space-3);
  }
  .who {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .who h2 {
    margin: 0;
    font-size: var(--fs-xl);
  }
  .who p {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 4px 0 0;
  }
  .pill {
    padding: 0 8px;
    border: 1px solid var(--chip-line);
    border-radius: 99px;
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .pill.skill {
    color: var(--info);
    border-color: var(--info);
  }
  .total {
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: var(--space-3);
    background: radial-gradient(70% 100% at 50% 0%, var(--gold-haze), transparent), var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame-sm);
  }
  .total p {
    margin: 0;
  }
  .k {
    font-family: var(--font-display);
    font-size: var(--fs-sm);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--heading-fg);
  }
  .big {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .n {
    font-family: var(--font-display);
    font-size: 3rem;
    font-weight: 700;
    line-height: 1.1;
    font-variant-numeric: lining-nums tabular-nums;
    background: var(--title-grad);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .u {
    align-self: flex-end;
    padding-bottom: 6px;
    color: var(--text-2);
  }
  .alt {
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .seg {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    width: 100%;
    margin-top: var(--space-2);
    gap: 4px;
  }
  .seg button {
    display: grid;
    gap: 0;
    padding: 4px 2px;
    min-height: 48px;
    font-size: var(--fs-xs);
  }
  .seg button b {
    font-size: var(--fs-md);
    font-variant-numeric: tabular-nums;
  }
  .seg button.on {
    border-color: var(--focus);
    background: var(--surface-active);
    outline: 1px solid var(--focus);
  }
  .share {
    display: flex;
    gap: 2px;
    height: 12px;
  }
  .part {
    min-width: 3px;
    border-radius: 2px;
    background: var(--c);
  }
  .high {
    --c: var(--danger);
  }
  .mid {
    --c: var(--warn);
  }
  .ok {
    --c: var(--success);
  }
  .none {
    --c: var(--line-strong);
  }
  .doll {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-template-areas:
      "w1 hm w2"
      "w1 bd w2"
      "gl am bt"
      "r1 bl r2";
    gap: var(--space-2);
    max-width: 360px;
    margin: 0 auto;
    width: 100%;
  }
  .slot {
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: 8px 4px 6px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-bottom: 4px solid var(--c);
    border-radius: var(--radius);
    color: var(--text-2);
    min-height: 100px;
    align-content: center;
  }
  .slot.none {
    border-bottom-color: var(--line);
    background: transparent;
    color: var(--text-muted);
  }
  .slot.sel {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
    background: var(--surface-active);
  }
  .sn {
    font-size: var(--fs-xs);
    text-align: center;
    line-height: 1.2;
  }
  .price {
    font-size: var(--fs-sm);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .arrows {
    margin-right: 4px;
    font-size: 0.6rem;
    letter-spacing: -1px;
    color: var(--c);
    vertical-align: 1px;
  }
  .legend {
    display: flex;
    justify-content: center;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .legend i {
    display: inline-block;
    width: 18px;
    height: 4px;
    margin-right: 6px;
    vertical-align: middle;
    background: var(--c);
  }
  .detail {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-left: 4px solid var(--c);
    border-radius: var(--radius);
  }
  .dn {
    display: grid;
    flex: 1;
    min-width: 120px;
    font-size: var(--fs-sm);
  }
  .dn strong {
    color: var(--r-rare);
  }
  .dn span {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    height: 40px;
  }
  .bar {
    width: 10px;
    background: var(--line-strong);
    border-radius: 2px 2px 0 0;
  }
  .bar.on {
    background: var(--primary-strong);
  }
  .btns {
    display: flex;
    gap: 6px;
  }
  .btns button {
    padding: 4px 10px;
    font-size: var(--fs-xs);
  }
</style>
