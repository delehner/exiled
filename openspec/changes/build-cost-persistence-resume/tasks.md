## 1. Pricing

- [x] 1.1 `Deserialize` em `BuildCost` e tipos filhos; `at` em `TierOutcome::Priced`, `priced_at` e `reused` em `BuildCost`; cache com o horário Unix
- [x] 1.2 `PriceMode` e `Pricer::price_build_resuming` (reaproveita tiers prontos da mesma liga)
- [x] 1.3 `build_cost::saved`: `SavedBuildPrices` (versão, limite, busca por build e liga, migração de arquivos antigos), `code_hash`
- [x] 1.4 Testes: ida e volta, liga, limite, arquivo inválido ou mais novo, migração sem `version`/`at`, desatualização, retomada após reinício, "Re-price all", outra liga, trade ligado depois

## 2. App e UI

- [x] 2.1 `builds.rs`: carrega e salva `build-price.json`, restaura no início e na reimportação, `price_build` com `mode`
- [x] 2.2 `BuildCostPanel.svelte`: idade, desatualizado, "Price missing only" (padrão com resultado parcial) e "Re-price all"
- [x] 2.3 Docs: `CLAUDE.md`, `README.md`

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no jogo: parar por limite, reabrir o overlay e retomar
