## MODIFIED Requirements

### Requirement: Ferramentas tipadas com JSON schema

O agente SHALL ter exatamente as ferramentas `price_item`, `build_summary`, `build_cost`, `slot_targets`, `craft_plan`, `suggest_upgrades`, `guide_next_steps` e `vendor_search_string`, cada uma com nome, descrição, JSON schema de entrada e uso de rede (`local`, `aggregated` ou `trade`). As chamadas SHALL ser parseadas para o enum `ToolCall` no formato `{"name", "input"}`.

Código: `crates/domain/src/tools.rs` (`ToolName::spec`, `ToolSpec`, `ToolCall`)

#### Scenario: Schema válido

- **WHEN** o teste percorre `ToolName::ALL`
- **THEN** cada `input_schema` é um JSON válido de tipo `object`

#### Scenario: Chamada do provedor

- **WHEN** o provedor devolve `{"name": "craft_plan", "input": {"slot": "Ring 1"}}`
- **THEN** ela vira `ToolCall::CraftPlan { slot: "Ring 1" }`

#### Scenario: Busca do vendedor

- **WHEN** o provedor devolve `{"name": "vendor_search_string", "input": {"preset": "crafting_bases"}}`
- **THEN** ela vira `ToolCall::VendorSearchString { preset: Some(CraftingBases) }`, de uso de rede `local`, e a saída é a mesma `VendorSearch` do Upgrades view; o agente não copia nem digita o texto
