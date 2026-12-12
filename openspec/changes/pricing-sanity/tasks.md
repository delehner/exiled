## 1. Pricing

- [x] 1.1 `robust_price`: sem anúncios de manipulação, 3º mais barato; `TierOutcome::Priced::low`
- [x] 1.2 `Doubt` e `sanity_cap` em `BuildCost::settle` (poucos anúncios, amostra espalhada, acima do nível, mais barato que um tier menos exigente); fim de `capped` e de `TierTotal::compared`; `TierTotal::doubtful`
- [x] 1.3 `BuildCostSummary` com o total próprio de cada tier
- [x] 1.4 Wealth: `Snapshot::gear_value` (soma dos slots equipados), `CapturedItem::price` do F2, `GearSource` e descarte do equipamento dos snapshots antigos

## 2. UI

- [x] 2.1 `BuildCostPanel.svelte`: total próprio por tier com "≥" e "+N sem preço", "?" no preço duvidoso com motivo, "N preços mantidos"
- [x] 2.2 `WealthPanel.svelte`: equipamento dos itens equipados ou "—" com dica; chaves nos sete catálogos; mock do preview

## 3. Testes e verificação

- [x] 3.1 Harness com conjuntos anonimizados (outliers, vazio, parcial, moedas misturadas) e mercados gerados: tiers em ordem com alvos distintos, nunca três totais idênticos por artefato, outliers fora, totais limitados
- [x] 3.2 Teste: equipamento do Wealth igual à soma dos slots equipados; snapshot antigo perde o preço da build
- [x] 3.3 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [ ] 3.4 Conferir no jogo com a test20: tiers distintos, botas de 900 div com "?" e fora do total, Wealth com o equipamento usado
