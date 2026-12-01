## MODIFIED Requirements

### Requirement: Progresso do log só com opt-in

Um `ProgressPermit` SHALL ser criado só por `TurnBudget::admit`, só para ferramentas com `uses_progress` e só com a leitura do log e o compartilhamento com o provedor (desligado por padrão) ligados. Sem o permit, MUST NOT sair dado do `Client.txt`, e as ferramentas MUST ver só a árvore importada do PoB.

Código: `crates/domain/src/tools.rs` (`ProgressPermit`, `TurnLimits::with_progress_sharing`), `crates/domain/src/progress.rs`, `src-tauri/src/builds.rs` (`active_for_provider`)

#### Scenario: Log ligado, compartilhamento desligado

- **WHEN** a leitura do log está ligada mas o compartilhamento com o provedor não
- **THEN** `guide_next_steps` não recebe `ProgressPermit`, usa só o nível dito pelo jogador ou o do build e a árvore importada do PoB

#### Scenario: Ferramenta sem uso de progresso

- **WHEN** o jogador compartilha progresso e o agente chama `price_item`
- **THEN** a chamada não recebe `ProgressPermit`

### Requirement: SharedProgress só pelo permit

Uma saída de ferramenta SHALL carregar progresso só como `SharedProgress`, que só `ProgressPermit::share` cria (campo privado, sem `Deserialize`), com apenas nível, classe/ascendência, zona, nível da área e os nomes das últimas passivas alocadas ou devolvidas (`passive_changes`, omitido quando vazio); o nome do personagem MUST NOT existir no tipo.

Código: `crates/domain/src/tools.rs` (`SharedProgress`, `ToolOutput`), `crates/domain/src/progress.rs` (`PassiveChange`)

#### Scenario: Serialização

- **WHEN** `build_summary` sai com progresso compartilhado
- **THEN** o JSON de `progress` tem só `class`, `level`, `area`, `area_level` e, se houver, `passive_changes`
