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

### Requirement: Ícones em janela própria, uma pílula por item

Os ícones têm janela própria: o selo do F2 (salvo o ícone do próprio item), um toast, o aviso do guia ativo, a pergunta "Qual personagem?" e o overlay MUST NOT escondê-los nem atrasá-los, nem eles a esses; a calibração usa a mesma janela. Um item SHALL ter uma pílula só: o item do selo do F2 na tela MUST NOT ter também seu ícone, que SHALL voltar quando o selo some; o preço do equipamento capturado MUST NOT ocupar o slot nesse meio tempo.

Código: `src-tauri/src/hud.rs` (`show_icons`)

#### Scenario: F2 com os ícones na tela

- **WHEN** o inventário está aberto com os ícones e o jogador aperta F2 sobre um item da grade
- **THEN** o selo aparece perto do cursor e os outros ícones continuam na tela; o da célula apertada volta quando o selo some

#### Scenario: F2 num item equipado com os ícones na tela

- **WHEN** o inventário está aberto com os ícones e o jogador aperta F2 sobre o elmo equipado
- **THEN** o selo aparece perto do cursor, sobre o elmo, e o slot do elmo fica sem ícone enquanto o selo está na tela; os outros ícones continuam, e quando o selo some o elmo volta a ter um ícone, um só

## MODIFIED Requirements

### Requirement: Janela do mini HUD

O app SHALL ter uma janela do mini HUD por vista: `hud` (selo do F2), `hud-toast` (toasts), `hud-icons` (ícones e calibração), `hud-guide` (guia) e `hud-pick` ("Qual personagem?"). Cada uma SHALL ser transparente, no topo, não focável, oculta ao iniciar e desenhar só as suas vistas; MUST NOT tirar o foco do jogo e SHALL aparecer só com o jogo rodando. A capability MUST ter só `core:event:default` e os comandos do HUD.

Código: `src-tauri/src/hud.rs` (`Surface`), `src-tauri/tauri.conf.json`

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

Os ícones SHALL seguir o painel que o exiled acredita estar aberto (`Panel`), com o jogo em primeiro plano. Com ele aberto, o mini HUD SHALL mostrar cada célula e slot lembrados da liga e personagem (seta e preço, ou um ponto). A tecla sozinha SHALL abrir um painel fechado e fechar um aberto; com Ctrl, Alt, Shift ou Windows MUST NOT mudar nada.

Código: `crates/domain/src/inventory.rs` (`Panel`), `src-tauri/src/inventory.rs`, `src/Hud.svelte`

#### Scenario: Abrir e fechar

- **WHEN** o jogador aperta B (sua tecla do inventário) com três itens lembrados e depois aperta B de novo
- **THEN** os três ícones aparecem e depois somem

#### Scenario: Célula sem seta nem preço

- **WHEN** o item lembrado não tem preço (busca falhou ou desligada) nem seta (sem build)
- **THEN** a célula mostra um ponto neutro, para o jogador ver que o item foi lembrado

#### Scenario: Esquiva com Espaço

- **WHEN** o jogador aperta Espaço (a esquiva) com o inventário aberto e fora do chat
- **THEN** o jogo fecha todos os painéis, o exiled considera o inventário fechado e os ícones somem (ADR 0015)

#### Scenario: Estado fora de passo

- **WHEN** o jogador fechou o inventário de um jeito que o exiled não vê (a tecla de outro painel) com os ícones visíveis
- **THEN** os ícones só aparecem enquanto o cursor está sobre onde o painel estava, até o próximo clique ou tecla de fechar; Esc volta o estado para fechado

#### Scenario: Abrir e fechar com a tecla

- **WHEN** o jogador aperta B (sua tecla do inventário) com três itens lembrados e depois aperta B de novo
- **THEN** os três ícones aparecem e depois somem

### Requirement: O F2 e o painel

Um F2 que copiou um item do equipamento ou da grade do painel SHALL ter o painel como aberto (o item estava sob o cursor nele), corrigindo uma abertura que o exiled não viu; ele MUST NOT fechá-lo. Trocar a tecla do inventário nas configurações SHALL recomeçar o painel como fechado (o que se sabia vinha da tecla antiga).

Código: `src-tauri/src/inventory.rs` (`remember`, `apply`), `Signal::PressOnPanel`

#### Scenario: F2 com o inventário aberto

- **WHEN** o jogador aperta F2 sobre um item com o inventário aberto
- **THEN** o painel continua aberto e os ícones continuam seguindo o painel

#### Scenario: F2 num inventário que o exiled tinha como fechado

- **WHEN** o inventário está aberto no jogo, o exiled o tem como fechado (a tecla não foi vista) e o jogador aperta F2 sobre um item equipado
- **THEN** o painel passa a aberto e os ícones aparecem; o próximo B o fecha e os esconde

#### Scenario: Tecla trocada com o inventário aberto

- **WHEN** o jogador troca a tecla do inventário de I para B com o inventário aberto e depois aperta F2 sobre um item do painel e B
- **THEN** a troca deixa o painel como fechado, o F2 o abre de novo com os ícones e o B o fecha, sem inverter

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
