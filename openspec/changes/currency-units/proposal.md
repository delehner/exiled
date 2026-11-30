## Why

O Denilson (2026-11-30) não consegue escolher a moeda ao definir um orçamento ou ler um valor: o Craft é sempre em exalted, o Upgrades sempre em divine, o Build cost em exalted ou divine conforme o valor. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `pricing::units`: `UnitPrefs` (padrão global + última unidade por view: `craft`, `upgrades`, `build_cost`, `wealth`), `Snapshot::convert`, `Pricer::currency_rates` (Chaos, Exalted, Divine primeiro, depois outras moedas que o poe2scout precifica), `Pricer::convert` e `Pricer::to_base` (recusam, nunca adivinham, unidade sem preço).
- Configurações: `currency_units` em `settings.json` (arquivos antigos recebem o padrão: divine, e o orçamento do Craft em exalted, como era); padrão global em Settings; a última escolha de cada view salva por `set_view_unit` (nunca por um save das configurações).
- Orçamentos: o Craft envia o orçamento com a unidade e o backend converte uma vez para a moeda base do planner (`craft_plan`, `budget_unit`); o Upgrades envia `budget` + `budget_unit` e o backend converte para divines (`suggest_upgrades`); o agente continua com `budget_divines`.
- Exibição: Build cost, Craft, Upgrades e Wealth mostram valores na unidade da view (`UnitSelect.svelte`, `money.svelte.ts`); sem taxas do poe2scout, voltam ao comportamento anterior.

## Capabilities

### New Capabilities

- `currency-units`: unidade escolhida por view, padrão global e conversão de orçamentos.

## Impact

- `crates/pricing/src/units.rs` (novo), `crates/pricing/src/lib.rs` (`Error::Unit`), `src-tauri/src/money.rs` (novo), `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/crafting.rs`, `src-tauri/src/upgrades.rs`, `src/lib/money.svelte.ts`, `src/lib/UnitSelect.svelte` (novos), `src/lib/CraftPanel.svelte`, `src/lib/UpgradesPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src/lib/WealthPanel.svelte`, `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`; docs `CLAUDE.md`, `README.md`.
- Política: só taxas do poe2scout; nenhuma busca no trade.
- Sem dependência nova.
