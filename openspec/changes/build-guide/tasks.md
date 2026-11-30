## 1. Pesquisa

- [x] 1.1 `docs/research/passive-tree-data.md`: fontes, datas, licença e política da GGG para árvore, gemas e zonas por ato
- [x] 1.2 Fonte decidida pela sessão principal e pelo Denilson: export oficial da GGG, gerador + manifest com hashes no git, arquivo no CDN (nada de dataset grande no repositório)

## 2. crates/guide

- [x] 2.1 Passivas por estágio (specs do PoB), ordem pelo caminho mais curto até cada notable; sem dados da árvore, só a diferença rotulada
- [x] 2.2 Gemas por skill set (add/remove/swap)
- [x] 2.3 Equipamento por item set → `GuideStepKind::Gear` com `SlotTarget`
- [x] 2.4 `position(steps, level, area)`
- [x] 2.5 Testes com `crates/build/tests/fixtures/real_0_5_0.code`, fixtures sintéticas e casos inválidos (sem árvore, sem item set, nó fora dos dados, hash errado, schema errado)
- [x] 2.6 Gerador `gen-passive-tree` e `data/passive-tree/manifest.json`; `data/NOTICE`

## 3. Shell e UI

- [x] 3.1 `src-tauri/src/guide.rs`: posição pelo nível digitado, progresso local ou nível do build; evento `guide-position`; `get_guide`, `set_guide_level`; download verificado e cache da árvore
- [x] 3.2 `GuidePanel.svelte` com próximos passos, marcar feito e links
- [x] 3.3 `guide_next_steps` atendida por `guide::agent::next_steps` (`src-tauri/src/guide.rs::agent_next_steps`, ligada ao `ToolBackend` pelo #66)
- [x] 3.4 `docs/install.md`: seção do guia
- [x] 3.5 `release.yml`: job `tree-data` e upload em `updates/data/passive-tree/`

## 4. Verificação

- [x] 4.1 fmt/clippy/test, clippy do app para `x86_64-pc-windows-msvc`, `npm run check && npm run build`
- [ ] 4.2 CI verde no PR (roda quando o Denilson tira o PR de draft)
