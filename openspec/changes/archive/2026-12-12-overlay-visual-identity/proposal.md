## Why

O Denilson achou o visual do overlay "not nice" e, entre as direções propostas (2026-11-30), escolheu manter a identidade visual do site (`delehner/exiled-site`): "parecido com o site, vamos manter a identidade visual". Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `src/theme.css`: tokens do site ("gold & stone": fundos `#0e0c0a`/`#13100d`, superfícies `#1a1612`/`#221c16`, bordas `#3a3026`/`#5c4a34`, ouro `#c9a25a`/`#e6c886`, brasa), escala tipográfica, raios, e um só estilo para botões (fantasma e "bronze plate" do site), campos, títulos, notas, teclas (`kbd`) e foco. Os componentes leem só os tokens; nenhuma cor solta nos componentes.
- Fonte Cinzel (SIL OFL 1.1) só nos títulos, no mesmo subconjunto do site (latin, pesos 600–700, ~15 kB), empacotada no app em `public/fonts/` com `Cinzel-OFL.txt`; nada vem da rede. Texto corrido na mesma pilha serif do site (fontes do sistema).
- `src/App.svelte`: moldura do site (régua dupla e cantos em ouro), cabeçalho fixo com a marca em Cinzel, abas com ícones (`src/lib/Icon.svelte`, desenhos próprios) e conteúdo rolável; no price check o preço vem primeiro, num cartão com o nome do item na cor da raridade.
- Ajustes por painel (Build, custo da build, Craft, Upgrades, Guide, Wealth, Assistant, Settings, launcher) para o mesmo visual; itens da build numa linha cada.
- Correção de espaços que o Svelte cortava no início de `{#if}` ("0.53 divof 2.00 div", "+1.80· 7.30/div", "hotkey(F2)").
- Acessibilidade: texto com contraste ≥ 4,5:1 sobre o painel, foco visível em todo controle, `prefers-reduced-motion` respeitado.
- `design/preview/`: o overlay no navegador com a API do Tauri simulada (dados de exemplo), para revisar o visual sem Windows.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: novo requisito de identidade visual.

## Impact

- `src/theme.css`, `src/main.ts`, `src/App.svelte`, `src/Launcher.svelte`, `src/lib/*.svelte`, `src/lib/Icon.svelte` (novo), `public/fonts/` (novo), `design/preview/` (novo), `docs/dependencies.md`.
- Sem dependência npm nova; a fonte é um arquivo do app. Nenhuma mudança de comportamento das features, de rede ou de entrada no jogo.
