## ADDED Requirements

### Requirement: Janelas do overlay independentes

Cada janela (overlay, selo do F2, toasts, ícones do inventário e calibração, guia, pergunta "Qual personagem?") SHALL abrir e fechar sozinha; mostrar ou esconder uma MUST NOT esconder ou atrasar outra, e uma vista nova só substitui a da mesma janela. Exceção (1.0.1): o overlay aberto SHALL esconder o selo, o guia e a pergunta, que tomariam os cliques dele; o guia e a pergunta voltam quando ele fecha. Nenhuma MUST tirar o foco do jogo.

Código: `hud.rs` (`overlay_opened`), `domain::hud_windows`

#### Scenario: Guia do mapa com os ícones de preço

- **WHEN** os ícones de preço do inventário estão na tela e o jogador abre a janela do guia do mapa (atalho do guia da zona)
- **THEN** a janela do guia aparece e os ícones continuam na tela

#### Scenario: Ícones com o guia aberto

- **WHEN** a janela do guia está na tela e o jogador abre o inventário com os ícones ligados
- **THEN** os ícones aparecem e a janela do guia continua

#### Scenario: Overlay aberto

- **WHEN** o selo do F2, a janela do guia, um toast e os ícones estão na tela e o jogador abre o overlay com F3
- **THEN** o overlay abre sem tirar o foco do jogo, o selo e o guia somem e o toast e os ícones continuam; ao fechar o overlay o guia volta

#### Scenario: Uma fecha, as outras ficam

- **WHEN** o selo do F2, um toast, os ícones, a janela do guia e a pergunta estão na tela e o selo some no tempo dele
- **THEN** só o selo some; o toast, os ícones, o guia e a pergunta continuam

## MODIFIED Requirements

### Requirement: Janela do mini HUD

O app SHALL ter uma janela do mini HUD por vista, no processo do overlay: `hud` (selo do F2), `hud-toast` (toasts), `hud-icons` (ícones do inventário e calibração), `hud-guide` (janela do guia) e `hud-pick` (pergunta "Qual personagem?"). Cada uma SHALL ser transparente, sempre no topo, não focável e oculta ao iniciar, e SHALL desenhar só as vistas endereçadas a ela. Elas MUST NOT tirar o foco do jogo e SHALL aparecer só enquanto o Path of Exile 2 roda. A capability delas MUST ter só `core:event:default` e os comandos do HUD.

Código: `src-tauri/tauri.conf.json`, `src-tauri/capabilities/hud.json`, `src-tauri/src/hud.rs` (`Surface`), `src-tauri/src/lifecycle.rs`, `src/main.ts`, `src/Hud.svelte`

#### Scenario: O jogo mantém o foco

- **WHEN** uma janela do HUD aparece ou o jogador clica nela
- **THEN** o Path of Exile 2 continua sendo a janela em primeiro plano

#### Scenario: O jogo fecha

- **WHEN** o Path of Exile 2 fecha com janelas do HUD visíveis
- **THEN** todas escondem e não aparecem de novo até o jogo voltar

### Requirement: Tempo de vida do selo

Enquanto o preço carrega, o olho do selo SHALL pulsar de leve (sem spinner; mais devagar com movimento reduzido). Ele SHALL sumir cerca de 4 s depois de completo, no próximo aperto (que o substitui) ou num clique nele, e MUST ficar enquanto o ponteiro está sobre ele. Um toast, os ícones, o guia ou a pergunta MUST NOT escondê-lo; abrir o overlay SHALL escondê-lo (o overlay mostra o mesmo item).

Código: `src-tauri/src/hud.rs` (`hide_after`, `hud_hold`), `src/Hud.svelte`

#### Scenario: Ponteiro sobre o selo

- **WHEN** o jogador para o ponteiro sobre o selo
- **THEN** o selo fica até o ponteiro sair, e some uns 4 s depois

#### Scenario: Overlay aberto com o selo na tela

- **WHEN** o selo está na tela e o jogador abre o overlay com F3
- **THEN** o overlay abre na tela do item e o selo some na hora

### Requirement: Abrir o overlay a partir do selo

Um clique no selo SHALL esconder o selo e abrir o overlay na tela do item do aperto, sem tirar o foco do jogo. O atalho de mostrar/ocultar (F3) SHALL abrir o overlay na mesma tela, também sem foco. Os toasts e os ícones continuam; o guia e a pergunta esperam o overlay fechar. O overlay SHALL guardar o resumo do selo numa região `aria-live` e anunciá-lo quando for aberto.

Código: `src-tauri/src/hud.rs` (`hud_open`), `src-tauri/src/overlay.rs` (`show`), `src/App.svelte` (`onHud`), `src/lib/hud.ts` (`summary`)

