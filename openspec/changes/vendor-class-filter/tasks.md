## 1. Filtro de classe

- [x] 1.1 `upgrade_terms`: termo `class` (papel `All`) com as classes de item dos slots do build
- [x] 1.2 Testes: besta nunca casa varinha/lança, o limite mantém a classe, só a classe sobrando = sem busca, jogador desliga o filtro
- [x] 1.3 Nota `vendor_all_terms_off` e texto da introdução nos 7 idiomas; `docs/research/vendor-search.md`

## 2. Verificação

- [x] 2.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [ ] 2.2 Conferir no jogo: num build de besta, F6 só acende bestas (e as outras classes do build), nenhuma varinha ou lança
