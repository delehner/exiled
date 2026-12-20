## Why

No teste do pacote 1.0.2, o Denilson não conseguiu abrir a janela pequena do guia (a do mapa) enquanto os ícones de preço do inventário (F10) estavam na tela, e o mesmo acontecia com as outras janelas do overlay: abrir uma escondia ou bloqueava outra.

A causa: o mini HUD era uma janela só (`hud`) com uma vista por vez (`hud::Hud.current: Option<View>`). O selo do F2, os toasts, os ícones do inventário, a calibração, a pílula ou o painel do guia e a pergunta "Qual personagem?" disputavam essa janela: mostrar uma vista trocava a outra (`set_view` zerava o lugar do guia e da pergunta), o guia e a pergunta recusavam aparecer enquanto o selo, os ícones ou a calibração estavam na tela (`set_guide_view`, `pick`), os ícones só apareciam com o HUD livre (`inventory::reconcile`), o guia esperava o HUD vazio e o overlay fechado (`active_guide::pump`), a pergunta esperava o overlay fechar (`character_prompt::pump`) e abrir o overlay escondia o HUD inteiro (`overlay::show`). Não era briga de z-order nem de região de clique: era uma janela compartilhada com troca de vista.

Ele pediu explicitamente que cada janela do overlay seja independente; esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Uma janela por vista do mini HUD** (`hud::Surface`): `hud` (selo do F2), `hud-toast` (toasts), `hud-icons` (ícones do inventário e a calibração, que os posiciona), `hud-guide` (pílula ou painel do guia) e `hud-pick` (pergunta "Qual personagem?"). Todas transparentes, sempre no topo, não focáveis, ocultas ao iniciar, com a mesma capability `hud`.
- **Cada janela abre e fecha sozinha:** o estado guarda uma vista por janela (`hud::Views`); mostrar uma vista só troca a vista anterior da mesma janela; esconder uma janela (timer, clique, painel fechado) não mexe nas outras; temporizadores, orçamento de movimentos e estado de clique são por janela.
- **Sem bloqueio entre elas:** o guia e a pergunta aparecem com o selo, os ícones, um toast ou o overlay abertos; os ícones aparecem com o selo, o guia, a pergunta ou um toast na tela; abrir o overlay (F3, clique) não esconde nenhuma janela do HUD. O clique no selo esconde só o selo; "ver no guia" abre o overlay e a pílula continua.
- **O que continua:** o guia ainda espera a resposta da pergunta "Qual personagem?" (mostraria as marcas do personagem errado; é dependência de dados, não de tela); a calibração usa a janela dos ícones (não há ícones enquanto se calibra onde eles ficam) e ainda fecha o overlay ao começar; um F2 com o overlay aberto continua indo para o overlay. Minimizar esconde todas e restaurar traz de volta cada uma que ainda vale; o jogo fechar esconde todas.
- Nada muda nas regras do jogo: hooks passivos, nenhum foco roubado, nenhuma entrada simulada, nada lido da tela, um Ctrl+C por aperto, click-through igual.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `mini-hud` (das changes `mini-hud`, `inventory-close-x` e `auto-reconfirm-character`, ainda abertas): uma janela por vista; o selo não some quando o overlay abre; os ícones aparecem junto com o selo e o guia; a pergunta aparece com o overlay aberto e sobre qualquer outra janela.
- `active-guide` (da change `active-guide`, ainda aberta): o aviso tem janela própria e não espera nem dá lugar ao selo, aos ícones, a um toast, à calibração ou ao overlay.

## Impact

- `src-tauri/src/hud.rs` (`Surface`, `Views`, `Hud`, `set_view`, `shows`, `hide`, `hide_all`, `suspend`, `resume`, `hide_after`, `guide`, `pick`, `get_hud`, testes), `src-tauri/src/inventory.rs` (`reconcile`, `on_key`, `values_redraw`), `src-tauri/src/active_guide.rs` (`pump`), `src-tauri/src/character_prompt.rs` (`pump`), `src-tauri/src/overlay.rs` (`show`), `src-tauri/src/lifecycle.rs` (`exited`), `crates/guide/src/active/screen.rs` (docs).
- `src-tauri/tauri.conf.json` (quatro janelas novas), `src-tauri/capabilities/hud.json` (as cinco janelas).
- `src/main.ts`, `src/Hud.svelte` (desenha só os eventos da própria janela), `src/lib/types.ts` (`HudShown.window`).
- Memória: quatro WebViews a mais, no mesmo processo do WebView2.

## Depois do teste do pacote (B1, B2, B11)

O overlay aberto volta a esconder o selo do F2, a janela do guia e a pergunta "Qual personagem?", como no 1.0.1: sempre no topo e mostradas por último, elas ficavam por cima do overlay e tomavam os cliques, e a pergunta aparecia junto com o seletor do próprio overlay. O guia e a pergunta voltam quando o overlay fecha; o selo não (o overlay mostra o mesmo item). Os toasts e os ícones do inventário continuam independentes. Regra em `domain::hud_windows`.
