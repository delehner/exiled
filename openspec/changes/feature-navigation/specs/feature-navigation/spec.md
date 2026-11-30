## ADDED Requirements

### Requirement: Rotas do overlay

O overlay SHALL mostrar uma view por vez, escolhida por `nav.route` (`price`, `build`, `guide`, `upgrades`, `craft`, `agent`, `settings`), com botão voltar para a rota anterior. Uma nova checagem de preço SHALL voltar à view `price`, preservando o comportamento atual. Views ainda sem painel SHALL mostrar um placeholder.

Código: `src/App.svelte`, `src/lib/nav.svelte.ts`, `src/lib/Placeholder.svelte` (planejado)

#### Scenario: Price check com outra view aberta

- **WHEN** o jogador está no Build view e aperta a hotkey de price check
- **THEN** o overlay mostra a view `price` com o novo resultado

#### Scenario: Voltar

- **WHEN** o jogador vai de `price` para `upgrades` e clica em voltar
- **THEN** o overlay volta à view `price`

#### Scenario: Feature ainda não implementada

- **WHEN** o jogador navega para `agent` antes da issue do agente entrar
- **THEN** a view mostra o placeholder "coming soon"

### Requirement: Último item checado só em memória

A cada price check, o app SHALL guardar em memória o último item já parseado (`item_parser::Item`), MUST NOT guardar o texto do clipboard nem persistir o item em disco, e SHALL expô-lo pelo comando `get_last_check`, usado como `ItemRef::LastChecked` pelas ferramentas do agente.

Código: `src-tauri/src/lib.rs` (planejado: campo `last_check` no `State`, comando `get_last_check`)

#### Scenario: Último item disponível

- **WHEN** o jogador checa um item e depois chama `get_last_check`
- **THEN** o comando devolve o item parseado daquela checagem

#### Scenario: Reinício zera

- **WHEN** o app é reiniciado
- **THEN** `get_last_check` não devolve item nenhum

### Requirement: Links entre features só quando fazem sentido

O resultado do price check SHALL oferecer "Compare to my slot" só com build importado e quando `domain::slot::slots_for_item_class` devolve slots (vários slots = escolher), e "Craft this" só para itens normais, mágicos ou raros. O Build view SHALL oferecer "Upgrades" e "Craft" por slot, MUST NOT oferecer "Craft" para únicos.

Código: `src/lib/QuoteView.svelte`, `src/lib/BuildPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `crates/domain/src/slot.rs`

#### Scenario: Sem build importado

- **WHEN** o jogador checa um anel raro sem build importado
- **THEN** "Compare to my slot" não aparece e "Craft this" aparece

#### Scenario: Único

- **WHEN** o jogador checa um item único
- **THEN** "Craft this" não aparece

#### Scenario: Anel com dois slots

- **WHEN** o jogador clica em "Compare to my slot" num anel com build importado
- **THEN** o overlay pede para escolher entre "Ring 1" e "Ring 2"

### Requirement: Navegar não toca o jogo nem a rede

Navegar entre views MUST NOT disparar busca de trade, leitura de clipboard, input ao jogo nem requisição de rede (`docs/architecture.md`, "Policy matrix").

Código: `src/lib/nav.svelte.ts`

#### Scenario: Ir para upgrades a partir do price check

- **WHEN** o jogador clica em "Compare to my slot"
- **THEN** nenhuma busca de trade nem leitura de clipboard acontece
