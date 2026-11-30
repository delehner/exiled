<script lang="ts">
  import Coin from "./Coin.svelte";
  import Tile from "./Tile.svelte";
  import Icon from "../../../src/lib/Icon.svelte";
  import { tr, num } from "./tr";

  const prices = [2.8, 2.9, 3.0, 3.2, 3.4, 3.5, 3.6, 3.8, 4.0, 4.2];
  const median = 3.5;
  const lo = prices[0];
  const hi = prices[prices.length - 1];
  const pad = (hi - lo) * 0.12;
  const x = (v: number) => ((v - (lo - pad)) / (hi - lo + 2 * pad)) * 100;
  const confidence = prices.length / 10;

  const mods = [
    { text: "+24% to Cold Resistance", tier: null as number | null, searched: true },
    { text: "Adds 9 to 17 Physical Damage to Attacks", tier: 2, searched: true },
    { text: "+87 to maximum Life", tier: 3, searched: true },
    { text: "+41% to Lightning Resistance", tier: 1, searched: true },
    { text: "12% increased Attack Speed", tier: 4, searched: true },
    { text: "+18 to Dexterity", tier: 5, searched: false },
  ];

  const L = $derived(
    tr({
      en: {
        listings: "listings",
        confidence: "Confidence",
        high: "high",
        spread: "Cheapest listings, 2.8 to 4.2 divine",
        median: "median",
        build: "For your build",
        upgrade: "Upgrade",
        why: "Upgrade for Ring 1: better than Grim Coil from the build by attributes (+0.42).",
        compare: "Compare",
        craft: "Craft",
        ask: "Ask",
        skipped: "1 filter not searched",
        skippedWhy: "+18 to Dexterity was left out of the trade search.",
        edit: "Edit search",
        tier: "Tier",
        source: "Trade site · Standard",
        cap: "Divine Orb",
        ring: "Sapphire Ring, item level 81",
      },
      "pt-BR": {
        listings: "anúncios",
        confidence: "Confiança",
        high: "alta",
        spread: "Anúncios mais baratos, de 2,8 a 4,2 divine",
        median: "mediana",
        build: "Para a sua build",
        upgrade: "Melhoria",
        why: "Melhoria para Anel 1: melhor que Grim Coil da build pelos atributos (+0,42).",
        compare: "Comparar",
        craft: "Craftar",
        ask: "Perguntar",
        skipped: "1 filtro fora da busca",
        skippedWhy: "+18 to Dexterity ficou de fora da busca no trade.",
        edit: "Editar busca",
        tier: "Tier",
        source: "Site de trade · Standard",
        cap: "Divine Orb",
        ring: "Sapphire Ring, nível de item 81",
      },
    }),
  );
</script>

