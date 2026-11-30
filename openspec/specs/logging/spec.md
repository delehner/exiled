# logging Specification

## Purpose

Log do app em arquivo (`exiled.log`) que o jogador consegue achar e enviar: rotação por tamanho, níveis, registro de panics numa linha e a regra de nunca registrar texto da área de transferência que não seja item, nem tokens ou chaves.

## Requirements

### Requirement: Arquivo de log com rotação

O logger SHALL escrever em `exiled.log` no diretório de logs do app, uma linha por registro no formato `<UTC ISO-8601 com ms>Z <NÍVEL> <alvo>: <mensagem>`. Quando o arquivo passaria de 1 MiB, ele MUST virar `exiled.log.1` (substituindo o anterior) e um novo começa, com no máximo dois arquivos.

Código: `crates/file_log/src/lib.rs` (`DEFAULT_MAX_BYTES`, `FileLogger`, `format_utc`), `src-tauri/src/logging.rs` (`init`)

#### Scenario: Limite atingido

- **WHEN** um registro faria `exiled.log` passar de 1 MiB
- **THEN** o arquivo atual vira `exiled.log.1` e o registro vai para um `exiled.log` novo

### Requirement: Instalado primeiro

O logger SHALL ser instalado como primeira ação do `setup`, antes de configurações, atalhos e tray, e SHALL registrar uma linha inicial com a versão do app, o sistema e o nível. Sem diretório ou arquivo de log, o app MUST continuar rodando, com o motivo só no stderr.

Código: `src-tauri/src/lib.rs` (`setup`), `src-tauri/src/logging.rs` (`init`)

#### Scenario: Início normal

- **WHEN** o app inicia
- **THEN** a primeira linha do log é `exiled <versão> on <sistema> started, log level INFO`

### Requirement: Níveis

O nível padrão SHALL ser `Info`. A variável `EXILED_LOG` (`error`, `warn`, `info`, `debug`, `trace`, `off`, sem diferenciar maiúsculas) SHALL mudá-lo só para os alvos próprios (`exiled_lib`, `pricing`, `item_parser`); os demais crates MUST ficar limitados a `Warn`. Valor vazio ou desconhecido SHALL dar `Info`.

Código: `crates/file_log/src/lib.rs` (`LEVEL_ENV`, `level_from_env`, `Config::own_targets`), `src-tauri/src/logging.rs` (`OWN_TARGETS`)

#### Scenario: Debug

- **WHEN** o app roda com `EXILED_LOG=debug`
- **THEN** registros `debug` do `pricing` aparecem e registros `info` ou `debug` de crates de terceiros (HTTP, Tauri) não

#### Scenario: Valor desconhecido

- **WHEN** `EXILED_LOG=loud`
- **THEN** o nível é `Info`

### Requirement: Panic numa linha com o texto citado removido

Um panic SHALL gerar uma linha `ERROR` `crash in exiled <versão> on <sistema>: thread '<nome>' panicked at <local>: <mensagem>`, gravada antes do abort. Texto entre crases ou aspas na mensagem MUST virar `<redacted>` e a mensagem SHALL ter no máximo 300 caracteres.

Código: `crates/file_log/src/lib.rs` (`install_panic_hook`, `panic_line`, `redact`, `MAX_MESSAGE_CHARS`), `src-tauri/src/logging.rs`

#### Scenario: Panic ao fatiar texto

- **WHEN** ocorre um panic de fatiamento de string cuja mensagem cita, entre crases, o texto de um item
- **THEN** a linha do log troca tudo a partir da primeira crase por `<redacted>` entre crases e não contém o texto do item

### Requirement: Versão do Windows sem crate extra

A descrição do sistema SHALL vir de `RtlGetVersion` (ntdll) no Windows, por exemplo `Windows 11 (10.0.26100) x86_64`, e em outros sistemas SHALL ser a família e a arquitetura (`linux x86_64`). O crate MUST depender só de `log`.

Código: `crates/file_log/src/lib.rs` (`os_description`), `crates/file_log/Cargo.toml`

#### Scenario: Linux

- **WHEN** `os_description` roda no Linux x86_64
- **THEN** devolve `linux x86_64`

### Requirement: O que nunca vai para o log

Os chamadores MUST NOT registrar texto da área de transferência que não seja item, tokens, chaves nem o caminho completo do log (que contém o nome do usuário do Windows); erros de preço registram só o motivo, nunca o texto copiado.

Código: `src-tauri/src/logging.rs`, `src-tauri/src/lib.rs` (`price_check`, `price_event`), `crates/file_log/src/lib.rs` (doc do crate)

#### Scenario: Área de transferência sem item

- **WHEN** o jogador aciona o price check com um texto qualquer copiado
- **THEN** o overlay mostra "not an item" e o log não contém esse texto

### Requirement: Abrir a pasta de logs

O item **Open log folder** do tray SHALL criar a pasta de logs se faltar e abri-la no gerenciador de arquivos do sistema (`explorer` no Windows); falhas MUST ir para o log como aviso, sem derrubar o app.

Código: `src-tauri/src/logging.rs` (`open_folder`, `file_manager`), `src-tauri/src/lib.rs` (`on_tray_menu`)

#### Scenario: Nada registrado ainda

- **WHEN** a pasta de logs ainda não existe e o jogador clica em **Open log folder**
- **THEN** a pasta é criada e aberta