#### Scenario: Clique no selo

- **WHEN** o jogador clica no selo de um anel com a janela do guia na tela
- **THEN** o selo some, o overlay abre na tela do item com esse anel e a janela do guia some até o overlay fechar

### Requirement: Ícones ao abrir o inventário

Os ícones SHALL seguir o painel que o exiled acredita estar aberto (`domain::inventory::Panel`), com o jogo em primeiro plano. Com ele aberto, o mini HUD SHALL mostrar cada célula e slot lembrados da liga e personagem (seta e preço quando os tem, senão um ponto) e os slots equipados com preço do equipamento capturado. As regras, em ordem:

- A tecla do inventário apertada sozinha SHALL abrir um painel fechado e fechar um aberto; com Ctrl, Alt, Shift ou Windows MUST NOT mudar nada.
- Enter SHALL abrir o chat, e Enter ou Esc SHALL fechá-lo; enquanto uma linha do chat é digitada, a tecla do inventário e o Espaço são letras e MUST NOT mudar o painel, e o Esc fecha só o chat. Alt+Enter (tela cheia) MUST NOT mudar o chat. Um chat sem Enter nem Esc por 20 s SHALL ser tido como fechado.
- Esc e Espaço, fora do chat, SHALL sempre fechar o painel e esconder os ícones.
- Um clique esquerdo no botão de fechar (X) do painel SHALL fechar o painel e esconder os ícones; um clique esquerdo fora do painel (mundo do jogo, baú, vendedor, outro painel) SHALL fazer o mesmo; um clique em outro lugar do painel (itens, slots, moldura, cabeçalho) MUST NOT fechá-lo. Um clique fora da área cliente do jogo ou sobre uma janela do exiled MUST NOT mudar nada.
- Uma troca de zona no log do jogo (entrar numa área, voltar à seleção de personagem) SHALL fechar o painel; as linhas antigas lidas na partida MUST NOT.
- O jogo sair do primeiro plano (alt-tab, clique em outra janela, minimizar) SHALL esconder os ícones na hora; a volta do jogo SHALL mostrá-los de novo se o painel estava aberto (o jogo o mantém aberto).
- O cursor fora da área do painel (cabeçalho, equipamento, grade e moldura) por 4 s SHALL esconder os ícones até ele voltar à área; o painel continua aberto, e a tecla o fecha.
- Um F2 que copiou um item do equipamento ou da grade do painel SHALL ter o painel como aberto (o item estava sob o cursor nele), corrigindo uma abertura que o exiled não viu; ele MUST NOT fechá-lo. Trocar a tecla do inventário nas configurações SHALL recomeçar o painel como fechado (o que se sabia vinha da tecla antiga). Os ícones têm janela própria: o selo do F2 (salvo o ícone do próprio item dele, abaixo), um toast, o aviso do guia ativo, a pergunta "Qual personagem?" e o overlay MUST NOT escondê-los nem atrasá-los, e eles MUST NOT esconder nem atrasar nenhum desses; só a calibração usa a mesma janela. Um item SHALL ter uma pílula só: o item do selo do F2 na tela (o selo fica perto do cursor, sobre ele) MUST NOT ter também o seu ícone; o ícone dele SHALL voltar quando o selo some (tempo, clique, próximo F2), e o preço do equipamento capturado MUST NOT ocupar o slot dele nesse meio tempo. Os outros ícones continuam.

Outros painéis (mapa, social, opções) abrem com teclas que o exiled não conhece e MUST NOT ser adivinhados: um fechamento que o exiled não vê deixa os ícones só enquanto o cursor está sobre onde o painel estava, até o próximo clique fora do painel, Esc ou Espaço. Nada MUST ser enviado ao jogo e nada lido da tela.

Código: `crates/domain/src/inventory.rs` (`Panel`, `Signal`, `Change`, `ClickSpot`, `Grid::click_at`, `Grid::close_button_area`, `AWAY_FOR`, testes), `src-tauri/src/inventory.rs` (`on_key`, `on_click`, `on_log_events`, `watch_panel`, `reconcile`, `show`), `src-tauri/src/hud.rs` (`Surface::Icons`, `show_icons`), `src-tauri/src/inventory.rs` (`remember`, `apply`), `Signal::PressOnPanel`, `src-tauri/src/game_log.rs` (`pass_on`), `src/Hud.svelte`

#### Scenario: Abrir e fechar com a tecla

- **WHEN** o jogador aperta B (sua tecla do inventário) com três itens lembrados e depois aperta B de novo
- **THEN** os três ícones aparecem e depois somem

#### Scenario: Fechar com Esc

- **WHEN** o jogador abre o inventário com B e fecha com Esc
- **THEN** os ícones somem, e o próximo B os mostra de novo

