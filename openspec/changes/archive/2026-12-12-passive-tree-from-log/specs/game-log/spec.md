## MODIFIED Requirements

### Requirement: Desligado por padrão e com texto do que é lido

A leitura do `Client.txt` SHALL acontecer só com a configuração **Read game log (Client.txt)** ligada (`log_enabled`, falso por padrão). A configuração MUST trazer o texto do que é lido: o arquivo uma vez por segundo, só leitura, só as linhas de nível, zona e passivas alocadas ou devolvidas, nada enviado.

Código: `src-tauri/src/settings.rs` (`log_enabled`), `src-tauri/src/game_log.rs` (`GameLog::apply`), `src/lib/SettingsPanel.svelte` (`log-note`)

#### Scenario: Instalação nova

- **WHEN** o app inicia sem `settings.json`
- **THEN** nenhum leitor do log é iniciado e o status é `off`

#### Scenario: Desligar

- **WHEN** o jogador desliga a configuração
- **THEN** o leitor é parado e o status emitido é `off`

### Requirement: Eventos reconhecidos

Cada linha SHALL virar no máximo um evento: subida de nível (nível 1–100), zona, área gerada, seleção de personagem e passiva alocada ou devolvida (`Successfully allocated|unallocated passive skill id: <id>, name: <nome>`). Só o cliente em inglês SHALL ser reconhecido; chat MUST NOT gerar eventos.

Código: `crates/log_watcher/src/parse.rs` (`parse_line`, `Event`), `crates/log_watcher/src/watch.rs` (`Progress::apply`)

#### Scenario: Chat imitando subida de nível

- **WHEN** um jogador digita no chat "X (Monk) is now level 99"
- **THEN** a linha não gera evento e o nível mostrado não muda

#### Scenario: Subida de nível do sistema

- **WHEN** chega a linha `[INFO Client 123] : Name (Blood Mage) is now level 12`
- **THEN** o progresso fica com classe `Blood Mage` e nível 12

#### Scenario: Passiva alocada

- **WHEN** chega a linha `[INFO Client 123] Successfully allocated passive skill id: ranged31, name: Careful Aim`
- **THEN** sai um `PassiveAllocated` com esse id e esse nome, e o progresso (nível, zona) não muda

### Requirement: Nada sai da máquina

Os dados do log MUST ficar na máquina. As únicas exceções são duas configurações separadas (desligadas por padrão, com o texto dizendo o que vai ao provedor de IA): nível, classe, zona e nível da área (`ProgressPermit`), e os nomes das últimas passivas alocadas ou devolvidas (`PassivePermit`), nunca com o nome do personagem.

Código: `src-tauri/src/game_log.rs`, `crates/domain/src/tools.rs` (`ProgressPermit`, `with_progress_sharing`), `src-tauri/src/settings.rs`

#### Scenario: Log ligado na main atual

- **WHEN** o log está ligado e o jogador usa o app
- **THEN** nenhum dado do `Client.txt` é enviado pela rede
