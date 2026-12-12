## Why

O Denilson testou o overlay dentro do jogo e achou a fonte pequena demais (corpo em 12-13 px, textos secundários ainda menores). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Tamanhos de texto maiores nos tokens de `src/theme.css` (corpo 15 px, secundário e legendas no mínimo 13 px, títulos em proporção), todos em `rem`. Esta parte entra como requisito "Tamanho do texto legível no jogo" da change `overlay-visual-identity`.
- Configuração "Tamanho do texto" (90%, 100%, 115% e 130%; padrão 100%), aplicada na hora pela escala do `font-size` da raiz e salva em `text_size_pct` no `settings.json`. Arquivos antigos, sem o campo, carregam com 100%.
- Ajustes de layout para nada estourar ou cortar em 360 px de largura a 130% (abas, cabeçalho, tabelas, gráfico da Riqueza).

## Capabilities

### Modified Capabilities

- `overlay-shell`: configuração "Tamanho do texto" (a "Escala da UI", zoom do webview, continua como está).

## Impact

- `src/theme.css`, `src/App.svelte`, `src/lib/textSize.ts`, `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`, `src/lib/WealthPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src-tauri/src/settings.rs`, 7 catálogos de i18n.
- Sem dependência nova; nada muda no que é lido do jogo ou enviado a ele.
