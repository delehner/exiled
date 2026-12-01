## ADDED Requirements

### Requirement: Atalhos ignorados com o jogo minimizado

Enquanto a janela do Path of Exile 2 está minimizada, os atalhos do exiled SHALL ser ignorados (nenhum mostra o overlay, o HUD ou um toast), para as janelas ficarem escondidas até o jogo voltar.

Código: `src-tauri/src/lib.rs` (handler do `tauri-plugin-global-shortcut`), `src-tauri/src/lifecycle.rs` (`game_minimized`)

#### Scenario: F3 com o jogo minimizado

- **WHEN** o jogo está minimizado e o jogador pressiona o atalho de mostrar o overlay
- **THEN** o overlay não aparece e o log de debug tem `hotkey ignored: Path of Exile 2 is minimized`
