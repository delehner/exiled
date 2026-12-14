## Why

No teste 36 do pacote 1.0.2, a janela do guia, o selo do olho e os ícones de preço no inventário chegaram ao Denilson sem nada a ver com a janela principal: o olho recortado num círculo, título sem a Cinzel, botões de glifo minúsculos, texto de 13 px e ícones do inventário ilegíveis sem lupa. A regra do `DESIGN.md` ("janelas do jogo compactas, 13–14 px, nunca maiores") deixou o HUD virar uma imitação da janela principal. Ordem dele: "em hipótese alguma quebre o design".

Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- As primitivas da janela principal saem do `App.svelte` para o `src/theme.css` (`.x-panel`, `.x-head`, `.x-logo`, `.x-display`, `.x-brand`) e a janela principal passa a usá-las, sem mudar a aparência dela.
- A janela do guia vira uma irmã compacta da principal: moldura `.x-panel` com os cantos em ouro, barra `.x-head` com o olho inteiro (`.x-logo`) e o título em Cinzel (`.x-display`), ações em `IconAction` (as mesmas do cabeçalho principal, com dica e `aria-label`), corpo em `--fs-body` (16 px) e "+N" em `.x-chip`.
- A pergunta "qual personagem?" ganha a mesma moldura e cabeçalho.
- O selo do F2 e os ícones do inventário passam a ser o `.x-badge` da janela principal (tom `.good`/`.amber` pelo veredito), com texto de 15 px, olho de 20 px (some em espaços estreitos, o texto não diminui) e altura de 26 px.
- Nenhum texto do HUD abaixo de 14 px; `--hud-fs` (15 px), `--hud-fs-sm` (14 px), `--hud-badge-h` e `--hud-eye` passam a ser tokens do `theme.css`.
- As janelas do jogo podem crescer o necessário para isso (o Rust já ajusta a janela ao tamanho medido).
- Teste-guarda `scripts/hud-design.test.mjs` (regra `R-DESIGN-HUD`) no `npm test`.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: requisito novo "HUD com o design da janela principal"; "Uma linguagem visual no overlay e no HUD" passa a apontar para as primitivas da janela principal em vez da pílula `--ui-*`.

## Impact

- `src/theme.css`, `src/App.svelte`, `src/Hud.svelte`, `src/lib/GuidePill.svelte`, `src/lib/PickPrompt.svelte`, `src/Launcher.svelte`, `scripts/hud-design.test.mjs`, `DESIGN.md`.
- Sem mudança de comportamento: os mesmos cliques, comandos, ids, dicas e `aria-*`.
