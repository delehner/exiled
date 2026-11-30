## MODIFIED Requirements

### Requirement: Configurações em settings.json

As configurações SHALL ficar em `settings.json` no diretório de configuração do app, com os campos `trade_enabled`, `trade_range_pct` (10, limitado a 1..=50), `log_enabled`, `log_path`, `league`, `copy_item` (true), `copy_item_notice_seen`, `vendor_hotkey` (false), `hotkeys` (incluindo `vendor_search`, F6) e `hotkey_defaults_version` (2).

Código: `src-tauri/src/settings.rs` (`Settings`, `Default`, teste `serialized_shape_and_defaults`)

#### Scenario: Arquivo parcial

- **WHEN** o arquivo tem só `{"trade_enabled":true}`
- **THEN** os demais campos recebem os padrões, por exemplo `trade_range_pct` 10 e `vendor_hotkey` falso

### Requirement: Painel de configurações

O painel SHALL oferecer: preço de raros pelo trade, faixa ±%, liga, log do jogo, os atalhos, "Copy the item for me" e "Vendor search hotkey" (desligada por padrão, com o campo da tecla e a nota do que ela envia). Uma falha ao salvar MUST restaurar os valores anteriores e mostrar o erro.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/HotkeyField.svelte`, `src/lib/types.ts`, `src/App.svelte` (toast `vendor-hotkey`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: Salvamento recusado

- **WHEN** o backend recusa a gravação
- **THEN** o painel volta aos valores anteriores e mostra `Could not save settings: <motivo>`

#### Scenario: Ligar o atalho do vendedor

- **WHEN** o jogador marca "Vendor search hotkey"
- **THEN** `vendor_hotkey` é salvo como verdadeiro e os atalhos são registrados de novo, com F6

#### Scenario: Toast do aperto

- **WHEN** o jogador aperta F6 e a busca é enviada, ou não há build, ou não há termos ligados, ou o envio falha
- **THEN** o overlay aparece sem tirar o foco do jogo e mostra por alguns segundos o toast que diz qual desses casos foi
