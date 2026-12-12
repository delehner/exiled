## Why

O Denilson relatou (2026-12-01, testando o test17 em `dc0ccb2`): "novamente, quando eu minimizo o jogo, ele não minimiza o overlay". A change `overlay-follows-game` faz o exiled seguir o jogo abrir e fechar, mas não minimizar: um jogo minimizado continua com a janela e o título (`FindWindowExW` acha a janela e o jogo segue "rodando"), e o overlay, o lançador e o mini HUD ficam sempre por cima, então ficam sozinhos na área de trabalho. Nenhuma versão anterior tratou o minimizar (não há commit sobre isso no histórico). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Minimizar esconde:** quando a janela do Path of Exile 2 é minimizada, o overlay, o lançador e o mini HUD (badge do F2, toast, ícones do inventário, pílula do guia) que estavam na tela se escondem. O estado deles fica: o overlay continua no mesmo item e aba (inclusive uma captura de equipamento), o HUD guarda a vista.
- **Restaurar traz de volta exatamente o que estava:** ao restaurar o jogo voltam só as janelas que estavam na tela, sem ativar nem focar nenhuma (o foco fica com o jogo): o que estava escondido continua escondido; o lançador segue a configuração; o HUD volta só se a vista dele ainda vale (um badge cujo tempo acabou enquanto o jogo estava minimizado não volta; uma pílula do guia pendente volta, e um prompt que chegou durante o minimizar aparece).
- **Como vê:** um hook passivo `SetWinEventHook` (`EVENT_SYSTEM_MINIMIZESTART`/`EVENT_SYSTEM_MINIMIZEEND`, fora de contexto, só no processo do jogo e só na janela do jogo) e, de reserva, a olhada de 2,5 s do ciclo de vida, que agora também lê `IsIconic` da janela do jogo. Nada é enviado ao jogo, nenhuma DLL é injetada, a janela do jogo nunca é tocada.
- **Atalhos com o jogo minimizado são ignorados:** nenhum atalho mostra janelas enquanto o jogo está minimizado.
- Alt-tab sem minimizar continua como hoje (as janelas ficam).
- Sem crate novo: uma feature a mais do `windows-sys` já usado (`Win32_UI_Accessibility`).

Inegociáveis da GGG: só leitura do estado da janela do jogo (`IsIconic`) e eventos de acessibilidade passivos; nenhum input, nenhuma leitura de memória.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: as janelas do exiled seguem o minimizar e o restaurar do jogo.
- `hotkeys`: atalhos ignorados com o jogo minimizado.

## Impact

- Sem issue; branch `agent/follow-minimize`, a partir de `agent/1.0-integration`.
- `crates/domain/src/lifecycle.rs` (`MinimizeWatch`, `Windows`, `Minimize`, testados no CI), `src-tauri/src/lifecycle.rs` (`sync_minimized`, `shown`, `game_minimized`, hook), `src-tauri/src/hud.rs` (`suspend`, `resumable`, `resume`; mostra só com `lifecycle::shown`), `src-tauri/src/lib.rs` (atalhos), `src-tauri/Cargo.toml`, `docs/dependencies.md`.
- Risco: o overlay volta com `show` depois de ficar não focável por um instante (um `show` simples de janela focável a ativaria); se o Windows ainda o ativar, o foco sairia do jogo, a ser conferido no teste manual.
