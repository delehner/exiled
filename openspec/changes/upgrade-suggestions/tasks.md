## 1. Comparação e ranking

- [x] 1.1 `compare(slot, candidate)`: deltas por chave (pseudo totais somando implícitos e runas), `meets_target`, `score` ponderado
- [x] 1.2 Pesos v1 documentados (1.0; resistências e atributos até o valor do build; vida 1.5; teto 1.25) em `crates/upgrades/src/stats.rs`
- [x] 1.3 `suggest(...)` ordenado por `gain_per_divine`, preço sempre com origem
- [x] 1.4 Testes: candidato melhor/pior/igual, slot sem alvo, classe sem slot, anel em "Ring 1"/"Ring 2"

## 2. Otimização da build inteira

- [x] 2.1 Opções por slot: manter, comprar (tiers do build cost), craftar (`CraftOptionSource`; `PlannerOptions` sobre o planner do crafting quando os dados carregam, `NoCraftOptions` antes), item checado
- [x] 2.2 Alocação por DP (mochila de múltipla escolha) com restrições de ganhos que não somam (resistências e atributos no build inteiro; item checado em um slot)
- [x] 2.3 Busca tabu determinística quando a DP não prova o ótimo
- [x] 2.4 Risco: chance de caber no orçamento (amostragem com semente fixa), conservador (p90) e esperado (média)
- [x] 2.5 Saída "invista primeiro aqui" com custo, ganho por divine e guia de cada passo
- [x] 2.6 Testes contra força bruta (aditivo, resistência sobrando, item checado, preços aleatórios com semente)

## 3. Shell e UI

- [x] 3.1 `src-tauri/src/upgrades.rs`: `get_upgrade_context`, `compare_with_slot`, `suggest_upgrades`, só estado em memória
- [x] 3.2 `UpgradesPanel.svelte` e `SlotCompare.svelte`: lado a lado, ranking com motivo e origem, filtro de orçamento e slot, visão esperada/conservadora, links para o Build view ("Price this build") e para o plano de craft
- [x] 3.3 Ferramenta `suggest_upgrades`: saída `UpgradeReport` em `domain::tools`; `upgrades::report` (shell) é a função que o `ToolBackend` da #66 chama
- [x] 3.4 `docs/install.md`: seção de upgrades
- [x] 3.5 Integração do 1.0: item checado do `last_check` compartilhado (sai o `remember_check`), planner do crafting como fonte de craft, `suggest_upgrades` ligado no agente

## 4. Verificação

- [x] 4.1 fmt/clippy/test, `npm run check && npm run build`, `openspec validate --all --strict`
- [ ] 4.2 CI verde (App: Build no Windows)
