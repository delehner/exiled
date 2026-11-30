## 1. Pricing

- [x] 1.1 `pricing::wealth`: `WealthSnapshot`, `WealthLog` (versão, ordem, limite, arquivo inválido), `clean_counts`, `Snapshot::value_currency`, `Pricer::wealth_snapshot`
- [x] 1.2 Testes: valor da moeda e do equipamento, unidade diferente, contagens inválidas, ordem e limite, arquivo inválido ou mais novo

## 2. App e UI

- [x] 2.1 `src-tauri/src/wealth.rs`: `wealth.json`, `get_wealth`, `add_wealth_snapshot`, `delete_wealth_snapshot`
- [x] 2.2 `WealthPanel.svelte`: formulário, gráfico SVG, seletor de unidade, tabela; aba "Wealth"
- [x] 2.3 Docs: `CLAUDE.md`, `README.md`

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no jogo com moedas reais e um preço de build
