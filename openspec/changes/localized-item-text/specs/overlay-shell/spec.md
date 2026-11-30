## ADDED Requirements

### Requirement: Idioma do cliente do jogo

As configurações SHALL ter **Game client language** (`game_language`): automático (padrão) ou um idioma do cliente. Com um idioma escolhido, o app SHALL baixar o dicionário dele ao iniciar e ao salvar e ler o texto só com ele (e inglês). Um valor desconhecido no arquivo MUST ser lido como automático.

Código: `src-tauri/src/settings.rs` (`game_language`), `src-tauri/src/item_text.rs` (`refresh`), `src/lib/SettingsPanel.svelte`

#### Scenario: Valor de uma versão mais nova

- **WHEN** o `settings.json` tem `"game_language": "de"` e `"trade_enabled": true`
- **THEN** `game_language` fica automático e o trade continua ligado
