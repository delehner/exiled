## REMOVED Requirements

### Requirement: Só o código salvo em build.json

**Reason**: a build única e global em `build.json` não sabia de qual personagem era; trocar de personagem mostrava a build do anterior.

**Migration**: substituído pelo perfil de personagem da change `character-profiles` (`profiles.json`); o `build.json` é migrado uma vez para o arquivo morto.

## ADDED Requirements

### Requirement: Esquecer e reimportar por personagem

Esquecer um personagem SHALL apagar o perfil dele, com a build. Importar, copiar ou remover a build de um personagem SHALL apagar só as mudanças da árvore ao vivo dele; os outros mantêm as suas.

Código: `src-tauri/src/gear.rs` (`forget_character`), `src-tauri/src/passives.rs` (`on_import`)

#### Scenario: Reimportar num personagem

- **WHEN** o jogador importa de novo a build de "Novo"
- **THEN** a árvore ao vivo de "Novo" volta à importada, e a do personagem antigo continua com as mudanças dela
