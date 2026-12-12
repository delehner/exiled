## Why

No teste da build test17 (2026-12-01), o Denilson viu "Budget mais caro do que recommended e ideal": Budget 49,4 div, Recommended e Ideal 28,7 div. O resultado salvo mostra a causa: cada tier somava só os slots em que tinha preço. As buscas Recommended e Ideal da arma e das luvas não acharam anúncios e as botas ficaram pendentes (a execução parou no limite do trade), então Recommended e Ideal somavam só os únicos, e o Budget somava os únicos mais a arma, as luvas (22,5 div) e as botas. Ideal igual a Recommended não era fallback: os dois tinham exatamente os mesmos slots com preço (só os únicos). Os preços ainda vinham de duas execuções (7 tiers mantidos da anterior, únicos reprecificados ~6 min depois). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

As buscas não tinham bug: cada tier pede pelo menos o que o tier abaixo pede (mesma categoria e raridade, mínimos maiores ou iguais), e as luvas do Budget custam 22,5 div porque o Budget mantém o mod principal delas (+2 to Level of all Projectile Skills, buscado com pelo menos +1), raro em luvas no trade.

## What Changes

- Comparação nos mesmos slots: `TierTotal::compared` soma só os slots com preço nos três tiers (`BuildCost::compared_slots`); a view compara e mostra esses totais, com "≥" e "+N slots without a price" quando algum slot fica de fora, e mostra à parte o total próprio do tier ("This tier alone: X · N without a price", `TierTotal::value`).
- Ordem dos tiers por slot: um tier com preço acima de um tier mais exigente (mediana de menos anúncios, por exemplo) é mostrado e somado pelo preço do mais exigente, marcado com "≤" e o preço da própria busca na dica (`SlotCost::price`, `SlotCost::capped`). O preço da busca continua guardado no tier.
- Execuções misturadas: `BuildCost::mixed_runs` quando há tiers mantidos de uma execução anterior ou preços com 30 minutos ou mais de diferença; a view mostra "Mixed runs" com o intervalo (do mais antigo ao mais novo). Cada tier mostra a idade do próprio preço na dica.
- O resumo para upgrades e o assistente (`domain::BuildCostSummary`) traz nos totais `budget`/`recommended`/`ideal` os comparados, com `compared_slots` e `not_compared`; a soma própria de cada tier vai em `*_own`, que não se comparam entre tiers. A barra de participação da view divide o total comparado.
- `BuildCost::settle` deriva tudo isso no fim de cada execução e em cada resultado salvo lido de volta (arquivos antigos ganham as mesmas regras). O resumo para upgrades e o assistente usa os preços já ordenados.
- Sem mudança nas buscas: uma busca e um fetch por tier, só no clique, pelo limitador, na liga selecionada (ADR 0006).

## Capabilities

### Modified Capabilities

- `build-cost`: totais comparados nos mesmos slots, ordem budget ≤ recommended ≤ ideal por slot, execuções misturadas marcadas.

## Impact

- `crates/pricing/src/build_cost.rs` (`BuildCost::settle`, `SlotCost::price`/`capped`, `TierTotal::compared`, `compared_slots`, `newest_price_at`, `mixed_runs`), `crates/pricing/src/build_cost/saved.rs`, `crates/pricing/src/to_domain.rs`, testes com o resultado salvo e os itens da test17 (`crates/pricing/tests/fixtures/build_price_test17.json`, `pob_test17_gear.xml`); `src/lib/BuildCostPanel.svelte`, `src/lib/types.ts`, catálogos de i18n; docs `CLAUDE.md`, `docs/install.md`, `docs/architecture.md`.
- Política: nenhuma busca nova; nada sai da máquina.
- Sem dependência nova.
