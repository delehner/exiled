## ADDED Requirements

### Requirement: Busca da progressão de equipamento

`Pricer::price_progression` SHALL buscar no trade, para um slot do build e um nível, os stats do tier budget na fração do nível (`progression_fraction`), qualquer base da classe do item, raridade não única e requisito de nível até o nível (`TradeFilters.required_level`, `req_filters.lvl`), uma busca e um fetch pelo rate limiter. Em toda outra busca o filtro de nível requerido SHALL ficar desligado.

Código: `crates/pricing/src/build_cost.rs`, `filters.rs`, `trade/query.rs`

#### Scenario: Um clique

- **WHEN** o jogador clica em "Price it" no anel, no nível 20
- **THEN** é feita uma busca, com `lvl` máximo 20 e sem tipo de base

#### Scenario: Filtros antigos

- **WHEN** a UI manda filtros de "Search again" sem `required_level`
- **THEN** a busca é aceita, sem filtro de nível requerido
