## MODIFIED Requirements

### Requirement: Progresso do log só com opt-in

Um `ProgressPermit` SHALL existir só com a leitura do log e "Share level and zone with the AI provider" ligados. Um `PassivePermit`, de "Share passive changes with the AI provider", SHALL ser a única saída de nomes de passivas e da árvore ao vivo.

Código: `crates/domain/src/tools.rs` (`ProgressPermit`, `PassivePermit`), `src-tauri/src/builds.rs` (`active_for_provider`)

#### Scenario: Log ligado, compartilhamento desligado

- **WHEN** a leitura do log está ligada mas o compartilhamento com o provedor não
- **THEN** `guide_next_steps` não recebe `ProgressPermit`, usa só o nível dito pelo jogador ou o do build e a árvore importada do PoB

#### Scenario: Nível e zona sem passivas

- **WHEN** só "Share level and zone with the AI provider" está ligado
- **THEN** o progresso compartilhado não tem `passive_changes` e a árvore vista é a importada do PoB

#### Scenario: Ferramenta sem uso de progresso

- **WHEN** o jogador compartilha progresso e o agente chama `price_item`
- **THEN** a chamada não recebe `ProgressPermit`

### Requirement: SharedProgress só pelo permit

Uma saída de ferramenta SHALL carregar progresso só como `SharedProgress`, que só `ProgressPermit::share` cria, com nível, classe, zona e nível da área; `passive_changes` só entra pelo `PassivePermit`, e o nome do personagem MUST NOT existir no tipo.

Código: `crates/domain/src/tools.rs` (`SharedProgress`, `ToolOutput`), `crates/domain/src/progress.rs` (`PassiveChange`)

#### Scenario: Serialização

- **WHEN** `build_summary` sai com progresso compartilhado
- **THEN** o JSON de `progress` tem só `class`, `level`, `area`, `area_level` e, se houver, `passive_changes`
