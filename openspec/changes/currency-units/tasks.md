## 1. Pricing e configurações

- [x] 1.1 `pricing::units`: `UnitPrefs`, `UnitView`, `Snapshot::convert`, `CurrencyRates`, `Pricer::currency_rates`, `convert`, `to_base`
- [x] 1.2 `currency_units` em `Settings` com migração de arquivos antigos; `set_view_unit`; `set_settings` preserva as escolhas por view
- [x] 1.3 Testes: conversão, recusa sem preço, unidades oferecidas, padrões e migração das configurações

## 2. Orçamentos e UI

- [x] 2.1 `craft_plan` (`budget_unit`) e `suggest_upgrades` (`budget`, `budget_unit`) convertem no backend
- [x] 2.2 `money.svelte.ts`, `UnitSelect.svelte`; seletores no Build cost, Craft, Upgrades e Wealth; padrão em Settings
- [x] 2.3 Docs: `CLAUDE.md`, `README.md`

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no jogo um orçamento em chaos no Craft e no Upgrades
