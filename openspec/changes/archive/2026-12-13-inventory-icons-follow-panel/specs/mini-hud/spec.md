## MODIFIED Requirements

### Requirement: Itens lembrados por célula do inventário

Com "Ícones no inventário" ligado, cada F2 com o jogo em primeiro plano e o cursor sobre a grade 12×5 ou sobre um slot de equipamento SHALL lembrar o item nessa célula ou slot, como quer que o inventário tenha aberto (tecla, baú, vendedor), sem mudar o estado do painel, e SHALL guardar com ele o resultado do aperto (preço ou sem preço) quando chegar. A célula ou o slot MUST vir só do cursor, da área cliente e do layout; nada é lido da tela.

Código: `src-tauri/src/inventory.rs` (`remember`, `set_result`), `crates/domain/src/inventory.rs` (`Grid::place_at`), `src-tauri/src/lib.rs` (`spawn_price`)

#### Scenario: Aperto sobre o inventário

- **WHEN** o jogador aperta F2 sobre um anel na terceira coluna da primeira linha do inventário
- **THEN** o anel fica lembrado na célula (2, 0), com um só Ctrl+C enviado

#### Scenario: Aperto sobre um item equipado

- **WHEN** o jogador aperta F2 sobre as botas equipadas no painel de equipamento
- **THEN** as botas ficam lembradas no slot Boots, e o resultado do aperto fica guardado com elas

#### Scenario: Aperto fora do inventário

- **WHEN** o cursor está no baú ou no vendedor
- **THEN** nada é lembrado

#### Scenario: Inventário aberto pelo baú

- **WHEN** o baú abriu o inventário (sem a tecla) e o jogador aperta F2 sobre um anel na grade
- **THEN** o anel fica lembrado, e o estado do painel não muda

#### Scenario: Rótulo do chão na área da grade

- **WHEN** o inventário está fechado e o jogador aperta F2 num rótulo do chão sobre a área da grade
- **THEN** o rótulo fica lembrado nessa célula (caso raro aceito) e o próximo F2 de um item nela o substitui

### Requirement: Tecla do inventário observada passivamente

A tecla do inventário (padrão `I`), Esc e Enter SHALL ser observados por um hook de baixo nível que MUST sempre passá-los adiante (`CallNextHookEx`), nunca registrados como atalho. O hook SHALL repassar só essas três teclas, só o primeiro key-down, nunca teclas injetadas, junto com se Ctrl, Alt, Shift ou Windows estava pressionado, e existir só com o jogo rodando e a opção ligada (ADRs 0012 e 0014). O Espaço (a esquiva do Path of Exile 2) MUST NOT ser observado. Nenhuma entrada MUST ser enviada ao jogo.

Código: `src-tauri/src/inventory.rs` (`hook`, `apply`, `KeyDown`), `crates/hotkey/src/watch.rs` (`watched_key`, `VK_SPACE`)

#### Scenario: Corrida entre o fim do jogo e um salvamento

- **WHEN** o jogo fecha enquanto o jogador desliga "Ícones no inventário"
- **THEN** o hook fica desligado: início, fim do jogo e salvamento recalculam o estado em série (`hotkey::watch::watched_key`)

#### Scenario: O jogo recebe a tecla

- **WHEN** o jogador aperta I, Esc ou Enter com o hook ativo
- **THEN** o jogo recebe a tecla normalmente (abre o inventário, fecha os painéis, abre o chat)

### Requirement: Ícones ao abrir o inventário

Os ícones SHALL seguir o painel que o exiled acredita estar aberto (`domain::inventory::Panel`), com o jogo em primeiro plano. Com ele aberto, o mini HUD SHALL mostrar cada célula e slot lembrados da liga e personagem (seta e preço quando os tem, senão um ponto) e os slots equipados com preço do equipamento capturado. As regras, em ordem:

- A tecla do inventário apertada sozinha SHALL abrir um painel fechado e fechar um aberto; com Ctrl, Alt, Shift ou Windows MUST NOT mudar nada.
- Enter SHALL abrir o chat, e Enter ou Esc SHALL fechá-lo; enquanto uma linha do chat é digitada, a tecla do inventário é uma letra e MUST NOT mudar o painel, e o Esc fecha só o chat. Alt+Enter (tela cheia) MUST NOT mudar o chat. Um chat sem Enter nem Esc por 20 s SHALL ser tido como fechado.
- Esc, fora do chat, SHALL sempre fechar o painel e esconder os ícones.
- O jogo sair do primeiro plano (alt-tab, clique em outra janela, minimizar) SHALL esconder os ícones na hora; a volta do jogo SHALL mostrá-los de novo se o painel estava aberto (o jogo o mantém aberto).
- O cursor fora da área do painel (equipamento, grade e moldura) por 4 s SHALL esconder os ícones até ele voltar à área; o painel continua aberto, e a tecla o fecha.
- O F2 MUST NOT mudar o estado. O selo do F2 cobre os ícones enquanto aparece; eles voltam quando ele some, com o painel aberto. Um aviso do guia ativo espera atrás dos ícones.

