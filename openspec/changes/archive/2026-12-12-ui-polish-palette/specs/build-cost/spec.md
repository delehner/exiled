## ADDED Requirements

### Requirement: Nota quando os tiers coincidem

Quando os totais dos três tiers forem iguais e houver slots sem preço, o painel SHALL explicar que só os itens com preço entram e que os tiers se separam quando os demais forem precificados.

Código: `src/lib/BuildCostPanel.svelte`

#### Scenario: Só únicos precificados

- **WHEN** só os únicos têm preço e os três totais são 73.8 com 7 slots sem preço
- **THEN** o painel mostra a nota de que os tiers ainda são iguais
