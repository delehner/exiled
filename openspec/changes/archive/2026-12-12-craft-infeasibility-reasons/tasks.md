## 1. Mod híbrido

- [x] 1.1 `StatTarget.hybrid` preenchido por `SlotTarget::from_item` quando o texto é avançado
- [x] 1.2 `EnginePlanner::map_target`: linhas de um híbrido viram um requisito (um afixo, um tier); texto simples agrupa por `group_hybrids`
- [x] 1.3 Tela: uma linha por híbrido

## 2. Motivo do alvo impossível

- [x] 2.1 `CraftIssue` e `CraftError::Infeasible`; `map_target` e `plans` devolvem os motivos com as linhas
- [x] 2.2 Tela: linhas marcadas, motivos traduzidos nos 7 idiomas, "Planejar sem as linhas impossíveis"

## 3. Verificação

- [x] 3.1 Testes: híbrido com dados sintéticos e reais, cada motivo, limites por lado
- [x] 3.2 `cargo fmt`, clippy (Linux e Windows), `cargo test --workspace --exclude exiled`, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
