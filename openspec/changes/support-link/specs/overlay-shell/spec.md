## ADDED Requirements

### Requirement: Link de apoio só no clique

As configurações SHALL mostrar um link discreto "Support exiled ☕" que abre `https://buymeacoffee.com/delehner` no navegador padrão. O app MUST abrir a página somente em resposta ao clique do jogador, com URL fixa no Rust (nunca uma URL vinda da webview), e MUST NOT abrir a página sozinho, mostrar pop-up nem lembrete de apoio.

Código: `src/lib/SettingsPanel.svelte` (`openSupportPage`), `src-tauri/src/agent.rs` (`open_support_page`)

#### Scenario: Clique

- **WHEN** o jogador clica em "Support exiled ☕" nas configurações
- **THEN** a página abre no navegador padrão

#### Scenario: Sem clique

- **WHEN** o app inicia, atualiza ou fica aberto por qualquer tempo
- **THEN** nenhuma página de apoio é aberta e nenhum aviso de apoio aparece
