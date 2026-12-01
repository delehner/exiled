## ADDED Requirements

### Requirement: Equipamento capturado sobre a build importada

Com equipamento capturado ativo (`gear-capture`), o `Build` que as views leem SHALL ser a build importada com os itens capturados nos seus slots (`Build::with_equipment`); a árvore, as skills e os demais itens MUST permanecer. Sem código importado, o equipamento capturado SHALL formar uma build sozinho (`Build::from_character`).

Código: `crates/build/src/overlay.rs`, `src-tauri/src/builds.rs` (`Builds::active`)

#### Scenario: Troca de um item

- **WHEN** um elmo capturado substitui o da build
- **THEN** o resumo mostra o elmo capturado, e árvore, skills e demais slots ficam iguais
