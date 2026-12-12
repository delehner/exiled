## ADDED Requirements

### Requirement: Só item equipado vira equipamento

Um item SHALL entrar no equipamento capturado só se o cursor, lido passivamente no aperto do F2, estava sobre um slot do equipamento pela geometria calibrada do inventário. Da bolsa, de outro lugar ou sem calibração MUST NOT ser salvo, mas SHALL ser precificado. O aperto continua com um único Ctrl+C.

Código: `crates/domain/src/inventory.rs` (`press_place`), `crates/domain/src/capture.rs` (`route_press`), `src-tauri/src/targets.rs`

#### Scenario: Slot do equipamento é salvo

- **WHEN** com o inventário calibrado e aberto, a captura guiada espera o Elmo e o jogador aperta F2 com o cursor sobre o slot do Elmo
- **THEN** o elmo é guardado no slot e a captura passa ao próximo

#### Scenario: Célula da bolsa não é salva, mas é precificada

- **WHEN** sem captura guiada, o jogador aperta F2 sobre um item numa célula da bolsa
- **THEN** a view do item mostra e precifica o item, e o equipamento capturado não muda

#### Scenario: Bolsa durante a captura guiada

- **WHEN** a captura guiada espera um slot e o jogador aperta F2 sobre a bolsa
- **THEN** nada é guardado (um aperto de captura nunca precifica), o slot continua esperando e o painel diz para apertar sobre o slot do equipamento

#### Scenario: Geometria desconhecida não salva

- **WHEN** não há calibração do inventário para o tamanho atual da janela do jogo, ou o jogo não está em primeiro plano, e o jogador aperta F2
- **THEN** nada é salvo no equipamento; durante uma captura guiada o painel diz para calibrar o inventário em Configurações

#### Scenario: Usar como meu item atual só com item equipado

- **WHEN** o último item verificado veio da bolsa e o jogador clica em "Usar como meu item atual"
- **THEN** nada é salvo e a view diz que só um item apertado sobre o slot do equipamento pode ser salvo

### Requirement: F2 sobre um item equipado salva sozinho

Um aperto do F2 sobre um slot do equipamento SHALL salvar ou substituir o item daquele slot no personagem ATIVO, sem clique, com o preço do aperto quando chegar, e a view SHALL mostrar "Salvo em <slot>". Sem personagem ativo MUST NOT salvar e a view SHALL dizer para escolher um.

Código: `crates/domain/src/capture.rs` (`GearStore::save_pressed`), `src-tauri/src/gear.rs` (`save_pressed`)

#### Scenario: Anel equipado salvo com o preço

- **WHEN** há um personagem ativo e o jogador aperta F2 sobre o Anel 2 no inventário aberto e calibrado
- **THEN** o anel substitui o Anel 2 desse personagem em `profiles.json`, a view mostra "Salvo em Anel 2" e, quando o preço chega, ele fica no anel (valor do equipamento no Wealth)

#### Scenario: Sem personagem ativo

- **WHEN** nenhum personagem está ativo e o jogador aperta F2 sobre um slot do equipamento
- **THEN** nada é salvo e a view diz para escolher um personagem em Build

#### Scenario: Bolsa continua sem salvar

- **WHEN** o jogador aperta F2 sobre um item da bolsa com um personagem ativo
- **THEN** o item é precificado e o equipamento não muda

### Requirement: Entradas salvas da bolsa antes da correção

O `profiles.json` não guarda onde um item estava, então itens da bolsa salvos antes desta change MUST NOT ser apagados por suposição. Cada slot capturado SHALL ter um controle para removê-lo: "Restaurar do PoB" com build importada, e "Remover?" ✓ ✕ sem build.

Código: `src/lib/BuildCostPanel.svelte`, `src-tauri/src/gear.rs` (`gear_restore`)

#### Scenario: Remover um item salvo por engano

- **WHEN** sem build importada, o jogador clica em remover num slot capturado e confirma com ✓
- **THEN** o item sai do equipamento do personagem ativo e do valor do equipamento
