## 1. Adaptador

- [x] 1.1 `crates/crafting/src/domain.rs` com `impl domain::CraftPlanner`
- [x] 1.2 `expected_cost` sem o que está em `unpriced`; `figures` exato ou simulado; `weights` com `WeightsOrigin`; `max_tier` como requisito
- [x] 1.3 Testes com dados sintéticos; plano impossível com `CraftError`

- [x] 1.4 `CraftPlanner::plans` com as estratégias ranqueadas do otimizador, orçamento, currencies, tempo e cancelamento; `CraftOptionSource` para #65

## 2. Shell

- [ ] 2.1 `src-tauri/src/crafting.rs`: dados da liga de `data/`, planner no `State`
- [ ] 2.2 `craft_plan(target: ItemRef)` fora da thread da UI com `rates_snapshot`; evento `craft-plan`
- [ ] 2.3 "Search buy price": uma busca + um fetch por clique (ADR 0005)
- [ ] 2.4 Ferramenta `craft_plan` do agente atendida pelo planner

## 3. UI

- [ ] 3.1 `CraftPanel.svelte`: alvo editável como filtro local, passos, pontos de decisão, comprar × craftar, origem dos preços, links para upgrades
- [ ] 3.2 `docs/install.md`: seção de crafting

## 4. Verificação

- [ ] 4.1 fmt/clippy/test, `npm run check && npm run build`, CI verde
