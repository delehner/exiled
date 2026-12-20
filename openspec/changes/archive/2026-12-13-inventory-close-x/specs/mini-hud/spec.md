## MODIFIED Requirements

### Requirement: Tecla do inventário observada passivamente

A tecla do inventário (padrão `I`), Esc e Enter SHALL ser observados por um hook de baixo nível que MUST sempre passá-los adiante (`CallNextHookEx`), nunca registrados como atalho. O hook SHALL repassar só essas três teclas e, só enquanto o painel é tido como aberto, o Espaço ("fechar todos os painéis"), só o primeiro key-down, nunca teclas injetadas, junto com se Ctrl, Alt, Shift ou Windows estava pressionado, e existir só com o jogo rodando e a opção ligada (ADRs 0012, 0014 e 0015). Só enquanto o painel é tido como aberto com o jogo em primeiro plano, um hook de mouse de baixo nível (`WH_MOUSE_LL`) SHALL observar os cliques esquerdos: MUST sempre passá-los adiante (`CallNextHookEx`), nunca engolir evento, e repassar só a posição de um clique esquerdo real (não injetado); movimento, outros botões e roda MUST NOT sair dele. Nenhuma entrada MUST ser enviada ao jogo.

Código: `src-tauri/src/inventory.rs` (`hook`, `mouse_hook`, `watch_clicks`, `apply`, `KeyDown`), `crates/hotkey/src/watch.rs` (`watched_key`, `VK_SPACE`)

#### Scenario: Corrida entre o fim do jogo e um salvamento

- **WHEN** o jogo fecha enquanto o jogador desliga "Ícones no inventário"
- **THEN** o hook fica desligado: início, fim do jogo e salvamento recalculam o estado em série (`hotkey::watch::watched_key`)

#### Scenario: O jogo recebe a tecla

- **WHEN** o jogador aperta I, Esc, Enter ou Espaço com o hook ativo
- **THEN** o jogo recebe a tecla normalmente (abre o inventário, fecha os painéis, abre o chat)

#### Scenario: O jogo recebe o clique

- **WHEN** o jogador clica num item do inventário ou no X do painel com o hook de mouse ativo
- **THEN** o jogo recebe o clique normalmente (pega o item, fecha o painel)

#### Scenario: Hook de mouse só com o painel aberto

- **WHEN** o painel é tido como fechado, ou o jogo não está em primeiro plano
- **THEN** não há hook de mouse instalado e o Espaço não sai do hook de teclado

### Requirement: Ícones ao abrir o inventário

Os ícones SHALL seguir o painel que o exiled acredita estar aberto (`domain::inventory::Panel`), com o jogo em primeiro plano. Com ele aberto, o mini HUD SHALL mostrar cada célula e slot lembrados da liga e personagem (seta e preço quando os tem, senão um ponto) e os slots equipados com preço do equipamento capturado. As regras, em ordem:

- A tecla do inventário apertada sozinha SHALL abrir um painel fechado e fechar um aberto; com Ctrl, Alt, Shift ou Windows MUST NOT mudar nada.
- Enter SHALL abrir o chat, e Enter ou Esc SHALL fechá-lo; enquanto uma linha do chat é digitada, a tecla do inventário e o Espaço são letras e MUST NOT mudar o painel, e o Esc fecha só o chat. Alt+Enter (tela cheia) MUST NOT mudar o chat. Um chat sem Enter nem Esc por 20 s SHALL ser tido como fechado.
- Esc e Espaço, fora do chat, SHALL sempre fechar o painel e esconder os ícones.
- Um clique esquerdo no botão de fechar (X) do painel SHALL fechar o painel e esconder os ícones; um clique esquerdo fora do painel (mundo do jogo, baú, vendedor, outro painel) SHALL fazer o mesmo; um clique em outro lugar do painel (itens, slots, moldura, cabeçalho) MUST NOT fechá-lo. Um clique fora da área cliente do jogo ou sobre uma janela do exiled MUST NOT mudar nada.
- Uma troca de zona no log do jogo (entrar numa área, voltar à seleção de personagem) SHALL fechar o painel; as linhas antigas lidas na partida MUST NOT.
- O jogo sair do primeiro plano (alt-tab, clique em outra janela, minimizar) SHALL esconder os ícones na hora; a volta do jogo SHALL mostrá-los de novo se o painel estava aberto (o jogo o mantém aberto).
- O cursor fora da área do painel (cabeçalho, equipamento, grade e moldura) por 4 s SHALL esconder os ícones até ele voltar à área; o painel continua aberto, e a tecla o fecha.
- O F2 MUST NOT mudar o estado. O selo do F2 cobre os ícones enquanto aparece; eles voltam quando ele some, com o painel aberto. Um aviso do guia ativo espera atrás dos ícones.

Outros painéis (mapa, social, opções) abrem com teclas que o exiled não conhece e MUST NOT ser adivinhados: um fechamento que o exiled não vê deixa os ícones só enquanto o cursor está sobre onde o painel estava, até o próximo clique fora do painel, Esc ou Espaço. Nada MUST ser enviado ao jogo e nada lido da tela.

Código: `crates/domain/src/inventory.rs` (`Panel`, `Signal`, `Change`, `ClickSpot`, `Grid::click_at`, `Grid::close_button_area`, `AWAY_FOR`, testes), `src-tauri/src/inventory.rs` (`on_key`, `on_click`, `on_log_events`, `watch_panel`, `reconcile`, `show`), `src-tauri/src/game_log.rs` (`pass_on`), `src/Hud.svelte`

#### Scenario: Abrir e fechar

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

#### Scenario: Estado fora de passo

- **WHEN** o jogador fechou o inventário de um jeito que o exiled não vê (a tecla de outro painel) com os ícones visíveis
- **THEN** os ícones só aparecem enquanto o cursor está sobre onde o painel estava, até o próximo clique ou tecla de fechar; Esc volta o estado para fechado

#### Scenario: Esquiva com Espaço

- **WHEN** o jogador aperta Espaço (a esquiva) com o inventário aberto e fora do chat
- **THEN** o jogo fecha todos os painéis, o exiled considera o inventário fechado e os ícones somem (ADR 0015)

## ADDED Requirements

### Requirement: Botão de fechar e área do painel por geometria

O X do painel SHALL ter geometria fixa em relação à grade (fim à direita do cabeçalho), movida pela calibração; a área do painel SHALL incluir o cabeçalho. Um clique SHALL ser classificado só por geometria: X, painel ou fora (fora da área cliente, nada).

Código: `crates/domain/src/inventory.rs` (`Grid::click_at`, testes)

#### Scenario: X em 1080p e 1440p

- **WHEN** o jogador clica no X no canto superior direito do painel num jogo em 1920×1080 ou 2560×1440
- **THEN** o clique é do botão de fechar

#### Scenario: Itens nunca são o X

- **WHEN** o jogador clica no centro de qualquer célula da grade ou slot de equipamento
- **THEN** o clique é do painel, nunca do X

#### Scenario: Calibração

- **WHEN** o jogador calibrou a grade para o seu tamanho de tela
- **THEN** o botão de fechar acompanha a grade calibrada
