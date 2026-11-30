## 1. Crate `filter`

- [x] 1.1 Parser sem perdas, modelo de blocos e testes de ida e volta (fixtures sintéticas)
- [x] 1.2 Gerador (bases e classes do build, faixas de preço, esconder inútil) e lista de regras permitidas
- [x] 1.3 `compose` com a verificação do resultado, nome do arquivo e data

## 2. Shell

- [ ] 2.1 Gravador protegido compartilhado (`fs_save.rs`) para `.build` e `.filter`
- [ ] 2.2 Pasta do filtro (Known Folder, confirmação), listagem e leitura somente leitura com limite
- [ ] 2.3 Download do filtro do NeverSink (versão e sha256 fixados, cache do app)
- [ ] 2.4 Comandos com limites nas entradas; lista de preços do `pricing`

## 3. UI

- [ ] 3.1 Tela "Filter" com fonte, opções, rigor, prévia, Save filter, FilterBlade e instruções
- [ ] 3.2 Textos nos 7 idiomas; só tokens do tema

## 4. Documentação

- [ ] 4.1 Inegociáveis em `CLAUDE.md` e `openspec/config.yaml`
- [ ] 4.2 README, `docs/install.md`, `docs/architecture.md`, `docs/dependencies.md`, `NOTICE`, `docs/launch-day.md`

## 5. Verificação

- [ ] 5.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate`
- [ ] 5.2 No jogo (Denilson): `Import "x.filter"` funciona no PoE 2; onde fica o seletor de filtro; botão de recarregar; recarregar sem reiniciar
