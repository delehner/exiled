## Why

No teste no jogo, o Denilson (2026-11-30) viu que o preço da build se perde ao reabrir o overlay (a view pede para precificar de novo) e que, quando a execução para cedo (limite do trade, Cancel), "Price this build" precifica tudo de novo, gastando buscas já feitas. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- O último resultado de cada build (hash do código, nunca o código) e liga é salvo em `build-price.json` no diretório de configuração do app, com as cotações por slot e tier, o momento de cada preço (`at`), o fim da execução (`priced_at`) e o estado de cada tier (preço, falha, pendente, trade desligado) e o motivo da parada. Restaurado no início e ao importar de novo a mesma build; mostrado com a idade; depois de 30 minutos (a regra do cache) fica marcado como desatualizado, mas continua visível. Até 16 resultados; formato versionado, arquivo inválido ou de versão mais nova é ignorado, entrada inválida é descartada sozinha.
- O resultado mostrado é sempre o da liga atual (`SavedBuildPrices::current`); com a liga ainda desconhecida, nenhum resultado salvo é mostrado como atual.
- Falhas ganham `transient` (indisponibilidade do poe2scout ou do trade, taxas que não convertem): "Price missing only" tenta de novo; falhas definitivas (sem anúncios, sem stats) ficam como prontas.
- Retomar: com um resultado parcial, a view oferece "Price missing only" (padrão) e "Re-price all". "Price missing only" (`PriceMode::Missing`) reaproveita os tiers com preço ou com falha definitiva e busca só os `pending` (e os `trade_disabled`, se o trade foi ligado); únicos são reprecificados pelo poe2scout. Resultado de outra liga não é reaproveitado. As buscas continuam só no clique, uma por vez pelo limitador (ADR 0006).
- `BuildCost` ganha `priced_at` e `reused`; `TierOutcome::Priced` ganha `at`; tipos com `Deserialize` (e `Rarity`).

## Capabilities

### Modified Capabilities

- `build-cost`: resultado salvo por build e liga, idade e desatualização, "Price missing only" / "Re-price all".

## Impact

- `crates/pricing/src/build_cost.rs`, `crates/pricing/src/build_cost/saved.rs` (novo), `crates/pricing/src/build_cost/tests.rs`, `crates/item_parser/src/model.rs` (`Rarity: Deserialize`), `src-tauri/src/builds.rs`, `src-tauri/src/lib.rs`, `src/lib/BuildCostPanel.svelte`, `src/lib/types.ts`; docs `CLAUDE.md`, `README.md`.
- Política: nenhuma busca nova sem clique; nada sai da máquina; o código da build não é duplicado no arquivo novo.
- Sem dependência nova (hash FNV-1a próprio).
