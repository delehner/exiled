## ADDED Requirements

### Requirement: Tamanho do texto

As configurações SHALL oferecer "Tamanho do texto" com os passos 90%, 100% (padrão), 115% e 130%. O overlay MUST aplicar a escolha na hora, escalando o `font-size` da raiz, e o app MUST salvá-la em `text_size_pct` no `settings.json`. Um arquivo sem o campo MUST carregar com 100%, e um valor que não é um dos passos MUST virar o passo mais próximo.

Código: `src/lib/SettingsPanel.svelte` (`onTextSize`), `src/lib/textSize.ts`, `src-tauri/src/settings.rs` (`text_size_pct`, `TEXT_SIZES`)

#### Scenario: Mudança na hora

- **WHEN** o jogador escolhe 130%
- **THEN** o texto do overlay cresce sem reiniciar e a escolha fica salva

#### Scenario: Arquivo antigo

- **WHEN** o `settings.json` não tem `text_size_pct`
- **THEN** o tamanho do texto é 100%
