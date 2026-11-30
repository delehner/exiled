## 1. Importador dev-only

- [x] 1.1 Crate `xtask` e alias `cargo xtask` (`.cargo/config.toml`), fora do app
- [x] 1.2 `cargo xtask crafting-data --league <nome> --out <dir>` com pin padrão do RePoE, cache e `--repoe-dir` offline
- [x] 1.3 `manifest.json`, `bases.json`, `mods.json`, `pools.json` com ordem estável; arquivos à mão nunca tocados
- [x] 1.4 Primeira pasta gerada: `data/forbidden-rites/` (jogo 0.5.5.10)
- [ ] 1.5 Extração própria de essências, currencies com nível mínimo e omens com `pathofexile-dat` (pesquisa, seção 3.1; incerto se entra nesta change ou fica para depois)

## 2. Regras escritas à mão

- [x] 2.1 `rules.json` com caps por raridade, caps de joia rara 2+2 e limites crafted/desecrated 1+1, com fonte
- [x] 2.2 `currencies.json` e `essences.json` com fonte

## 3. Loader e mapeamento

- [x] 3.1 `League::load(dir)` e `League::folders(data_root)` em `crates/crafting/src/loader.rs`, com erro por arquivo
- [ ] 3.2 Teste de integridade sobre todas as pastas de `data/*/`
- [x] 3.3 `Engine::from_parsed` em `crates/crafting/src/from_parsed.rs` (template, afixo, faixa de valor, tier) com `unmatched`, `skipped` e `ambiguous`
- [ ] 3.4 Mais testes do mapeamento com capturas reais

## 4. Desempenho, atribuição e fechamento

- [ ] 4.1 Teste de desempenho com os ~2.600 mods reais
- [x] 4.2 Atribuição à GGG no `NOTICE` e no `data/README.md` (em andamento na branch)
- [ ] 4.3 `docs/dependencies.md` (xtask com `reqwest`), commit, verificações e PR em draft
- [ ] 4.4 Arquivar esta change
