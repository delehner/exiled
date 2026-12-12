> **Substituída em parte pela change `character-profiles`**: o equipamento do Wealth passa a ser o de todos os personagens da liga na visão "Liga" e o do perfil ativo na visão "Personagem". Onde esta change contradiz aquela, vale aquela.

## Why

No teste da build test20 (2026-12-01), o Denilson viu de novo os três tiers iguais: "CONTINUA IDÊNTICO BUDGET, RECOMMENDED E IDEAL". Budget, Recommended e Ideal mostravam "≥ 32.3 div", com "This tier alone: 1182 div · 3 without a price", "+7 slots without a price", "Mixed runs", "Stale" e "7 tiers kept from the last run", e preços absurdos para um personagem de nível 15: Amulet 249 div, Boots 900 div (Helmet 0,01, Body 0,04). Na aba Wealth, o equipamento aparecia como 1.181,75 div ("Gear 492346 ex, from the last build price"): "tô tentando entender de onde ele tirou esse número ABSURDO". Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

As causas:

- **Tiers achatados.** A change `build-cost-comparable-tiers` comparava os tiers só nos slots com preço nos três (`TierTotal::compared`). Quando só os únicos (mesmo preço do poe2scout nos três tiers) e dois itens baratos tinham preço em todos, os três totais viravam o mesmo número. Além disso, o teto por slot (`SlotCost::capped`) baixava budget e recommended ao preço do ideal quando a mediana do ideal (de menos anúncios) saía menor: outro jeito de achatar os tiers.
- **Outliers.** O preço era a mediana dos até 10 anúncios mais baratos. Com um ou dois anúncios, a mediana é o próprio anúncio: um par de botas a 900 div virava o preço do tier. Anúncios de manipulação de preço (muito abaixo dos outros) também entravam.
- **Wealth.** O equipamento era o total recommended do último preço da build: o preço-alvo da build, não o que o personagem está usando, e somava o outlier de 900 div.
- **"7 tiers kept".** `reused` conta preços (slot × tier), não tiers: com três tiers, "7 tiers" não faz sentido.

## What Changes

- **Preço robusto por slot e tier** (`build_cost::robust_price`): dos até 10 anúncios de um fetch, os de manipulação (abaixo de 35% da mediana, só na ponta barata, no máximo metade) saem, e o preço é o 3º mais barato do resto. Para duas buscas em que uma é mais exigente, o 3º mais barato da exigente nunca fica abaixo do da outra. Sem request novo: continua uma busca e um fetch por tier, só no clique (ADR 0006).
- **Preço duvidoso marcado com "?" e fora do total** (`Doubt`, derivado em `BuildCost::settle`, também para resultados salvos): menos de 3 anúncios válidos; amostra espalhada (preço acima de 10× o anúncio válido mais barato); acima do limite de sanidade para o nível e a raridade do item (`sanity_cap`, por exemplo 2 div para um raro de nível até 20) sem sinal forte (8 anúncios ou mais); ou um tier mais exigente mais barato que um menos exigente com preço robusto da mesma janela de 30 min (a amostra dele é manipulação; uma mediana salva antes ou um mercado que mudou entre execuções não contam). A dica mostra o motivo e o valor.
- **Tiers independentes e honestos.** Cada tier mostra a soma dos próprios preços confiáveis, com "≥" e "+N sem preço" por tier quando faltam slots (e quantos são duvidosos). Fim do total comparado e do teto que baixava um tier ao preço de outro. Tiers iguais só aparecem quando são iguais de verdade (só únicos com preço: "Tiers iguais").
- **"N preços mantidos da última execução"** no lugar de "N tiers kept". "Mixed runs" e "Stale" continuam com as mesmas regras (preços de execuções diferentes ou com 30 min de diferença; preço mais antigo com 30 min ou mais).
- **Wealth: equipamento é o que o personagem está usando.** A soma dos preços dos slots equipados (captura do equipamento): o preço de cada item fica guardado no próprio item capturado (por slot e item): o recommended confiável do último "Price current gear" que o precificou, ou o do F2 do item colocado no slot com "Use as my current item". Trocar um item apaga só o preço dele. Abrir o Wealth não faz requisição (usa as taxas em memória). Sem nenhum preço: "—" com dica de como obter. Nunca o preço-alvo da build. Snapshots antigos, cujo equipamento era o preço da build, perdem esse valor ao serem lidos (a moeda fica).
- O resumo para upgrades e o assistente (`domain::BuildCostSummary`) passa a trazer em `budget`/`recommended`/`ideal` o total próprio de cada tier, com `*_missing`.

## Capabilities

### Modified Capabilities

- `build-cost`: preço robusto e duvidoso por tier, totais próprios por tier sem achatar, contagem de preços mantidos. Substitui, da change `build-cost-comparable-tiers`, o total comparado e o teto por slot.
- `wealth`: equipamento pelos itens equipados. Substitui o requisito "Equipamento pelo último preço da build" da change `wealth-tracking`.

## Impact

- `crates/pricing/src/build_cost.rs` (`robust_price`, `Doubt`, `sanity_cap`, `SlotCost::level`/`doubt`, `TierOutcome::Priced::low`, `TierTotal::doubtful`, `BuildCost::settle`), `trade/listings.rs` (amostras no `Quote`), `wealth.rs` (`GearValue`, `EquippedSlot`, `Snapshot::gear_value`, `GearSource`), `to_domain.rs`; `crates/domain` (`CapturedItem::price`, docs do resumo); `src-tauri/src/wealth.rs`, `gear.rs`, `targets.rs`; `src/lib/BuildCostPanel.svelte`, `WealthPanel.svelte`, `types.ts`, `domain.ts`, catálogos de i18n, mock do preview.
- Testes: harness em `crates/pricing/src/build_cost/tests/sanity.rs` com conjuntos anonimizados de anúncios (`crates/pricing/tests/fixtures/listings_sanity.json`: realista, outliers, vazio, parcial, moedas misturadas) e mercados gerados; Wealth igual à soma dos slots equipados.
- Política: nenhuma busca nova, nenhum servidor de preço, sempre a liga selecionada, nenhum nome de conta ou personagem em log ou fixture.
- Sem dependência nova.
