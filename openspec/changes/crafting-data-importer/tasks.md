## 1. Importador dev-only

- [x] 1.1 Crate `xtask` e alias `cargo xtask` (`.cargo/config.toml`), fora do app
- [x] 1.2 `cargo xtask crafting-data --id <liga>` com o pin de `xtask/rules/<liga>/league.json`, cache e `--repoe-dir` offline
- [x] 1.3 `manifest.json`, `bases.json`, `mods.json`, `pools.json` com ordem estável; mesma entrada, mesmos bytes
- [x] 1.4 Primeira liga gerada localmente: `data/forbidden-rites/` (jogo 0.5.5.10: 1.711 mods regulares e 241 desecrated, 1.887 bases, 31 classes, ~2,2 MB; pacote de 1,4 MB)
- [ ] 1.5 Extração própria de essências, currencies com nível mínimo e omens com `pathofexile-dat` (pesquisa, seção 3.1; fica para depois)

## 2. Regras escritas à mão

- [x] 2.1 `rules.json` com caps por raridade, caps de joia rara 2+2 e limites crafted/desecrated 1+1, com fonte
- [x] 2.2 `currencies.json` e `essences.json` com fonte
- [x] 2.3 Regras em `xtask/rules/<liga>/`, versionadas; `data/*/` fora do git, exceto `data/synthetic/`

## 3. Loader e mapeamento

- [x] 3.1 `League::load(dir)` e `League::folders(data_root)` em `crates/crafting/src/loader.rs`, com erro por arquivo
- [x] 3.2 Teste de integridade sobre todas as pastas de `data/*/` presentes
- [x] 3.3 `Engine::from_parsed` em `crates/crafting/src/from_parsed.rs` (template, afixo, faixa de valor, tier) com `unmatched`, `skipped` e `ambiguous`
- [x] 3.4 Testes do mapeamento com capturas reais (liga sintética sempre; liga real quando gerada)
- [x] 3.5 Loader preenche `Dataset::limits`, `classes[].rarities` e `kind`/`tags` dos mods, com teste

## 4. Distribuição

- [x] 4.1 `cargo xtask crafting-publish`: pacote por liga com nome pelo SHA-256 e `index.json`, conferidos como o app confere
- [x] 4.2 Job `crafting-data` no `release.yml` (pacotes imutáveis, índice por último, invalidação), documentado em `docs/release.md` e `data/README.md`
- [x] 4.3 `crafting::remote::LeagueStore`: download, verificação, cache e reserva (cache antigo, depois liga sintética), testado sem rede
- [ ] 4.4 Ligar o `LeagueStore` ao app (comando Tauri, `Fetch` HTTPS fora da thread da UI, liga sintética embutida) junto com a UI de crafting
- [ ] 4.5 Primeira publicação: acontece no próximo release (tag `v*`)

## 5. Desempenho, atribuição e fechamento

- [x] 5.1 Teste de tempo com o pool real (passo, avaliação, simulação e otimizador com MDP)
- [x] 5.2 Atribuição à GGG no `NOTICE` e no `data/README.md`
- [x] 5.3 `docs/dependencies.md` (`reqwest` no xtask, `sha2` no crafting), verificações e PR em draft
- [ ] 5.4 Arquivar esta change
