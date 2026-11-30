# game-log Specification

## Purpose

Leitura opcional do log do jogo (`Client.txt`) para mostrar nível, classe, zona e nível de área no overlay, sempre só leitura, desligada por padrão, sem nunca agir no jogo nem enviar dados para fora da máquina.

## Requirements

### Requirement: Desligado por padrão e com texto do que é lido

A leitura do `Client.txt` SHALL acontecer só com a configuração **Read game log (Client.txt)** ligada (`log_enabled`, falso por padrão). A configuração MUST trazer o texto do que é lido: o arquivo uma vez por segundo, só leitura, só as linhas de nível e zona, nada enviado.

Código: `src-tauri/src/settings.rs` (`log_enabled`), `src-tauri/src/game_log.rs` (`GameLog::apply`), `src/lib/SettingsPanel.svelte` (`log-note`)

#### Scenario: Instalação nova

- **WHEN** o app inicia sem `settings.json`
- **THEN** nenhum leitor do log é iniciado e o status é `off`

#### Scenario: Desligar

- **WHEN** o jogador desliga a configuração
- **THEN** o leitor é parado e o status emitido é `off`

### Requirement: Abertura só leitura e compartilhada

O arquivo MUST ser aberto só para leitura com compartilhamento total (leitura, escrita e exclusão no Windows), reaberto a cada leitura sem manter handle entre leituras, e MUST NOT ser travado, escrito ou truncado. Ler o log MUST NOT disparar nenhuma ação no jogo.

Código: `crates/log_watcher/src/tail.rs` (`open_shared`, `Tailer::poll`), `crates/log_watcher/src/lib.rs`

#### Scenario: Jogo escrevendo no arquivo

- **WHEN** o jogo está aberto escrevendo no `Client.txt` e o leitor está ligado
- **THEN** o jogo continua escrevendo normalmente e o arquivo nunca é alterado pelo exiled

### Requirement: Leitura pelo fim com backfill limitado

Na primeira leitura, o leitor SHALL começar nos últimos 512 KiB do arquivo (descartando a linha parcial) para recuperar o estado atual, MUST NOT ler o histórico inteiro, e depois SHALL ler só o que foi acrescentado, com no máximo 4 MiB por leitura e linhas de até 64 KiB.

Código: `crates/log_watcher/src/tail.rs` (`TailOptions::default`, `MAX_LINE`)

#### Scenario: Log grande

- **WHEN** o `Client.txt` tem 200 MiB
- **THEN** a primeira leitura lê só os últimos 512 KiB

### Requirement: Truncamento, troca e arquivo ausente

O leitor SHALL voltar ao início quando o arquivo encolhe ou é substituído (data de criação diferente), SHALL tratar arquivo ausente como estado `file_missing` sem erro, e SHALL reportar erro de leitura com a mensagem do sistema.

Código: `crates/log_watcher/src/tail.rs` (`Tailer::poll`), `crates/log_watcher/src/watch.rs` (`WatchStatus`), `crates/log_watcher/tests/watcher.rs`

#### Scenario: Arquivo truncado

- **WHEN** o arquivo fica menor que a posição já lida
- **THEN** a próxima leitura recomeça do início do arquivo

#### Scenario: Jogo ainda não iniciado

- **WHEN** o caminho não existe
- **THEN** o overlay mostra "Waiting for the game log (Client.txt)…"

### Requirement: Eventos reconhecidos

Cada linha SHALL virar no máximo um evento: subida de nível (`: <nome> (<classe>) is now level <n>`, nível 1–100), zona (`: You have entered <área>.` ou `[SCENE] Set Source [<área>]`) e área gerada (`Generating level <n> area "<id>"`). Só o texto do cliente em inglês SHALL ser reconhecido; linhas de chat MUST NOT gerar eventos.

Código: `crates/log_watcher/src/parse.rs` (`parse_line`, `Event`), `crates/log_watcher/src/watch.rs` (`Progress::apply`)

#### Scenario: Chat imitando subida de nível

- **WHEN** um jogador digita no chat "X (Monk) is now level 99"
- **THEN** a linha não gera evento e o nível mostrado não muda

#### Scenario: Subida de nível do sistema

- **WHEN** chega a linha `[INFO Client 123] : Name (Blood Mage) is now level 12`
- **THEN** o progresso fica com classe `Blood Mage` e nível 12

### Requirement: Localização automática

Com o caminho em branco, o app SHALL procurar o `Client.txt` no Steam (pasta principal em `Program Files (x86)` e bibliotecas de `libraryfolders.vdf`) e na instalação standalone (`Grinding Gear Games\Path of Exile 2` em `Program Files (x86)` e `Program Files`), usando o primeiro que existe. Sem nenhum, o status SHALL ser `not_found`.

Código: `crates/log_watcher/src/discover.rs` (`discover`, `candidates`, `steam_library_paths`), `src-tauri/src/game_log.rs`

#### Scenario: Nada encontrado

- **WHEN** o log está ligado, o caminho em branco e nenhum local padrão tem o arquivo
- **THEN** o overlay mostra "Game log not found. Set the path to Client.txt in the settings."

### Requirement: Status no overlay

O app SHALL enviar o evento `log-status` (`off`, `not_found` ou `watching` com caminho, estado e progresso) a cada início, parada e mudança, e responder `get_log_status`. O overlay SHALL mostrar nível, classe, zona e nível de área; relatórios de um leitor já parado MUST ser ignorados.

Código: `src-tauri/src/game_log.rs` (`LogStatus`, `report`, `generation`), `src-tauri/src/lib.rs` (`get_log_status`), `src/App.svelte`

#### Scenario: Linha do overlay

- **WHEN** o log informou nível 12 Monk e a área "Clearfell" de nível 3
- **THEN** o overlay mostra "Level 12 Monk · Clearfell (area level 3)"

### Requirement: Nada sai da máquina

Os dados do log MUST ficar na máquina e o overlay SHALL mostrar só o que o log já mostra ao jogador. A única exceção prevista, enviar nível, classe e zona ao provedor de IA com uma segunda configuração ligada, existe hoje só como contrato em `domain::tools` (`ProgressPermit`): na `main` não há essa configuração em `settings.json` nem agente.

Código: `src-tauri/src/game_log.rs`, `crates/domain/src/tools.rs` (`ProgressPermit`, `with_progress_sharing`), `src-tauri/src/settings.rs`

#### Scenario: Log ligado na main atual

- **WHEN** o log está ligado e o jogador usa o app
- **THEN** nenhum dado do `Client.txt` é enviado pela rede