Outros painéis (mapa, social, opções) abrem com teclas que o exiled não conhece e MUST NOT ser adivinhados: um fechamento que o exiled não vê (o botão de fechar, outro painel) deixa os ícones só enquanto o cursor está sobre onde o painel estava, até o próximo Esc. Nada MUST ser enviado ao jogo e nada lido da tela.

Código: `crates/domain/src/inventory.rs` (`Panel`, `Signal`, `Change`, `AWAY_FOR`, testes), `src-tauri/src/inventory.rs` (`on_key`, `watch_panel`, `reconcile`, `show`), `src/Hud.svelte`

#### Scenario: Abrir e fechar

- **WHEN** o jogador aperta B (sua tecla do inventário) com três itens lembrados e depois aperta B de novo
- **THEN** os três ícones aparecem e depois somem

#### Scenario: Fechar com Esc

- **WHEN** o jogador abre o inventário com B e fecha com Esc
- **THEN** os ícones somem, e o próximo B os mostra de novo

#### Scenario: Esc com o inventário fechado

- **WHEN** o jogador aperta Esc sem o inventário aberto
- **THEN** nada muda, e o próximo B mostra os ícones

#### Scenario: Digitar no chat com o inventário aberto

- **WHEN** o jogador abre o inventário com B, aperta Enter, digita "trade bob", aperta Enter e depois B
- **THEN** os "b" digitados não mudam nada, e o último B fecha o inventário e esconde os ícones

#### Scenario: Esc no chat

- **WHEN** o inventário está aberto, o jogador abre o chat com Enter e o fecha com Esc
- **THEN** só o chat fecha: os ícones continuam, e o próximo B os esconde

#### Scenario: Esquiva com Espaço

- **WHEN** o jogador se esquiva com Espaço com o inventário aberto
- **THEN** nada muda nos ícones (o Espaço não é observado)

#### Scenario: Alt-tab

- **WHEN** o jogador está com o inventário aberto e troca de janela com alt-tab
- **THEN** os ícones somem; quando ele volta ao jogo, eles reaparecem, e o B seguinte os esconde (fecha o inventário)

#### Scenario: Minimizar

- **WHEN** o jogo é minimizado com o inventário aberto e restaurado depois
- **THEN** os ícones somem ao minimizar e voltam ao restaurar

#### Scenario: Cursor longe do painel

- **WHEN** o inventário está aberto e o cursor fica 4 s no mundo do jogo, longe do painel
- **THEN** os ícones somem e voltam quando o cursor volta ao painel

#### Scenario: Célula sem seta nem preço

- **WHEN** o item lembrado não tem preço (busca falhou ou desligada) nem seta (sem build)
- **THEN** a célula mostra um ponto neutro, para o jogador ver que o item foi lembrado

#### Scenario: Estado fora de passo

- **WHEN** o jogador fechou o inventário de um jeito que o exiled não vê (a tecla de outro painel) com os ícones visíveis
- **THEN** os ícones só aparecem enquanto o cursor está sobre onde o painel estava, até o próximo clique ou tecla de fechar; Esc volta o estado para fechado

### Requirement: Log da tecla e dos ícones

Cada decisão do painel (só a decisão e o estado, nunca o nome ou o código da tecla, ADR 0012) SHALL ir ao log em `debug`; cada item lembrado (célula ou slot e contagem, sem o nome), cada F2 não lembrado (motivo e posição), cada exibição dos ícones (contagem) e cada clique num ícone SHALL ir em `info`. Nenhuma tecla apertada MUST ir ao log.

Código: `src-tauri/src/inventory.rs` (`remember`, `on_key`, `watch_panel`, `show`, `inventory_open`, `apply`), `crates/hotkey/src/watch.rs` (`key_name`)

#### Scenario: Diagnóstico

