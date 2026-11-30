## 1. Comparação e ranking

- [ ] 1.1 `compare(slot, candidate)`: deltas por `StatTarget.template` (pseudo totais somando implícitos e runas), `meets_target`, `score` ponderado
- [ ] 1.2 Pesos v1 documentados (1.0; resistências até o cap; vida com peso maior)
- [ ] 1.3 `suggest(...)` ordenado por `gain_per_divine`, preço sempre com origem
- [ ] 1.4 Testes: candidato melhor/pior/igual, slot sem alvo, classe sem slot, anel em "Ring 1"/"Ring 2"

## 2. Otimização da build inteira

- [ ] 2.1 Opções por slot: manter, comprar (p50 do trade por clique), craftar (plano do motor, quando #67 existir)
- [ ] 2.2 Alocação por DP (mochila de múltipla escolha) com restrições de ganhos que não somam
- [ ] 2.3 Busca local determinística por cima quando a DP exata não der conta
- [ ] 2.4 Risco: chance de caber no orçamento, conservador (p90) e esperado (média)
- [ ] 2.5 Saída "invista primeiro aqui" com custo, ganho por divine e guia de cada passo

## 3. Shell e UI

- [ ] 3.1 `src-tauri/src/upgrades.rs`: `compare_with_slot`, `suggest_upgrades`, só estado em memória
- [ ] 3.2 `UpgradesPanel.svelte` e `SlotCompare.svelte`: lado a lado, ranking com motivo e origem, filtro de orçamento, links
- [ ] 3.3 Ferramenta `suggest_upgrades` do agente atendida por `upgrades::suggest`
- [ ] 3.4 `docs/install.md`: seção de upgrades

## 4. Verificação

- [ ] 4.1 fmt/clippy/test, `npm run check && npm run build`, CI verde
