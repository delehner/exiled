## MODIFIED Requirements

### Requirement: Instalado primeiro

O logger SHALL ser instalado como primeira ação do `setup`, antes de configurações, atalhos e tray, e SHALL registrar uma linha inicial com a versão do app, o sistema, o nível e o build (`run <número> <commit>` no CI, `git describe` numa máquina de desenvolvimento). Sem diretório ou arquivo de log, o app MUST continuar rodando, com o motivo só no stderr.

Código: `src-tauri/src/lib.rs` (`setup`), `src-tauri/src/logging.rs` (`init`), `src-tauri/build.rs` (`build_id`)

#### Scenario: Início normal

- **WHEN** o app inicia
- **THEN** a primeira linha do log é `exiled <versão> on <sistema> started, log level INFO, build <build>`

## ADDED Requirements

### Requirement: Linha periódica de recursos

Com o jogo rodando, o app SHALL escrever no `exiled.log`, a cada 10 s, uma linha `diag:` com os recursos do processo, dos WebView2 filhos e do sistema e o tempo de resposta da thread principal. A linha MUST conter só contagens e tamanhos e MUST ficar só no arquivo local (nada vai para a telemetria).

Código: `crates/sysmon/src/lib.rs` (`line`), `crates/sysmon/src/win.rs`, `src-tauri/src/diagnostics.rs`

#### Scenario: Linha completa

- **WHEN** o jogo roda há mais de 10 s
- **THEN** o log traz `diag: main_ms=<n> handles threads private_mb gdi user tcp_established tcp_other webview_procs webview_threads webview_mb commit_free_mb windows_visible`, cada um como `nome=<n>`, sem nome, caminho ou título

### Requirement: Amostrador sem depender da thread principal

O amostrador SHALL ter thread própria e MUST NOT esperar a thread principal além de 3 s: sem resposta, a linha diz `main=STUCK <segundos>s`, e não se empilha um segundo ping enquanto o primeiro está aberto.

Código: `crates/sysmon/src/lib.rs` (`Ping`, `main_label`, `STUCK_AFTER`), `src-tauri/src/diagnostics.rs`

#### Scenario: Thread principal parada

- **WHEN** a thread principal não responde ao ping por 13 s
- **THEN** a linha traz `main=STUCK 13s` e nenhum segundo ping é aberto

### Requirement: Linha de recursos em disco ao ser escrita

A linha `diag:` SHALL ser sincronizada com o disco antes de o registro retornar (`DURABLE_TARGET`), porque o PC pode ser desligado logo em seguida; a sincronia SHALL rodar fora do lock do arquivo, na thread que a pediu, de modo que um disco lento nunca atrase outra thread que registra. Os demais registros seguem sem sincronia.

Código: `crates/file_log/src/lib.rs` (`DURABLE_TARGET`, `write_line`, `write_locked`)

#### Scenario: Linha em disco

- **WHEN** a linha `diag:` é escrita
- **THEN** o arquivo é sincronizado com o disco antes de o registro retornar

#### Scenario: Disco lento

- **WHEN** a sincronia da linha `diag:` demora
- **THEN** o registro de outra thread é escrito sem esperar por ela
