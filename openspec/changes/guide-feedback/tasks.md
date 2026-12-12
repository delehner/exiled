## 1. Guia

- [x] 1.1 Painel: passos marcados listados e desmarcáveis; "Reset progress" com confirmação
- [x] 1.2 `tree.rs`: tags dos nós a partir dos stats (`tags_of`), schema 2, manifest regenerado do mesmo export
- [x] 1.3 `passives.rs`: `Focus` (skill principal, arma, notables do build) e ordem por valor por ponto, caminhos conectados, divisão nos destinos do caminho, desempate determinístico
- [x] 1.4 `gear.rs`: último item set como "Goal:", nível do build quando não há outro
- [x] 1.5 Aviso do Build Planner do jogo no painel (sem botão de copiar: o jogo lê arquivo, não código)

## 2. Progressão de equipamento

- [x] 2.1 `domain::GearProgression`/`GearStat` (+ espelho TS)
- [x] 2.2 `upgrades::progression::plan` (stats do tier budget na fração do nível, objetivo e preço budget do build cost)
- [x] 2.3 `pricing`: `TradeFilters.required_level`, `progression_fraction`, `progression_filters`, `Pricer::price_progression`
- [x] 2.4 `src-tauri`: `GuideView.gear` e comando `price_guide_gear` (um clique, uma busca)
- [x] 2.5 Painel: "Gear for level N" com "Price it", objetivo, links para upgrades e craft

## 3. Revisão

- [x] 3.1 Tags: linhas que enfraquecem o inimigo não são `defence` (testes por caso)
- [x] 3.2 Preços limpos quando o log muda o nível
- [x] 3.3 Ids dos passos pelo nó de destino; chave das marcas pelos ids ordenados
- [x] 3.4 "Price it" com os stats do texto "Now:" (`ProgressionStat`)

## 4. Verificação

- [x] 4.1 Testes: ordem com árvore sintética e com a árvore real 0.5.5 + `real_0_5_0.code` (ignorado, `EXILED_PASSIVE_TREE`), tags, filtros da progressão, busca única, desserialização sem o campo novo, plano da progressão
- [x] 4.2 fmt/clippy/test, clippy do app para `x86_64-pc-windows-msvc`, `npm run check && npm run build`, `openspec validate`
- [ ] 4.3 Publicar o arquivo da árvore com schema 2 (**App: Data** na `main`) antes da próxima release
