## 1. Pricing

- [x] 1.1 `BuildCost::settle`: preço por tier com a ordem budget ≤ recommended ≤ ideal (`SlotCost::price`, `capped`), totais próprios e comparados (`TierTotal::compared`, `compared_slots`), `newest_price_at` e `mixed_runs`
- [x] 1.2 `settle` no fim de cada execução e em cada resultado salvo lido; resumo de domínio com os preços ordenados
- [x] 1.3 Testes com o resultado salvo da test17 (totais próprios não comparáveis, comparação nos mesmos slots, execuções misturadas), teto e marcação por slot, e as buscas dos itens da test17 encaixadas de budget a ideal
- [x] 1.4 `BuildCostSummary` com os totais comparados, `compared_slots`, `not_compared` e `*_own` (Rust e `src/lib/domain.ts`), teste com a test17

## 2. UI

- [x] 2.1 `BuildCostPanel.svelte`: totais comparados com "≥" e "+N", total próprio do tier à parte, "≤" no slot com teto, idade por tier e "Mixed runs"
- [x] 2.2 Chaves novas nos sete catálogos; docs `CLAUDE.md`, `docs/install.md`, `docs/architecture.md`

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no jogo com a test17: totais na mesma base, "Mixed runs" e "≥"
