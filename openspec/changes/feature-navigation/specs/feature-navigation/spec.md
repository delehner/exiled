## ADDED Requirements

### Requirement: Rotas do overlay

O overlay SHALL mostrar uma view por vez, escolhida por `nav.route` (`price`, `build`, `guide`, `upgrades`, `craft`, `agent`, `settings`), com abas para `price`, `build`, `guide`, `upgrades` e `agent` e botão voltar para a rota anterior (ou para `price` sem histórico). A view `craft` SHALL abrir só por link, com um alvo.

Código: `src/App.svelte`, `src/lib/nav.svelte.ts`

#### Scenario: Voltar

- **WHEN** o jogador vai de `price` para `upgrades` e clica em voltar
- **THEN** o overlay volta à view `price`

#### Scenario: Configurações como view

- **WHEN** o jogador clica no botão de configurações e depois clica nele de novo
- **THEN** a view `settings` abre e depois fecha, voltando à view anterior

### Requirement: Cada rota com o seu painel

Cada rota SHALL mostrar o painel da sua feature (`BuildPanel`, `GuidePanel`, `UpgradesPanel`, `CraftPanel`, `AgentPanel`, `SettingsPanel` com `AssistantSettings` e `TelemetryToggle`), com o contexto da rota (slot, item comparado, alvo do craft, pergunta pré-preenchida).

Código: `src/App.svelte`

#### Scenario: Link abre o painel com o contexto

- **WHEN** o jogador clica em "Compare to my Ring 1" no resultado do price check
- **THEN** a view `upgrades` abre o `UpgradesPanel` com o slot "Ring 1" e o item checado lado a lado

### Requirement: Nova checagem mostra a view de preço

Uma nova checagem de preço SHALL mostrar a view `price` e limpar o histórico de navegação, preservando o comportamento atual.

Código: `src/App.svelte` (evento `check`), `src/lib/nav.svelte.ts` (`showPriceCheck`)

#### Scenario: Price check com outra view aberta

- **WHEN** o jogador está no Build view e aperta a hotkey de price check
- **THEN** o overlay mostra a view `price` com o novo resultado e o botão voltar some

### Requirement: Último item checado só em memória

A cada price check, o app SHALL guardar em memória o último item já parseado (`item_parser::Item`), antes de avisar o UI, e SHALL limpá-lo quando a checagem não acha item. O app MUST NOT guardar o texto do clipboard nem persistir o item em disco, e SHALL expô-lo pelo comando `get_last_check`.

Código: `src-tauri/src/lib.rs` (`LastCheck`, campo `last_check` no `State`, `State::set_last_check`, comando `get_last_check`)

#### Scenario: Último item disponível

- **WHEN** o jogador checa um item e depois chama `get_last_check`
- **THEN** o comando devolve o item parseado daquela checagem

#### Scenario: Checagem sem item

- **WHEN** o jogador aperta a hotkey com algo que não é item no clipboard
- **THEN** `get_last_check` não devolve item nenhum

#### Scenario: Reinício zera

- **WHEN** o app é reiniciado
- **THEN** `get_last_check` não devolve item nenhum

### Requirement: Uma fonte só do item checado

Quando a checagem acha preço, o `last_check` SHALL guardar também a cotação, só se aquela checagem ainda for a última. Ele SHALL ser a única fonte do item checado: `get_last_check`, os upgrades (comparação e item checado com o preço), o preço de compra do Craft view e `ItemRef::LastChecked` do agente.

Código: `src-tauri/src/lib.rs` (`State::set_last_quote`, `State::last_checked`), `upgrades.rs`, `crafting.rs`, `agent.rs`

#### Scenario: Cotação atrasada não vai para outro item

- **WHEN** o jogador checa um raro e, antes da cotação chegar, checa outro item
- **THEN** a cotação do primeiro não fica no `last_check` do segundo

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

### Requirement: Perguntar ao assistente sobre o item

O resultado do price check SHALL oferecer "Ask the assistant", que abre a view `agent` com uma pergunta sobre o item checado pré-preenchida; a pergunta MUST NOT ser enviada sem o clique do jogador em enviar.

Código: `src/App.svelte` (`askPrompt`), `src/lib/AgentPanel.svelte` (`prompt`)

#### Scenario: Perguntar ao assistente

- **WHEN** o jogador clica em "Ask the assistant" no resultado do price check
- **THEN** a view `agent` abre com a pergunta sobre o item no campo de texto, e nada é enviado ao provedor até ele clicar em enviar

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
