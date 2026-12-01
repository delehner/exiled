## ADDED Requirements

### Requirement: Equipamento atual ao lado da build

Com uma build importada, o equipamento capturado do personagem ativo MUST NOT substituir os itens da build: a build é o alvo e o equipamento capturado é o atual. A view Build SHALL oferecer os modos Build, Atual e Comparar, e o modo Comparar SHALL mostrar, por slot, o item atual, o da build e os atributos que o item atual não alcança.

Código: `src-tauri/src/builds.rs` (`Builds::active`, `gear_equipment`), `src-tauri/src/gear.rs` (`compare_gear`), `src/lib/GearCompare.svelte`

#### Scenario: Elmo capturado diferente do da build

- **WHEN** há uma build importada e o elmo capturado difere do dela
- **THEN** o modo Build mostra o elmo da build, o modo Atual mostra o capturado e o modo Comparar mostra os dois com os atributos que faltam

### Requirement: Precificar o equipamento atual

"Precificar atual" SHALL precificar os itens capturados com o mesmo preço por slot da build e as mesmas regras do ADR 0006 (uma busca e uma busca de itens por item, limitador de taxa, cancelável, só no clique), guardar o resultado à parte da build e mostrar o total e quanto falta para a build.

Código: `src-tauri/src/builds.rs` (`PriceSet::Gear`, `run_price`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Falta para a build

- **WHEN** a build e o equipamento atual têm preço
- **THEN** a view mostra "falta X para a build" pela diferença dos totais

### Requirement: Upgrades com alvo da build e item atual

Com build importada e equipamento capturado, as sugestões de Upgrades SHALL usar os alvos da build e os itens capturados como itens atuais.

Código: `src-tauri/src/upgrades.rs` (`report`)

#### Scenario: Slot sem item capturado

- **WHEN** um slot da build não tem item capturado
- **THEN** o plano o trata como vazio, onde investir primeiro
