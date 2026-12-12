## ADDED Requirements

### Requirement: Marcas de um personagem reconhecido pela zona

As marcas do guia feitas enquanto o personagem só está reconhecido pela zona SHALL ser guardadas nele e anotadas. Se no mesmo login uma subida de nível, morte, "sim" ou escolha mostra outro personagem, essas marcas MUST sair dele (volta ao que tinha) e SHALL ir para o certo. Uma prova do mesmo personagem as deixa com ele; um login novo encerra a anotação.

Código: `crates/guide/src/active/mod.rs` (`HighlightMarks::since`, `MarksDelta`), `src-tauri/src/active_guide.rs` (`sync_character`)

#### Scenario: Reconhecido errado

- **WHEN** Fenrir foi reconhecido pela zona, o jogador marca dois to-dos de The Grelwood e então o log mostra a subida de nível de Lyra
- **THEN** os dois to-dos ficam marcados para Lyra e Fenrir volta a não tê-los marcados

#### Scenario: Reconhecido certo

- **WHEN** Fenrir foi reconhecido pela zona, o jogador marca um to-do e o log mostra a subida de nível de Fenrir
- **THEN** o to-do fica marcado para Fenrir
