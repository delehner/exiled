## 1. Adaptador

- [x] 1.1 `crates/crafting/src/domain.rs` com `impl domain::CraftPlanner`
- [x] 1.2 `expected_cost` sem o que está em `unpriced`; `figures` exato ou simulado; `weights` com `WeightsOrigin`; `max_tier` como requisito
- [x] 1.3 Testes com dados sintéticos; plano impossível com `CraftError`

- [x] 1.4 `CraftPlanner::plans` com as estratégias ranqueadas do otimizador, orçamento, currencies, tempo e cancelamento; `Arc<EnginePlanner>` como `CraftPlanner` para o `PlannerOptions` de #65

## 2. Shell

- [x] 2.1 `src-tauri/src/crafting.rs`: dados da liga publicados (`LeagueStore`, cache, fallback sintético avisado na UI), planner no `State`
- [x] 2.2 `craft_plan(target: ItemRef)` fora da thread da UI com `rates_snapshot`; evento `craft-plan`
- [x] 2.3 "Search buy price": uma busca + um fetch por clique (ADR 0005)
- [x] 2.4 Ferramenta `craft_plan` do agente atendida pelo planner (`crafting::craft_plan_tool`, `craft_plan_for_agent` no shell; o `ToolBackend` de #66 chama)

## 3. UI

- [x] 3.1 `CraftPanel.svelte`: alvo editável como filtro local, passos, pontos de decisão, comprar × craftar, origem dos preços, links para upgrades
- [x] 3.2 `docs/install.md`: seção de crafting

- [x] 3.3 Links "Craft this" (price check, não únicos) e "Craft" (slot do Build view, não únicos) com a rota `craft`

## 4. Verificação

- [ ] 4.1 fmt/clippy/test, `npm run check && npm run build`, CI verde
