## Why

O Denilson pediu um link de apoio (Buy Me a Coffee). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Link discreto "Support exiled ☕" no fim das configurações, que abre `https://buymeacoffee.com/delehner` no navegador padrão só no clique, pelo mesmo mecanismo do "Get a key" (comando Rust com URL fixa, `explorer`/`open`/`xdg-open`).
- `.github/FUNDING.yml` e uma linha "Support" no README.

## Capabilities

### Modified Capabilities

- `overlay-shell`: link de apoio, só no clique.

## Impact

- `src/lib/SettingsPanel.svelte`, `src-tauri/src/agent.rs` (`open_support_page`), `src-tauri/src/lib.rs`, 7 catálogos de i18n, README, `.github/FUNDING.yml`.
- Inegociáveis: nada abre sozinho, sem pop-up nem lembrete; nada é lido do jogo nem enviado a ele. Sem dependência nova; capabilities inalteradas (comando do app, URL fixa).
