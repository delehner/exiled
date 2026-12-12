## MODIFIED Requirements

### Requirement: Sugestões de upgrade e passos do guia

`SlotComparison` SHALL comparar stats e pesos, nunca dano simulado; `UpgradeSuggestion` SHALL ser ranqueada por `gain_per_divine` e indicar a fonte (checado, compra ou craft); `UpgradeReport` (sugestões e `InvestmentPlan`s) SHALL ser a saída de `suggest_upgrades`. `GuideStep` e `GuidePosition` SHALL descrever passos por nível e só os próximos.

Código: `crates/domain/src/upgrade.rs`, `crates/domain/src/guide.rs`, `crates/domain/src/tools.rs`

#### Scenario: Fonte da sugestão serializada

- **WHEN** uma sugestão vem do item recém-checado sem preço
- **THEN** a fonte serializa como `{"kind": "checked", "price": null}`

#### Scenario: Forma do relatório de upgrades

- **WHEN** a ferramenta `suggest_upgrades` devolve um relatório sem planos
- **THEN** o JSON é `{"tool": "suggest_upgrades", "result": {"suggestions": [], "expected": null, "conservative": null, "notes": [...]}}`
