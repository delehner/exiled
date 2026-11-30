## MODIFIED Requirements

### Requirement: Janela do overlay

O app SHALL ter uma janela `overlay` de 480×720 lógicos, sem decoração, transparente, sempre no topo, fora da barra de tarefas, redimensionável (mínimo 360×420, pelas bordas ou pela alça do canto inferior direito), oculta e sem foco ao iniciar. Esc ou × MUST escondê-la.

Código: `src-tauri/tauri.conf.json` (`app.windows`), `src-tauri/src/overlay.rs` (`hide`), `src-tauri/src/lib.rs` (`hide_overlay`), `src/App.svelte` (`onKey`, `startResize`)

#### Scenario: Esc esconde

- **WHEN** o overlay está visível com foco e o jogador pressiona Esc
- **THEN** a janela fica oculta

#### Scenario: Redimensionar

- **WHEN** o jogador arrasta a alça do canto inferior direito
- **THEN** a janela muda de tamanho, nunca abaixo de 360×420

### Requirement: Configurações em settings.json

As configurações SHALL ficar em `settings.json` no diretório de configuração do app: `trade_enabled` (false), `trade_range_pct` (10, 1..=50), `log_enabled` (false), `log_path`, `league` (null), `copy_item` (true), `copy_item_notice_seen` (false), `hotkeys`, `hotkey_defaults_version` (2), `ui_scale_pct` (100, 90..=150), `window` (null), `launcher_enabled` (true) e `launcher_position` (null = lugar padrão).

Código: `src-tauri/src/settings.rs` (`Settings`, `WindowGeometry`, `Default`)

#### Scenario: Arquivo parcial

- **WHEN** o arquivo tem só `{"trade_enabled":true}`
- **THEN** os demais campos recebem os padrões, por exemplo `trade_range_pct` 10, `ui_scale_pct` 100 e `launcher_enabled` true

#### Scenario: Escala fora do limite

- **WHEN** o arquivo tem `ui_scale_pct` 400
- **THEN** o valor usado é 150

## ADDED Requirements

### Requirement: Lugar padrão do overlay

Sem lugar salvo, ao ser mostrado pela primeira vez o overlay SHALL abrir ao lado direito do lançador, alinhado ao topo dele, encolhido para no máximo 90% da altura e metade da largura do monitor e mantido dentro dele. Depois disso SHALL ficar onde o jogador o deixou, sem tirar o foco do jogo.

Código: `src-tauri/src/overlay.rs` (`show`, `default_overlay_place`)

#### Scenario: Primeira abertura em 1080p

- **WHEN** não há lugar salvo, o lançador está no lugar padrão de um monitor 1920×1080 com escala 100% e o overlay é mostrado
- **THEN** o overlay abre com 480×720 em x 68, y 270, ao lado do lançador

#### Scenario: Tela pequena

- **WHEN** não há lugar salvo e o monitor tem 800×600
- **THEN** o overlay abre com 400×540, inteiro dentro do monitor

### Requirement: Cabeçalho do overlay

O cabeçalho do overlay SHALL mostrar o ícone do app, o nome `exiled` em destaque e o atalho de mostrar/esconder, separado do resto por uma linha, e SHALL servir para arrastar a janela.

Código: `src/App.svelte` (`<header>`), `src/lib/appIcon.ts`

#### Scenario: Atalho no cabeçalho

- **WHEN** o atalho de mostrar/esconder é F3
- **THEN** o cabeçalho mostra `F3 show/hide`

### Requirement: Opções de janela no painel

