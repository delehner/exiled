## 1. Pesquisa

- [ ] 1.1 `docs/research/passive-tree-data.md`: fontes, datas, licença e política da GGG para árvore, gemas e zonas por ato
- [ ] 1.2 Levar a escolha da fonte à sessão principal (conselho se houver trade-off) antes de entrar dado em `data/`

## 2. crates/guide

- [ ] 2.1 Passivas por estágio (specs do PoB), ordem pelo caminho mais curto; sem dados da árvore, só a diferença rotulada
- [ ] 2.2 Gemas por nível (add/remove/swap)
- [ ] 2.3 Equipamento por item set → `GuideStepKind::Gear` com `SlotTarget`
- [ ] 2.4 `position(steps, level, area)`
- [ ] 2.5 Testes com `crates/build/tests/fixtures/real_0_5_0.code` e casos inválidos (sem árvore, sem item set)

## 3. Shell e UI

- [ ] 3.1 `src-tauri/src/guide.rs`: posição pelo progresso local ou nível digitado; evento `guide-position`; `get_guide`, `set_guide_level`
- [ ] 3.2 `GuidePanel.svelte` com próximos passos, marcar feito e links
- [ ] 3.3 Ferramenta `guide_next_steps` atendida por `guide::position`
- [ ] 3.4 `docs/install.md`: seção do guia

## 4. Verificação

- [ ] 4.1 fmt/clippy/test, `npm run check && npm run build`, CI verde
