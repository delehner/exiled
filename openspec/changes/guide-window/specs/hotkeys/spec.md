## ADDED Requirements

### Requirement: Atalho do guia da zona

Um atalho global (`hotkeys.zone_guide`, padrão F7, configurável, desligável) SHALL mostrar o guia do lugar atual ou escondê-lo quando está na tela. F7 não é atalho do Path of Exile 2 nem das ferramentas que usam F5 e F9. Com F7 ocupado por outro atalho (um arquivo antigo em que a busca do vendedor caiu para F7), SHALL usar F11 e registrar a troca no log. MUST NOT enviar nada ao jogo.

Código: `crates/hotkey/src/lib.rs` (`Action::ZoneGuide`), `src-tauri/src/active_guide.rs` (`on_hotkey`)

#### Scenario: Arquivo antigo

- **WHEN** um `settings.json` de antes desta change é lido
- **THEN** o atalho do guia da zona é F7

#### Scenario: F7 ocupado

- **WHEN** a busca do vendedor já está em F7
- **THEN** o guia da zona fica com F11
