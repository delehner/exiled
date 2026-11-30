## Why

No escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #65), o exiled compara um item com o slot do build e ranqueia upgrades por ganho por divine (Fases 2 e 3 do `docs/plan.md`; `docs/architecture.md`, "Upgrades"; ADR 0009). No mesmo dia ele ampliou o escopo (comentário na #65): otimizar a build inteira e dizer em qual item vale mais a pena investir com o orçamento do jogador. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Novo `crates/upgrades` (puro, sem Tauri, sem rede; depende de `domain` e `item_parser`): `compare(slot, candidate) -> SlotComparison`, `suggest(...) -> Vec<UpgradeSuggestion>` ordenado por `gain_per_divine` e `report(...) -> UpgradeReport` (sugestões e plano da build inteira); trait `CraftOptionSource` com `NoCraftOptions` (a #67 liga o motor) e `PlannerOptions` sobre qualquer `CraftPlanner`.
- `domain`: novos `UpgradeReport`, `InvestmentPlan`, `InvestmentStep`, `RiskView`, `Solver`; `ToolOutput::SuggestUpgrades` passa a levar o `UpgradeReport` (espelho em `src/lib/domain.ts`).
- Otimização da build inteira: por slot, opções manter, comprar (p50 da busca de trade feita por clique) e craftar (plano do motor, #57/#67); escolha de uma opção por slot maximizando o ganho dentro do orçamento (mochila de múltipla escolha por DP, restrições para ganhos que não somam, busca local determinística se a DP não der conta); risco conservador (p90) e esperado (média).
- `src-tauri/src/upgrades.rs`: `get_upgrade_context`, `compare_with_slot(slot)` e `suggest_upgrades(budget_divines?, slot?)`, só com dados em memória; guarda o último item checado (parseado) até a #63 trazer o `last_check` compartilhado.
- `src/lib/UpgradesPanel.svelte` e `src/lib/SlotCompare.svelte`.

## Capabilities

### New Capabilities

- `upgrade-suggestions`: comparação com o slot, ranking por ganho por divine e otimização da build inteira dentro do orçamento.

### Modified Capabilities

- `domain-layer`: `UpgradeReport` como saída de `suggest_upgrades`.

## Impact

- Issue #65 (corpo e comentário de 2026-11-30); branch `agent/65-upgrades`.
- `crates/upgrades/**`, `src-tauri/src/upgrades.rs`, `src/lib/UpgradesPanel.svelte`, `src/lib/SlotCompare.svelte`, `docs/install.md`; pontos de contato: `Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/builds.rs` (`profile_and_cost`), `src/App.svelte`, `CLAUDE.md`, `README.md`, `docs/architecture.md`.
- Tipo do `domain` alterado: `ToolOutput::SuggestUpgrades` (lido pela #66).
- Opções de craft dependem de #67; sem ela, só manter/comprar. A comparação a partir do price check depende de #63.
