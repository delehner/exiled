## Why

O Denilson pediu (2026-11-30) que o overlay deixe de ser pequeno e escondido num canto: a janela de 380×560, fixa, fica difícil de ler em 1440p e 4K e não guarda onde o jogador a deixou. Ele também pediu um botão lançador flutuante para abrir o overlay sem lembrar o atalho, e um cabeçalho mais claro. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Janela `overlay` maior (480×720 lógicos), redimensionável (mínimo 360×420), com alça no canto inferior direito; tamanho e posição salvos em `settings.json` (`window`) depois de mover ou redimensionar e restaurados ao iniciar quando ainda cabem num monitor. Sem posição salva, o overlay abre ao lado do lançador (canto superior esquerdo do monitor principal), encolhido para caber (até 90% da altura e metade da largura do monitor).
- Configuração `ui_scale_pct` (90 a 150%, padrão 100) no painel, aplicada como zoom do webview.
- Janela `launcher`: botão de 44×44 com o ícone do app, sempre no topo, transparente, sem borda, fora da barra de tarefas, sem tomar foco ao aparecer. Padrão na borda esquerda do monitor principal, a um quarto da altura (abaixo dos ícones de buff do jogo); arrastável, posição salva (`launcher_position`). Clique alterna o overlay como o atalho de mostrar/esconder; pulsa quando chega um resultado de price check; aparece realçado enquanto o overlay está aberto. Configuração `launcher_enabled` (padrão ligada) mostra ou esconde.
- Cabeçalho do overlay com o ícone, o nome em destaque, o atalho de mostrar/esconder e uma linha separadora.
- Ícone do app: o Denilson escolheu o conceito 2, Ember eye, de `design/icon-concepts/` (2026-11-30); está em `src-tauri/icons/*` (janela, tray, instalador) e em `src/assets/app-icon.svg` (lançador e cabeçalho). `design/icon-concepts/use.sh <conceito>` troca os dois com um comando.
- Sem dependência nova: posições em `settings.json`, sem `tauri-plugin-window-state` (ADR 0004).

Inegociáveis da GGG e telemetria: o lançador é uma janela nossa; clicar nele não envia nada ao jogo nem lê o clipboard. Nenhum input novo ao jogo, nenhuma requisição de rede, nenhuma telemetria. Click-through e sempre-no-topo do overlay ficam como estão; o lançador não muda o click-through.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: janela do overlay (tamanho, redimensionar, posição lembrada, lugar padrão), configurações novas, painel e o lançador.
- `price-check`: onde o overlay aparece numa checagem.

## Impact

- Sem issue; branch `agent/overlay-icon-size` (a partir de `agent/1.0-integration`, PR #82). O PR abre depois do merge do #82.
- `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/overlay.rs` (novo), `src-tauri/src/lib.rs`, `src-tauri/src/settings.rs`, `src/main.ts`, `src/Launcher.svelte` (novo), `src/App.svelte`, `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`, `src/lib/appIcon.ts`, `src/assets/app-icon.svg`, `design/icon-concepts/`.
