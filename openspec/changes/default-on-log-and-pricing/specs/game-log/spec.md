## RENAMED Requirements

- FROM: `### Requirement: Desligado por padrão e com texto do que é lido`
- TO: `### Requirement: Ligado por padrão e com texto do que é lido`

## MODIFIED Requirements

### Requirement: Ligado por padrão e com texto do que é lido

A leitura do `Client.txt` SHALL acontecer só com a configuração **Read game log (Client.txt)** ligada (`log_enabled`). O padrão é verdadeiro desde o 1.0.2 (ADR 0016). A configuração MUST dizer o que é lido e que vem ligada. O arquivo MUST NOT ser copiado, e chat e nomes de outros jogadores MUST NOT ser registrados nem guardados.

Código: `src-tauri/src/settings.rs` (`log_enabled`, `migrate_defaults`), `src-tauri/src/game_log.rs` (`GameLog::apply`), `src/lib/settings/`

#### Scenario: Instalação nova

- **WHEN** o app inicia sem `settings.json` com o jogo aberto
- **THEN** o leitor do log começa, procurando o `Client.txt` nos locais padrão

#### Scenario: Texto da configuração

- **WHEN** o jogador abre Ajustes
- **THEN** a opção diz que vem ligada e desliga ali, e que lê o arquivo uma vez por segundo, só leitura, só as linhas de nível, zona e passivas, sem enviar nada

#### Scenario: Só o próprio personagem

- **WHEN** o log traz chat e o nível de um membro do grupo
- **THEN** só o nome do personagem do próprio jogador fica na máquina, e nada do chat nem o nome do outro jogador é guardado

#### Scenario: Desligar

- **WHEN** o jogador desliga a configuração
- **THEN** o leitor é parado e o status emitido é `off`
