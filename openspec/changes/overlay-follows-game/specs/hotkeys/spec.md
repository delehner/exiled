## ADDED Requirements

### Requirement: Atalhos só com o jogo aberto

Os atalhos do exiled SHALL ficar registrados só enquanto o Path of Exile 2 roda. Sem o jogo, `Registry::apply` MUST NOT registrar nenhum, também ao salvar atalhos novos ou ao fim de uma gravação; quando o jogo abre, os atalhos salvos SHALL ser registrados, um a um, como ao iniciar.

Código: `src-tauri/src/hotkeys.rs` (`Registry::set_armed`, `Registry::apply`), `src-tauri/src/lifecycle.rs` (`started`, `exited`)

#### Scenario: F2 fora do jogo

- **WHEN** o Path of Exile 2 não está aberto e o jogador pressiona F2 em outro programa
- **THEN** o exiled não faz nada e o outro programa recebe a tecla

#### Scenario: Salvar atalhos sem o jogo

- **WHEN** o jogador muda o atalho de price check para F7 com o jogo fechado
- **THEN** nada é registrado até o jogo abrir, e então F7 funciona
