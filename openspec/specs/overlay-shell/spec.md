# overlay-shell Specification

## Purpose

Casca do overlay no Tauri 2: a janela sempre no topo, o ícone no tray e seu menu, mostrar/esconder, click-through, as configurações em `settings.json` e o painel de configurações, o aviso de não afiliação e a UI em Svelte 5 (sem SvelteKit).

## Requirements

### Requirement: Janela do overlay

O app SHALL ter uma única janela `overlay` de 380×560, sem decoração, transparente, sempre no topo, fora da barra de tarefas, sem redimensionar, oculta e sem foco ao iniciar. Ao ser mostrada, SHALL ficar perto da borda direita do monitor atual (24 px da borda, a um terço da altura). Esc ou × MUST escondê-la.

Código: `src-tauri/tauri.conf.json` (`app.windows`), `src-tauri/src/lib.rs` (`show_near_right_edge`, `hide_overlay`), `src/App.svelte` (`onKey`)

#### Scenario: Esc esconde

- **WHEN** o overlay está visível com foco e o jogador pressiona Esc
- **THEN** a janela fica oculta

### Requirement: Mostrar sem tirar o foco do jogo

O atalho de mostrar/esconder SHALL alternar a visibilidade do overlay; ao mostrar pelo atalho ou por um price check, o overlay MUST NOT tomar o foco do jogo. Só o tray SHALL mostrar o overlay com foco, porque o jogador está fora do jogo.

Código: `src-tauri/src/lib.rs` (`on_toggle_overlay`, `price_check`, `show_from_tray`)

#### Scenario: Atalho de mostrar com o jogo em primeiro plano

- **WHEN** o jogo está em primeiro plano e o jogador pressiona F3
- **THEN** o overlay aparece e o jogo continua com o foco

### Requirement: Click-through

O atalho de click-through SHALL alternar se a janela ignora o mouse (começa desligado), avisar a UI pelo evento `click-through` e a UI SHALL mostrar o selo `click-through` enquanto ligado. Mostrar o overlay pelo tray MUST desligar o click-through para o painel ficar clicável.

Código: `src-tauri/src/lib.rs` (`on_toggle_click_through`, `show_from_tray`), `src/App.svelte`

#### Scenario: Ligar e abrir pelo tray

- **WHEN** o jogador liga o click-through com F4 e depois escolhe **Show overlay** no tray
- **THEN** o click-through é desligado, o evento `click-through` traz `false` e o selo some

### Requirement: Ícone e menu do tray

O app SHALL criar um ícone no tray cujo clique esquerdo mostra o overlay e cujo menu tem, nesta ordem: **Show overlay**, **Settings** (mostra o overlay e abre as configurações), **Check for updates**, **Open log folder**, os atalhos indisponíveis (desativados) e **Quit**. Sem tray, o app MUST continuar funcionando pelos atalhos.

Código: `src-tauri/src/lib.rs` (`build_tray`, `tray_menu`, `on_tray_menu`, `refresh_tray`)

#### Scenario: Settings pelo tray

- **WHEN** o jogador escolhe **Settings** no menu do tray
- **THEN** o overlay aparece com foco e a UI recebe o evento `open-settings` e abre o painel

#### Scenario: Falha ao criar o tray

- **WHEN** a criação do ícone do tray falha
- **THEN** o erro vai para o log como aviso e o app segue rodando

### Requirement: Configurações em settings.json

As configurações SHALL ficar em `settings.json` no diretório de configuração do app, com os campos `trade_enabled` (false), `trade_range_pct` (10, limitado a 1..=50), `log_enabled` (false), `log_path` (null = automático), `league` (null = atual do poe2scout), `copy_item` (true), `copy_item_notice_seen` (false), `hotkeys` e `hotkey_defaults_version` (2).

Código: `src-tauri/src/settings.rs` (`Settings`, `Default`, teste `serialized_shape_and_defaults`)

#### Scenario: Arquivo parcial

- **WHEN** o arquivo tem só `{"trade_enabled":true}`
- **THEN** os demais campos recebem os padrões, por exemplo `trade_range_pct` 10

