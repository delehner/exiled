## ADDED Requirements

### Requirement: Rotas do overlay

O overlay SHALL mostrar uma view por vez, escolhida por `nav.route` (`price`, `build`, `guide`, `upgrades`, `craft`, `agent`, `settings`), com abas para `price`, `build`, `guide`, `upgrades` e `agent` e botão voltar para a rota anterior (ou para `price` sem histórico). A view `craft` SHALL abrir só por link, com um alvo. Views ainda sem painel SHALL mostrar um placeholder com o contexto da rota.

Código: `src/App.svelte`, `src/lib/nav.svelte.ts`, `src/lib/Placeholder.svelte`

#### Scenario: Voltar

- **WHEN** o jogador vai de `price` para `upgrades` e clica em voltar
- **THEN** o overlay volta à view `price`

#### Scenario: Configurações como view

- **WHEN** o jogador clica no botão de configurações e depois clica nele de novo
- **THEN** a view `settings` abre e depois fecha, voltando à view anterior

#### Scenario: Feature ainda não implementada

- **WHEN** o jogador navega para `agent` antes da issue do agente entrar
- **THEN** a view mostra o placeholder "Coming soon"

### Requirement: Nova checagem mostra a view de preço

Uma nova checagem de preço SHALL mostrar a view `price` e limpar o histórico de navegação, preservando o comportamento atual.

Código: `src/App.svelte` (evento `check`), `src/lib/nav.svelte.ts` (`showPriceCheck`)

#### Scenario: Price check com outra view aberta

- **WHEN** o jogador está no Build view e aperta a hotkey de price check
- **THEN** o overlay mostra a view `price` com o novo resultado e o botão voltar some

### Requirement: Último item checado só em memória

A cada price check, o app SHALL guardar em memória o último item já parseado (`item_parser::Item`), antes de avisar o UI, e SHALL limpá-lo quando a checagem não acha item. O app MUST NOT guardar o texto do clipboard nem persistir o item em disco, e SHALL expô-lo pelo comando `get_last_check`, usado como `ItemRef::LastChecked` pelas ferramentas do agente.

Código: `src-tauri/src/lib.rs` (campo `last_check` no `State`, `State::set_last_check`, comando `get_last_check`)

#### Scenario: Último item disponível

- **WHEN** o jogador checa um item e depois chama `get_last_check`
- **THEN** o comando devolve o item parseado daquela checagem

#### Scenario: Checagem sem item

- **WHEN** o jogador aperta a hotkey com algo que não é item no clipboard
- **THEN** `get_last_check` não devolve item nenhum

#### Scenario: Reinício zera

- **WHEN** o app é reiniciado
- **THEN** `get_last_check` não devolve item nenhum

### Requirement: Links entre features só quando fazem sentido

O resultado do price check SHALL oferecer "Compare to my slot" só com build importado e quando `domain::slot::slots_for_item_class` (comando `item_slots`) devolve slots: os slots do item que o build tem, ou todos quando o build não tem nenhum deles; com vários, um botão por slot. "Craft this" SHALL aparecer só para itens normais, mágicos ou raros.

Código: `src/App.svelte`, `src-tauri/src/lib.rs` (`item_slots`), `crates/domain/src/slot.rs`

#### Scenario: Sem build importado

- **WHEN** o jogador checa um anel raro sem build importado
- **THEN** "Compare to my slot" não aparece e "Craft this" aparece

#### Scenario: Único

- **WHEN** o jogador checa um item único
- **THEN** "Craft this" não aparece

#### Scenario: Anel com dois slots

- **WHEN** o jogador checa um anel com um build importado que usa "Ring 1" e "Ring 2"
- **THEN** o resultado oferece "Compare to my" com um botão para "Ring 1" e outro para "Ring 2"

### Requirement: Links por slot do build

O Build view SHALL oferecer "Upgrades" e "Craft" por slot e a tabela de custo do build "Craft vs buy" por slot; ambos MUST NOT oferecer craft para únicos.

Código: `src/lib/BuildPanel.svelte`, `src/lib/BuildCostPanel.svelte`

#### Scenario: Slot de único no Build view

- **WHEN** o Build view lista um slot com item único
- **THEN** o slot mostra "Upgrades" e não mostra "Craft"

### Requirement: Navegar não toca o jogo nem a rede

Navegar entre views MUST NOT disparar busca de trade, leitura de clipboard, input ao jogo nem requisição de rede (`docs/architecture.md`, "Policy matrix"); a view de preço só lê dados locais (`get_build`, `item_slots`) para decidir os links.

Código: `src/lib/nav.svelte.ts`, `src/App.svelte`

#### Scenario: Ir para upgrades a partir do price check

- **WHEN** o jogador clica em "Compare to my slot"
- **THEN** nenhuma busca de trade nem leitura de clipboard acontece