<section class="price" aria-label={L.ring}>
  <header class="item">
    <Tile shape="ring" rarity="rare" size={64} label={L.ring} />
    <div class="who">
      <h2>Storm Loop</h2>
      <p class="meta"><span>Sapphire Ring</span><span class="pill">ilvl 81</span></p>
    </div>
  </header>

  <div class="hero">
    <p class="big" aria-label="{num(median)} {L.cap}">
      <Coin unit="div" size={44} />
      <span class="n" aria-hidden="true">{num(median)}</span>
      <span class="u" aria-hidden="true">div</span>
    </p>
    <p class="sub">{L.median} · {prices.length} {L.listings}</p>
  </div>

  <div class="strip">
    <div class="sc" role="img" aria-label={L.spread}>
      <span class="axis"></span>
      <span class="band" style:left="{x(lo)}%" style:width="{x(hi) - x(lo)}%"></span>
      {#each prices as p}<span class="dot" style:left="{x(p)}%"></span>{/each}
      <span class="med" style:left="{x(median)}%"></span>
    </div>
    <p class="ends"><span>{num(lo)}</span><span>{num(hi)}</span></p>
  </div>

  <div class="conf">
    <span class="lbl" id="conf">{L.confidence}</span>
    <div class="meter" role="meter" aria-labelledby="conf" aria-valuemin="0" aria-valuemax="10" aria-valuenow={prices.length} aria-valuetext="{L.high}, {prices.length}/10">
      {#each Array(10) as _, i}<span class:on={i < prices.length}></span>{/each}
    </div>
    <span class="val">{L.high}</span>
  </div>

  <details class="chip good">
    <summary>
      <span class="arrow" aria-hidden="true"><Icon name="upgrades" size={16} /></span>
      <span class="k">{L.build}</span>
      <strong>{L.upgrade} · {tr({ en: "Ring 1", "pt-BR": "Anel 1" })}</strong>
      <span class="delta">+0,42</span>
    </summary>
    <p>{L.why}</p>
  </details>

  <details class="chip warn">
    <summary>
      <span class="arrow" aria-hidden="true">i</span>
      <strong>{L.skipped}</strong>
    </summary>
    <p>{L.skippedWhy}</p>
  </details>

  <ul class="mods">
    {#each mods as m}
      <li class:off={!m.searched}>
        {#if m.tier}
          <span class="tier t{m.tier}" role="img" aria-label="{L.tier} {m.tier}">
            <b>T{m.tier}</b>
            <i aria-hidden="true">{#each Array(5) as _, i}<u class:on={i < 6 - m.tier}></u>{/each}</i>
          </span>
        {:else}
          <span class="tier none" aria-hidden="true"><b>·</b></span>
        {/if}
        <span class="t">{m.text}</span>
      </li>
    {/each}
  </ul>

  <nav class="acts">
    <button class="act"><Icon name="compare" size={22} /><span>{L.compare}</span></button>
    <button class="act"><Icon name="craft" size={22} /><span>{L.craft}</span></button>
    <button class="act"><Icon name="agent" size={22} /><span>{L.ask}</span></button>
    <button class="act ghost"><Icon name="settings" size={22} /><span>{L.edit}</span></button>
  </nav>
  <p class="src">{L.source}</p>
</section>

<style>
  .price {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-3);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame-sm);
  }
  .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  h2 {
    margin: 0;
    font-size: var(--fs-xl);
    color: var(--r-rare);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: 2px 0 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .pill {
    padding: 0 6px;
    border: 1px solid var(--chip-line);
    border-radius: 99px;
    font-size: var(--fs-xs);
    color: var(--text-2);
  }
  .hero {
    text-align: center;
    padding: var(--space-2) 0 0;
    background: radial-gradient(60% 90% at 50% 40%, var(--gold-haze), transparent);
  }
  .big {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    margin: 0;
  }
  .n {
    font-family: var(--font-display);
    font-size: 3.5rem;
    font-weight: 700;
    line-height: 1;
    font-variant-numeric: lining-nums tabular-nums;
    background: var(--title-grad);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    filter: var(--text-shadow-deep);
  }
  .u {
    align-self: flex-end;
    padding-bottom: 6px;
    font-size: var(--fs-lg);
    color: var(--text-2);
  }
  .sub {
    margin: 2px 0 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .sc {
    position: relative;
    height: 30px;
  }
  .sc span {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
  }
  .axis {
    left: 50%;
    width: 100%;
    height: 2px;
    background: var(--line-strong);
  }
  .band {
    height: 14px;
    background: var(--primary-faint);
    border-radius: 3px;
    transform: translateY(-50%) !important;
  }
  .dot {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--primary);
    border: 2px solid var(--surface);
  }
  .med {
    width: 3px;
    height: 28px;
    background: var(--focus);
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .conf {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .meter {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 3px;
  }
  .meter span {
    height: 8px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
  }
  .meter span.on {
    background: var(--success);
    border-color: var(--success);
  }
  .val {
    min-width: 2.4em;
    color: var(--success);
    font-weight: 700;
  }
  .chip {
    --c: var(--success);
    border: 1px solid var(--c);
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--c) 12%, var(--surface-sunken));
    font-size: var(--fs-sm);
  }
  .chip.warn {
    --c: var(--warn);
  }
  .chip summary {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 40px;
    padding: 4px var(--space-3);
    cursor: pointer;
    list-style: none;
    color: var(--text);
  }
  .chip summary::-webkit-details-marker {
    display: none;
  }
  .chip summary:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  .chip .arrow {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 50%;
    border: 1px solid var(--c);
    color: var(--c);
    font-weight: 700;
    font-size: var(--fs-xs);
  }
  .chip .k {
    color: var(--text-muted);
  }
  .chip .delta {
    margin-left: auto;
    color: var(--c);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .chip strong {
    color: var(--c);
  }
  .chip p {
    margin: 0;
    padding: 0 var(--space-3) var(--space-2);
    color: var(--text-2);
  }
  .mods {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 2px;
  }
  .mods li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 3px 0;
    border-bottom: 1px solid var(--line-soft);
    color: var(--r-magic);
    font-size: var(--fs-sm);
  }
  .mods li.off .t {
    color: var(--text-muted);
    text-decoration: line-through;
    text-decoration-color: var(--warn);
  }
  .tier {
    --c: var(--text-2);
    flex: none;
    display: grid;
    gap: 2px;
    justify-items: center;
    width: 40px;
  }
  .tier b {
    color: var(--c);
    font-family: var(--font-display);
    font-size: var(--fs-sm);
    line-height: 1;
  }
  .tier i {
    display: flex;
    gap: 1px;
  }
  .tier u {
    width: 6px;
    height: 3px;
    background: var(--line);
  }
  .tier u.on {
    background: var(--c);
  }
  .t1 {
    --c: var(--r-rare);
  }
  .t2 {
    --c: var(--success);
  }
  .t3 {
    --c: var(--info);
  }
  .t4,
  .t5 {
    --c: var(--text-muted);
  }
  .tier.none b {
    color: var(--text-muted);
  }
  .acts {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: var(--space-2);
  }
  .act {
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: 8px 2px;
    min-height: 56px;
    font-size: var(--fs-xs);
  }
  .src {
    margin: 0;
    text-align: center;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
</style>