### Requirement: Carregar e salvar com segurança

Arquivo ausente, ilegível ou inválido SHALL resultar nos padrões (com aviso no log, exceto ausente). Salvar MUST ser atômico (arquivo temporário e rename) e serializado, e SHALL normalizar: faixa limitada, caminho do log e liga em branco = automático, atalhos verificados e canônicos. Depois de dispensado, o aviso de cópia MUST continuar dispensado.

Código: `src-tauri/src/settings.rs` (`load`, `save`, `validated`, `validated_from_ui`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: JSON inválido

- **WHEN** `settings.json` não é JSON válido
- **THEN** o app usa os padrões e registra `settings file is invalid, using defaults`

#### Scenario: Faixa fora do limite

- **WHEN** a UI salva `trade_range_pct` 80
- **THEN** o valor salvo é 50

### Requirement: Aplicar mudanças ao salvar

Ao salvar, o app SHALL aplicar só o que mudou: liga no pricer, reinício do leitor do log quando `log_enabled` ou `log_path` mudam, novo registro dos atalhos quando mudam, e o aquecimento da lista de stats do trade quando o trade é ligado. Com duas gravações rápidas, a última MUST prevalecer.

Código: `src-tauri/src/lib.rs` (`set_settings`, `warm_up_trade`), `src-tauri/src/league.rs`, `src-tauri/src/game_log.rs`

#### Scenario: Ligar o trade

- **WHEN** o jogador liga "Price rares with the trade site"
- **THEN** a lista de stats do trade é baixada em segundo plano, sem nenhuma busca de item

### Requirement: Painel de configurações

O painel SHALL oferecer: preço de raros pelo trade (com nota de API não oficial), faixa ±%, liga (sugestões do poe2scout, campo livre), ler o log do jogo (com nota do que é lido), caminho do `Client.txt`, os atalhos e "Copy the item for me" (com nota do Ctrl+C único). Uma falha ao salvar MUST restaurar os valores anteriores e mostrar o erro.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/HotkeyField.svelte`, `src/lib/types.ts`

#### Scenario: Salvamento recusado

- **WHEN** o backend recusa a gravação
- **THEN** o painel volta aos valores anteriores e mostra `Could not save settings: <motivo>`

### Requirement: Aviso único do Copy the item for me

Com `copy_item` ligado e `copy_item_notice_seen` falso, o overlay SHALL mostrar uma vez o aviso de que o atalho de price check pressiona Ctrl+C uma vez no jogo, até o jogador dispensá-lo; ao dispensar, `copy_item_notice_seen` MUST ser salvo como verdadeiro.

Código: `src/App.svelte` (`dismissCopyNotice`), `src-tauri/src/settings.rs` (`copy_item_notice_seen`)

#### Scenario: Primeira abertura depois da atualização

- **WHEN** um arquivo antigo sem `copy_item_notice_seen` é carregado e o overlay aparece
- **THEN** o aviso é mostrado até o jogador clicar em ×

### Requirement: Aviso de não afiliação

A UI do overlay MUST mostrar sempre o rodapé "Not affiliated with or endorsed by Grinding Gear Games." e o README MUST manter o aviso de não afiliação.

Código: `src/App.svelte` (`<footer>`), `README.md`

#### Scenario: Qualquer visão

- **WHEN** o overlay mostra qualquer visão (price check, build ou configurações)
- **THEN** o rodapé de não afiliação está visível

### Requirement: Rotas da UI

A UI SHALL ser Svelte 5 sem SvelteKit. As rotas entre features SHALL ser definidas em `src/lib/nav.svelte.ts` (`price`, `build`, `guide`, `upgrades`, `craft`, `agent`, `settings`), e navegar MUST NOT disparar ação de servidor. Hoje o `App.svelte` ainda não lê `nav`: alterna price check, Build e configurações por flags.

Código: `src/lib/nav.svelte.ts`, `src/App.svelte`

#### Scenario: Novo price check com a visão Build aberta

- **WHEN** a visão Build está aberta e chega um evento `check`
- **THEN** a visão Build fecha e o resultado do price check aparece