#### Scenario: Fechar pelo X do painel

- **WHEN** o jogador abre o inventário com I e fecha clicando no X do painel (teste 24)
- **THEN** os ícones somem na hora, e o próximo I os mostra de novo

#### Scenario: Fechar com Espaço

- **WHEN** o jogador abre o inventário com I e aperta Espaço
- **THEN** os ícones somem, e o próximo I os mostra de novo

#### Scenario: Clique em itens do painel

- **WHEN** o inventário está aberto e o jogador clica em itens da grade e nos slots de equipamento
- **THEN** os ícones continuam

#### Scenario: Clique no mundo do jogo

- **WHEN** o inventário está aberto e o jogador clica no mundo do jogo, fora do painel
- **THEN** os ícones somem

#### Scenario: Clique no overlay do exiled

- **WHEN** o inventário está aberto e o jogador clica dentro do overlay do exiled aberto por um ícone
- **THEN** os ícones continuam

#### Scenario: Troca de zona

- **WHEN** o inventário está aberto e o jogador entra numa área nova (o log mostra a troca de zona)
- **THEN** os ícones somem, e o próximo I os mostra de novo

#### Scenario: Esc com o inventário fechado

- **WHEN** o jogador aperta Esc sem o inventário aberto
- **THEN** nada muda, e o próximo B mostra os ícones

#### Scenario: Digitar no chat com o inventário aberto

- **WHEN** o jogador abre o inventário com B, aperta Enter, digita "trade bob", aperta Enter e depois B
- **THEN** os "b" e o espaço digitados não mudam nada, e o último B fecha o inventário e esconde os ícones

#### Scenario: Esc no chat

- **WHEN** o inventário está aberto, o jogador abre o chat com Enter e o fecha com Esc
- **THEN** só o chat fecha: os ícones continuam, e o próximo B os esconde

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

#### Scenario: F2 num inventário que o exiled tinha como fechado

- **WHEN** o inventário está aberto no jogo, o exiled o tem como fechado (a tecla não foi vista) e o jogador aperta F2 sobre um item equipado
- **THEN** o painel passa a aberto e os ícones aparecem; o próximo B o fecha e os esconde

#### Scenario: Tecla trocada com o inventário aberto

- **WHEN** o jogador troca a tecla do inventário de I para B com o inventário aberto e depois aperta F2 sobre um item do painel e B
- **THEN** a troca deixa o painel como fechado, o F2 o abre de novo com os ícones e o B o fecha, sem inverter

#### Scenario: F2 com os ícones na tela

- **WHEN** o inventário está aberto com os ícones e o jogador aperta F2 sobre um item da grade
- **THEN** o selo aparece perto do cursor e os outros ícones continuam na tela; o da célula apertada volta quando o selo some

#### Scenario: F2 num item equipado com os ícones na tela

- **WHEN** o inventário está aberto com os ícones e o jogador aperta F2 sobre o elmo equipado
- **THEN** o selo aparece perto do cursor, sobre o elmo, e o slot do elmo fica sem ícone enquanto o selo está na tela; os outros ícones continuam, e quando o selo some o elmo volta a ter um ícone, um só

### Requirement: Pergunta de personagem no jogo

A pergunta "Qual personagem?" SHALL ser uma janela compacta própria do mini HUD (`hud-pick`, 13–14 px) no alto do jogo: personagens da liga (mais recente primeiro, até 6), "Outro / novo personagem" e ✕. MUST NOT ser focável; só com o jogo rodando e o overlay fechado (o overlay tem o próprio seletor: uma pergunta por vez). O selo, os ícones e um toast MUST NOT escondê-la, nem ela a eles. O aviso do guia espera a resposta (as marcas seriam de outro personagem). MUST listar só perfis do jogador.

Código: `src-tauri/src/hud.rs` (`pick`), `src-tauri/src/character_prompt.rs` (`pump`), `src/lib/PickPrompt.svelte`

#### Scenario: Pergunta sem roubar o foco

- **WHEN** a pergunta aparece e o jogador clica em Fenrir
- **THEN** Fenrir é escolhido, a janela some e o jogo continua em primeiro plano

#### Scenario: F2 com a pergunta aberta

- **WHEN** a pergunta está na tela e o jogador aperta F2
- **THEN** o selo do F2 aparece e a pergunta continua na tela

#### Scenario: Pergunta com o overlay aberto

- **WHEN** o overlay está aberto e o log pede a pergunta
- **THEN** a pergunta espera e aparece no jogo quando o overlay fecha; abrir o overlay com a pergunta na tela a esconde

#### Scenario: Dispensar

- **WHEN** o jogador clica em ✕ na pergunta
- **THEN** ela some e só volta depois do próximo login
