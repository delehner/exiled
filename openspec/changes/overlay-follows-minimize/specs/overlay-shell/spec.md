## ADDED Requirements

### Requirement: As janelas seguem o minimizar do jogo

Com o Path of Exile 2 minimizado, o app SHALL esconder o overlay, o lançador e o mini HUD que estavam na tela, guardando o estado. Ao restaurar, SHALL mostrar só os que estavam na tela, sem ativar nem focar; o lançador segue a configuração e o HUD volta só se a vista ainda vale. Minimizado, nenhuma janela do exiled MUST aparecer sozinha.

Código: `domain::lifecycle::MinimizeWatch`, `src-tauri/src/lifecycle.rs` (`sync_minimized`), `src-tauri/src/hud.rs` (`suspend`, `resume`)

#### Scenario: Minimizar com o overlay aberto

- **WHEN** o overlay e o lançador estão na tela e o jogador minimiza o Path of Exile 2
- **THEN** os dois somem e o log tem `Path of Exile 2 minimized`

#### Scenario: Restaurar volta como estava

- **WHEN** o overlay estava escondido e o lançador e uma pílula do guia estavam na tela ao minimizar, e o jogador restaura o jogo
- **THEN** voltam o lançador e a pílula, o overlay continua escondido e o foco fica com o jogo

#### Scenario: Alt-tab sem minimizar

- **WHEN** o jogador troca de janela com alt-tab sem minimizar o jogo
- **THEN** as janelas do exiled ficam como estavam

#### Scenario: Fechar o jogo minimizado

- **WHEN** o jogador fecha o jogo pela barra de tarefas com ele minimizado
- **THEN** nenhuma janela do exiled volta a aparecer na área de trabalho

#### Scenario: Overlay fechado com o jogo minimizado

- **WHEN** o jogador fecha o overlay (pelo botão de fechar) com o jogo minimizado e depois restaura o jogo
- **THEN** o overlay continua fechado

#### Scenario: Badge que expirou

- **WHEN** o badge do F2 estava na tela ao minimizar e o jogo fica minimizado mais que o tempo do badge
- **THEN** ao restaurar o badge não volta; um toast nunca volta

### Requirement: Minimizar visto sem tocar no jogo

O minimizar e o restaurar SHALL ser vistos por um hook passivo de eventos de janela (`EVENT_SYSTEM_MINIMIZESTART`/`MINIMIZEEND`, fora de contexto, só no processo e na janela do jogo) e, de reserva, pela olhada de 2,5 s do ciclo de vida (`IsIconic`). A janela do jogo MUST NOT receber input nem ser alterada, e nada é injetado no processo do jogo.

Código: `src-tauri/src/lifecycle.rs` (`win::hook_minimize`, `win::game_window_minimized`, `watch`)

#### Scenario: Hook indisponível

- **WHEN** o Windows recusa o hook de eventos
- **THEN** o log tem `could not watch the game's minimize` e as janelas ainda se escondem em até 2,5 s depois de minimizar
