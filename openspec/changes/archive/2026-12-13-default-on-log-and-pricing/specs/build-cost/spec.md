## MODIFIED Requirements

### Requirement: Trade desligado precifica só únicos

Com `trade_enabled` desligado pelo jogador (o padrão é ligado desde o 1.0.2, ADR 0016), o clique SHALL precificar só os únicos pelo poe2scout, os demais slots SHALL ficar `trade_disabled` e nada MUST ser enviado ao trade.

Código: `crates/pricing/src/build_cost.rs` (`BuildCostOptions`, `TierOutcome::TradeDisabled`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Build com trade desligado

- **WHEN** o jogador clica "Price this build" com trade desligado
- **THEN** os únicos recebem preço, os raros mostram "off" (dica "The trade site is off in the settings") e nenhuma requisição vai ao trade