- **WHEN** o jogador aperta F2 sobre um item da grade, abre o inventário com a tecla e fecha com Esc
- **THEN** o log tem uma linha `info` "item remembered", uma "icons shown" com o número de lugares e uma `debug` "close signal", sem dizer qual tecla

### Requirement: Ícones do inventário em pílula

Cada ícone do inventário SHALL ser a mesma pílula compacta do selo, menor (~17 px de altura), no canto inferior direito da célula ou do slot, com o olho do exiled quando o lugar tem espaço (a partir de ~67 px; em 1080p, nas células, só a seta e o preço), uma dica com a seta e o preço e "Clique para abrir no exiled".

Código: `src/Hud.svelte` (`.tag`), `src/lib/hud.ts` (`iconSummary`)

#### Scenario: Inventário em 1440p

- **WHEN** o jogador abre o inventário com itens lembrados num jogo em 2560×1440
- **THEN** cada célula e slot lembrados mostram a pílula com o olho, a seta e o preço curto

## ADDED Requirements

### Requirement: Ícones nos itens equipados

O painel de equipamento SHALL ter geometria fixa em relação à grade (`domain::inventory::EquipSlot`: armas I/II do conjunto visível, elmo, corpo, amuleto, anéis, luvas, cinto, botas, frascos e amuletos de carga), em células a partir do canto da grade; a calibração da grade SHALL mover e escalar os slots junto. Os ícones dos slots SHALL aparecer sempre que os da grade aparecem.

Código: `crates/domain/src/inventory.rs` (`SLOTS`, `Grid::slot_area`, `Grid::icons_area`, testes)

#### Scenario: Equipamento aberto

- **WHEN** o jogador apertou F2 no elmo e nas botas equipados e abre o inventário
- **THEN** o elmo e as botas mostram seus ícones nos slots, junto com os ícones da grade

### Requirement: Preço do equipamento capturado nos slots

Um slot equipado sem F2 lembrado SHALL mostrar o preço do equipamento capturado da aba Build, quando ela tem um: o último resultado da liga atual, só da memória. Isso MUST NOT fazer busca nova. O slot com F2 lembrado mostra o do F2.

Código: `src-tauri/src/inventory.rs` (`gear_icons`, `gear_prices`, testes)

#### Scenario: Equipamento capturado com preço

- **WHEN** a aba Build tem o preço do equipamento capturado com o amuleto a 249 div, e o jogador não apertou F2 no amuleto
- **THEN** o slot do amuleto mostra o ícone com 249 e o ícone da Divine, sem busca nova

### Requirement: Só os ícones recebem cliques

A janela dos ícones SHALL aceitar cliques só enquanto o cursor está sobre um ícone; no resto MUST deixar os cliques passarem para o jogo. A página informa onde desenhou os ícones (`hud_icons_fit`, limitado e conferido). A janela MUST NOT ser ativada (`WS_EX_NOACTIVATE`): o jogo continua em primeiro plano.

Código: `src-tauri/src/hud.rs` (`hud_icons_fit`, `icon_hit`, `set_icons_clickable`, `IconHits`, testes), `src-tauri/src/inventory.rs` (`reconcile`), `src-tauri/capabilities/hud.json`

#### Scenario: Clique ao lado do ícone

- **WHEN** o jogador clica na mesma célula, fora do ícone
- **THEN** o clique chega ao jogo (pega o item)

### Requirement: Clique no ícone abre o resultado guardado

O clique num ícone SHALL abrir o overlay na tela do item com o item e o resultado guardados daquele F2, sem tirar o foco do jogo e sem rodar as ações do aperto. Ele MUST NOT fazer busca nova; buscar de novo só pelo botão da tela do item, no clique do jogador. No slot com preço do equipamento capturado, o clique SHALL abrir a aba Build.

Código: `inventory.rs` (`inventory_open`), `overlay.rs` (`show_without_focus`), `Hud.svelte`, `App.svelte`

#### Scenario: Clique no ícone de um frasco

- **WHEN** o jogador clica no ícone de um frasco lembrado com preço
- **THEN** o overlay abre na tela do item com esse frasco e o preço guardado, nenhuma busca vai ao trade e o jogo continua em primeiro plano

#### Scenario: O overlay só ganha o foco no clique dentro dele

- **WHEN** o overlay abriu pelo clique num ícone e o jogador volta a apertar teclas no jogo
- **THEN** as teclas vão ao jogo, os ícones continuam, e o overlay só recebe o foco se o jogador clicar dentro dele
