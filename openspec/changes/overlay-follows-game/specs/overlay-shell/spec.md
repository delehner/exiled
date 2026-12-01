## ADDED Requirements

### Requirement: Tray esperando o jogo

Enquanto o Path of Exile 2 não roda, o menu do tray SHALL começar com a linha desativada **Waiting for Path of Exile 2** e o tooltip SHALL ser `exiled - Waiting for Path of Exile 2`, no idioma do overlay; o resto do menu continua igual.

Código: `src-tauri/src/lib.rs` (`tray_menu`), `src-tauri/src/hotkeys.rs` (`TrayLabels::waiting`, `tooltip`), `src/App.svelte`

#### Scenario: Esperando o jogo

- **WHEN** o app roda e o Path of Exile 2 não está aberto
- **THEN** o menu do tray começa com **Waiting for Path of Exile 2** (desativada) e **Settings** continua abrindo as configurações

### Requirement: O overlay segue o jogo

O app SHALL procurar a janela do jogo a cada 2,5 s (teste do price check), sem input ao jogo. Ao achá-la, SHALL registrar os atalhos e mostrar o lançador (se ligado) sem tirar o foco do jogo. Após duas olhadas seguidas sem ela, SHALL desregistrar os atalhos e esconder overlay e lançador, ficando no tray. Cada mudança SHALL ir para o log.

Código: `crates/domain/src/lifecycle.rs` (`GameWatch`), `src-tauri/src/lifecycle.rs` (`start`, `started`, `exited`)

#### Scenario: Jogo abre

- **WHEN** o app está no tray e o jogador abre o Path of Exile 2
- **THEN** em até 2,5 s o lançador aparece sem tirar o foco do jogo, F2/F3/F4 funcionam e o log tem `Path of Exile 2 is running`

#### Scenario: Jogo fecha

- **WHEN** o jogador fecha o Path of Exile 2 com o overlay aberto
- **THEN** em até 5 s o overlay e o lançador somem, o app fica no tray e o log tem `Path of Exile 2 closed`

#### Scenario: Troca de tela cheia

- **WHEN** a janela do jogo some numa única olhada e volta na seguinte
- **THEN** o overlay e os atalhos ficam como estavam

### Requirement: Nenhuma janela sozinha sem o jogo

Enquanto o jogo não roda, nenhuma janela do exiled MUST aparecer sozinha: ligar `launcher_enabled` nesse tempo não mostra o lançador, e só o tray mostra o overlay. Fora do Windows o app SHALL agir como se o jogo estivesse aberto.

Código: `src-tauri/src/lifecycle.rs` (`apply_launcher`, `game_running`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: Abrir pelo menu Iniciar sem o jogo

- **WHEN** o jogador abre o exiled pelo menu Iniciar com o jogo fechado
- **THEN** só o ícone do tray aparece, com **Waiting for Path of Exile 2**

### Requirement: Iniciar com o Windows

Com `start_with_windows` (padrão true) ligado, o app SHALL manter o valor `exiled` da chave `Run` do usuário com `"<exe>" --background`, reescrito se apontar para outro exe; desligado, SHALL removê-lo. Só builds de release no Windows MUST tocar a chave. Iniciado assim, fica só no tray e o atualizador verifica como sempre.

Código: `crates/domain/src/lifecycle.rs` (`autostart_plan`), `src-tauri/src/lifecycle.rs` (`apply_autostart`), `src-tauri/src/settings.rs`

#### Scenario: Instalação nova

- **WHEN** o app de release inicia pela primeira vez no Windows
- **THEN** a chave `Run` ganha `exiled` = `"<exe>" --background` e o log tem `start with Windows: on`

#### Scenario: Desligar

- **WHEN** o jogador desmarca **Start with Windows**
- **THEN** o valor `exiled` sai da chave `Run` e `settings.json` guarda `start_with_windows: false` para os próximos inícios

### Requirement: Caixa Iniciar com o Windows

O painel de configurações SHALL ter a caixa **Start with Windows**, com uma nota dizendo que o app fica no tray e que o overlay, o lançador e os atalhos só aparecem com o jogo aberto, nos 7 idiomas.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`, `src/lib/i18n/locales/*.ts`

#### Scenario: Painel em português

- **WHEN** o overlay está em pt-BR e o jogador abre as configurações
- **THEN** a caixa se chama **Iniciar com o Windows** e vem marcada numa instalação nova

### Requirement: Uma instância por sessão

Só um exiled SHALL rodar por sessão do Windows. Um segundo início MUST sair sem abrir janela nem registrar atalhos, depois de esperar até 3 s o primeiro fechar (a troca depois de uma atualização). Builds de desenvolvimento SHALL usar outro nome, para rodar ao lado do app instalado.

Código: `src-tauri/src/lifecycle.rs` (`claim_single_instance`), `src-tauri/src/lib.rs` (`run`)

#### Scenario: Menu Iniciar com o app já rodando

- **WHEN** o app iniciou com o Windows e o jogador o abre pelo menu Iniciar
- **THEN** o segundo processo sai e continua havendo um único ícone no tray
