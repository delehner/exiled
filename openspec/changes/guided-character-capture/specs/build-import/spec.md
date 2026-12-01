## ADDED Requirements

### Requirement: Build feita só do equipamento capturado

Sem código importado, o `Build` que as views leem SHALL ser formado pelo equipamento capturado do personagem ativo (`Build::from_character` com `Build::with_equipment`). Com código importado, a build importada MUST permanecer como está (a comparação com o equipamento atual é da change `compare-current-gear`).

Código: `crates/build/src/overlay.rs`, `src-tauri/src/builds.rs` (`Builds::active`)

#### Scenario: Só equipamento

- **WHEN** não há código do PoB e há equipamento capturado
- **THEN** o resumo da build traz a classe, o nível e os itens capturados
