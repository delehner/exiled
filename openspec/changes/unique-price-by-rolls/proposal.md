## Why

Bug do Denilson: um único ("Constricting Command", corrompido) foi precificado só pelo preço do poe2scout pelo nome (3,0 ex, "por unidade", "faixa 3,00–3,00"), enquanto uma cópia melhor rolada estava a 10 div no trade. A regra dele: "Mesmo sendo Unique, precisa comparar os mods e permitir editar os filtros." Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Único passa a ser precificado por uma busca no trade que o jogador inicia com um clique, como um raro: nome e base, um filtro por linha que rola (com o mínimo do roll do item menos a folga de sempre, sem máximo) e o estado corrompido quando o item é corrompido. Linhas fixas ficam na lista, desligadas. Uma busca e uma busca de itens por clique, no mesmo limitador de taxa.
- O botão Filtros abre o mesmo editor de filtros dos raros para únicos (ligar e desligar linhas, mínimos e máximos, corrompido, qualidade), e anúncios e comprar também valem para únicos.
- O preço do poe2scout pelo nome aparece só como "Preço base do único" (um piso, com dica), nunca como o preço do item.
- "Por unidade" e "faixa x–y" ficam só para empilháveis.
- O veredito "para a sua build" já compara os rolls do item com o alvo do slot; ganha testes com o mesmo único melhor e pior rolado.

## Capabilities

### Modified Capabilities

- `price-check`: preço de únicos pelos rolls, filtros editáveis, preço base rotulado.

## Impact

- `crates/pricing` (`filters.rs`, `trade/query.rs`, `lib.rs`), `src-tauri/src/lib.rs` (`price_event`, `CheckEvent`), `src/` (`ItemHub`, `PriceHero`, `types.ts`), 7 catálogos de i18n, `crates/upgrades` (testes).
- Inegociáveis: uma busca e uma busca de itens por clique, só trade2 pela interface isolada e opcional, sem credenciais; nada novo enviado ao jogo. Sem dependência nova.
