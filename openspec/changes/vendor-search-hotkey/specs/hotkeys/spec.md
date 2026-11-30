## MODIFIED Requirements

### Requirement: Padrões F2, F3 e F4

Os atalhos padrão SHALL ser F2 (price check), F3 (mostrar/esconder overlay) e F4 (click-through), mais F6 para a busca no vendedor (opcional, ver abaixo); os quatro distintos e sem nenhum aviso de tecla de jogo. Um teste MUST manter os padrões válidos, distintos e sem avisos (ADR 0008, decisão 1).

Código: `crates/hotkey/src/lib.rs` (`Action::default_keys`, `Hotkeys::default`, teste `defaults_are_valid_distinct_and_without_warnings`)

#### Scenario: Instalação nova

- **WHEN** não existe `settings.json`
- **THEN** os atalhos ativos são F2, F3 e F4 (F6 fica guardado, sem registro) e `Hotkeys::default().check()` não tem problemas

## ADDED Requirements

### Requirement: Atalho opcional da busca no vendedor

O atalho `vendor_search` (padrão F6) SHALL ser registrado só com `vendor_hotkey` ligado (padrão desligado) e, desligado, sua tecla MUST continuar reservada. Ele SHALL seguir as verificações dos outros atalhos.

Código: `crates/hotkey/src/lib.rs` (`Action::VendorSearch`, `Hotkeys::registered`, testes `the_vendor_search_registers_only_when_on`, `the_vendor_search_cannot_be_the_keys_it_sends`), `src-tauri/src/settings.rs` (`registered_hotkeys`)

#### Scenario: Opção desligada

- **WHEN** `vendor_hotkey` é falso
- **THEN** só F2, F3 e F4 são registrados e F6 não dispara nada

#### Scenario: Tecla reservada

- **WHEN** a opção está desligada e o jogador grava F6 para o click-through
- **THEN** o salvamento é recusado como duplicado do atalho da busca no vendedor

#### Scenario: Teclas que o aperto envia

- **WHEN** o jogador grava Ctrl+F, Ctrl+A ou Ctrl+V para a busca no vendedor
- **THEN** o salvamento é recusado

#### Scenario: Arquivo antigo

- **WHEN** o arquivo tem `hotkeys` sem o campo `vendor_search`
- **THEN** o atalho da busca no vendedor é F6

#### Scenario: F6 já usado por outro atalho

- **WHEN** um arquivo antigo tem o click-through em F6 e nenhum `vendor_search`
- **THEN** a busca no vendedor fica com F7 (a primeira livre de F7, F10, F11), o click-through mantém F6 e o log registra a troca

#### Scenario: Opção ligada

- **WHEN** o jogador liga "Vendor search hotkey"
- **THEN** os atalhos são registrados de novo e F6 passa a disparar a busca no vendedor
