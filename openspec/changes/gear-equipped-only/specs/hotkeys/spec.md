## ADDED Requirements

### Requirement: Tecla de valores do equipamento

Um atalho global (`hotkeys.gear_values`, padrão F10, configurável) SHALL alternar os ícones de valor sobre os slots do equipamento e mostrar "Valores: on/off" no mini HUD. O estado SHALL ficar em `settings.json` (`show_gear_values`, ligado por padrão). MUST NOT enviar nada ao jogo. Com F10 ocupado, SHALL usar F11 ou F7.

Código: `crates/hotkey/src/lib.rs` (`Action::GearValues`), `src-tauri/src/inventory.rs` (`on_gear_values_hotkey`)

#### Scenario: Esconder e mostrar os valores

- **WHEN** com o inventário aberto e ícones nos slots equipados, o jogador aperta F10
- **THEN** o mini HUD diz "Valores: off", os ícones do equipamento somem (os da bolsa ficam) e o estado fica salvo; outro F10 diz "Valores: on" e os traz de volta

#### Scenario: Estado mantido ao reiniciar

- **WHEN** o jogador escondeu os valores e reinicia o exiled
- **THEN** os valores continuam escondidos

#### Scenario: F10 já ocupado

- **WHEN** um `settings.json` antigo já usa F10 em outro atalho
- **THEN** a tecla de valores fica com F11 e o log registra a troca
