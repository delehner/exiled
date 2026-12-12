## Why

No escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #67): guia de crafting e "comprar vs. craftar", ligando o motor de crafting (#57) ao resto do app pelos contratos de `crates/domain` (`CraftPlanner`, `CraftTarget`, `CraftPlanSummary`; ADR 0009; `docs/architecture.md`, "Crafting"). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `crates/crafting/src/domain.rs`: `impl domain::CraftPlanner` (alvo do `domain` → motor; `Evaluation` → `CraftPlanSummary` na unidade base de `Rates`; `unpriced`, `figures`, `weights`).
- `src-tauri/src/crafting.rs`: dados da liga publicados (download verificado do nosso site por `crafting::remote::LeagueStore`, cache, fallback para o cache antigo e para `data/synthetic/` embutido, sempre avisado), planner no `State`, comando `craft_plan(target: ItemRef)` fora da thread da UI, evento `craft-plan`, só com `Pricer::rates_snapshot`.
- Comprar vs. craftar: preço de compra do último build cost ou do último item checado; busca nova só por clique em "Search buy price".
- `src/lib/CraftPanel.svelte`: alvo editável (stats, tier, ilvl), orçamento e currencies do jogador, estratégias ranqueadas do otimizador (inclusive a política ótima), guia com pontos de decisão, rótulo da origem dos pesos.
- `domain`: `CraftRequest`, `CraftPlans`, `CraftPlanOption`, `CraftRisk`, `CraftSkipped`, `CraftPlanner::plans`, `CraftTarget::from_item` e `impl CraftPlanner for Arc<T>` (o `upgrades::PlannerOptions` de #65 recebe o planner compartilhado), com o espelho em `src/lib/domain.ts`.

## Capabilities

### New Capabilities

- `crafting-ui`: adaptador do motor para o `domain`, plano de craft no shell, comprar vs. craftar e painel de crafting.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #67, branch `agent/67-crafting-ui` (base `agent/57-crafting-engine`, com as branches de estratégias #72 e de dados #71). Depende do motor (#57, PR #70, branch `agent/57-crafting-engine`) e dos dados (#56, #71) na `main`.
- `crates/crafting/src/domain.rs` (novo), `src-tauri/src/crafting.rs` (novo), `src/lib/CraftPanel.svelte` (novo), `docs/install.md`, `src-tauri/tauri.conf.json` (recurso `data/`), `src-tauri/src/lib.rs` (`last_check`, igual a #63), `src/App.svelte`, `src/lib/BuildPanel.svelte`.