O painel de configurações SHALL oferecer a escala da UI (90, 100, 110, 125, 135 e 150%) e "Show the launcher button", com nota de que clicar no lançador não envia nada ao jogo.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/types.ts` (`UI_SCALES`)

#### Scenario: Escolher a escala

- **WHEN** o jogador escolhe 125% na escala da UI
- **THEN** o valor é salvo em `ui_scale_pct`

### Requirement: Lugar das janelas salvo

Depois que o jogador move ou redimensiona o overlay ou move o lançador, com a janela visível e não minimizada, o app SHALL salvar o lugar (posição e tamanho em pixels físicos) em `settings.json` 600 ms depois do último movimento, sob a mesma trava do salvamento das configurações. Um salvamento do painel MUST NOT alterar `window` nem `launcher_position`.

Código: `src-tauri/src/overlay.rs` (`track`, `save_place`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: Reiniciar depois de mover

- **WHEN** o jogador arrasta o overlay para outro lugar, aumenta a janela e reinicia o app
- **THEN** o overlay aparece no mesmo lugar e com o mesmo tamanho

### Requirement: Lugar salvo só se couber

Ao iniciar, o lugar salvo de cada janela SHALL ser usado só se o meio da faixa de 32 px do topo dela estiver num monitor; senão vale o lugar padrão. O app SHALL mover a janela antes de dar o tamanho, para um monitor com outra escala não mudar o tamanho salvo.

Código: `src-tauri/src/overlay.rs` (`restore`, `fits_on`, `apply_launcher`)

#### Scenario: Monitor com outra escala

- **WHEN** o overlay foi salvo com 720×1080 num monitor a 150% e o app reinicia três vezes com a janela começando num monitor a 100%
- **THEN** o overlay abre com 720×1080 todas as vezes

#### Scenario: Monitor desligado

- **WHEN** o lugar salvo fica num monitor que não está mais conectado
- **THEN** o app usa o lugar padrão

### Requirement: Escala da UI

O app SHALL aplicar `ui_scale_pct` como zoom do webview do overlay a cada carregamento da página e logo depois de um salvamento que a mude, sem mudar o tamanho da janela.

Código: `src-tauri/src/overlay.rs` (`apply_scale`), `src-tauri/src/lib.rs` (`on_page_load`, `set_settings`)

#### Scenario: Texto maior em 4K

- **WHEN** o jogador escolhe 150% no painel
- **THEN** o texto e os controles do overlay ficam 1,5 vez maiores na hora, e continuam assim depois de reiniciar

### Requirement: Lançador

Com `launcher_enabled`, o app SHALL mostrar a janela `launcher` (44×44, sem decoração, transparente, sempre no topo, fora da barra de tarefas, que nunca recebe foco: `focusable: false`, `WS_EX_NOACTIVATE` no Windows) com o ícone do app, no lugar salvo ou, sem ele, na borda esquerda do monitor principal, a um quarto da altura. Desligar `launcher_enabled` SHALL escondê-la na hora.

Código: `src-tauri/src/overlay.rs` (`apply_launcher`, `default_launcher_place`), `src/Launcher.svelte`, `src/main.ts`

#### Scenario: Lugar padrão

- **WHEN** não há lugar salvo e o monitor principal tem 1920×1080 com escala 100%
- **THEN** o lançador aparece em x 16, y 270

#### Scenario: Desligar no painel

- **WHEN** o jogador desmarca "Show the launcher button"
- **THEN** o lançador some e continua oculto depois de reiniciar

### Requirement: Clique no lançador

Um clique no lançador SHALL mostrar ou esconder o overlay como o atalho de mostrar/esconder, sem mudar o click-through; arrastar mais de 4 px SHALL mover o lançador. O lançador SHALL ficar realçado enquanto o overlay está visível (evento `overlay-visible`). Clicar nele MUST NOT enviar nada ao jogo nem ler o clipboard.

Código: `src/Launcher.svelte`, `src-tauri/src/lib.rs` (`toggle_overlay`), `src-tauri/src/overlay.rs` (`show`, `hide`)

#### Scenario: Clique abre o overlay

- **WHEN** o overlay está oculto e o jogador clica no lançador
- **THEN** o overlay aparece e o lançador fica realçado

### Requirement: Lançador sem foco e com permissões mínimas

Clicar ou arrastar o lançador MUST NOT tirar o foco do jogo, para o próximo price check ainda ver o jogo em primeiro plano. A janela `launcher` SHALL ter uma capability própria, só com eventos e arrastar.

Código: `src-tauri/tauri.conf.json` (`focusable: false`), `src-tauri/capabilities/launcher.json`

#### Scenario: Price check depois do clique

- **WHEN** o jogador clica no lançador com o jogo em primeiro plano e depois aperta o atalho de price check sobre um item
- **THEN** o jogo continua em primeiro plano e o app copia o item com Ctrl+C

### Requirement: Lançador avisa do resultado

O lançador SHALL pulsar três vezes quando chega um resultado de price check (`priced`, `no_price` ou `not_an_item`); com movimento reduzido, SHALL mostrar um realce fixo no lugar do pulso.

Código: `src/Launcher.svelte`

#### Scenario: Resultado chega

- **WHEN** o jogador aperta o atalho de price check e chega o preço
- **THEN** o lançador pulsa
