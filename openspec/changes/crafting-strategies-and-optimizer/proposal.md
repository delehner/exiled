## Why

O Denilson pediu (issue #72, 2026-11-30): "Crie mais estratégias de craft, acho que o spam de essências é só uma das possíveis." Com poucas estratégias fixas, o motor (change `crafting-engine`, PR #70) não acha o caminho mais barato para a maioria dos alvos. Pedida explicitamente por ele, a change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Operações novas no motor, como dados: omens como modificadores de uma currency, desecration (pool desecrated e revelação), fracturing, foresight (Hinekora's Lock), limites de 1 mod crafted e 1 desecrated, caps por classe (joias) e métodos com ilvl máximo e tags exigidas (bones).
- Biblioteca de estratégias montadas para o alvo a partir do que os dados oferecem, com regras de parada, guia e notas de modelagem.
- Otimizador: precifica todas as estratégias aplicáveis e as ordena por custo esperado, com p50/p90, chance dentro do orçamento e risco, num orçamento de tempo.
- Solver de MDP (caminho mais curto estocástico): a melhor ação para cada estado do item, inclusive recomeçar com base nova, para comparar com as estratégias fixas.
- Fora desta change: estratégias salvas pelo jogador (change `user-strategies`) e a UI (change `crafting-ui-integration`).

## Capabilities

### New Capabilities

- `crafting-strategies`: operações avançadas como dados, biblioteca de estratégias, otimizador e solver de MDP.

### Modified Capabilities

- Nenhuma na `main`. Estende a capability `crafting-engine` da change de mesmo nome, que precisa entrar antes.

## Impact

- Issue #72; branch `agent/72-crafting-strategies` (ainda sem PR), saída do motor do PR #70.
- `crates/crafting/src/data.rs`, `engine.rs`, `evaluate.rs`, `guide.rs`, `strategy.rs`, `mdp.rs` (novo), `strategies/{mod,optimize,policy}.rs` (novos); fixtures `tests/fixtures/synthetic_ops.json`, testes `tests/{ops,library,mdp}.rs`.
- Sem dependência nova.
- Depende do merge do PR #70.
