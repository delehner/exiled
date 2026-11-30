## Why

No escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #65), o exiled compara um item com o slot do build e ranqueia upgrades por ganho por divine (Fases 2 e 3 do `docs/plan.md`; `docs/architecture.md`, "Upgrades"; ADR 0009). No mesmo dia ele ampliou o escopo (comentário na #65): otimizar a build inteira e dizer em qual item vale mais a pena investir com o orçamento do jogador. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Novo `crates/upgrades` (puro, sem Tauri, sem rede; depende de `domain` e `item_parser`): `compare(slot, candidate) -> SlotComparison` e `suggest(...) -> Vec<UpgradeSuggestion>` ordenado por `gain_per_divine`.
- Otimização da build inteira: por slot, opções manter, comprar (p50 da busca de trade feita por clique) e craftar (plano do motor, #57/#67); escolha de uma opção por slot maximizando o ganho dentro do orçamento (mochila de múltipla escolha por DP, restrições para ganhos que não somam, busca local determinística se a DP não der conta); risco conservador (p90) e esperado (média).
- `src-tauri/src/upgrades.rs`: `compare_with_slot(slot)` e `suggest_upgrades(budget_divines?, slot?)`, só com dados em memória.
- `src/lib/UpgradesPanel.svelte` e `src/lib/SlotCompare.svelte`.

## Capabilities

### New Capabilities

- `upgrade-suggestions`: comparação com o slot, ranking por ganho por divine e otimização da build inteira dentro do orçamento.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #65 (corpo e comentário de 2026-11-30); sem branch nem PR no momento desta change.
- `crates/upgrades/**`, `src-tauri/src/upgrades.rs`, `src/lib/UpgradesPanel.svelte`, `src/lib/SlotCompare.svelte`, `docs/install.md`.
- Opções de craft dependem de #67; sem ela, só manter/comprar. A comparação a partir do price check depende de #63.
