## 1. Regras puras (`domain::lifecycle`)

- [x] 1.1 `MinimizeWatch`: minimizar guarda e esconde o que estava na tela; restaurar devolve só isso (lançador pela configuração, HUD só se a vista ainda vale); repetição não faz nada; jogo fechado esquece
- [x] 1.2 Testes de unidade (`cargo test -p domain`)

## 2. Casca (`src-tauri`)

- [x] 2.1 Hook passivo `SetWinEventHook` de minimizar no processo do jogo, filtrado pela janela do jogo, numa thread com loop de mensagens; desligado quando o jogo fecha
- [x] 2.2 Reserva: cada olhada do ciclo de vida lê `IsIconic` da janela do jogo
- [x] 2.3 Esconde e traz de volta overlay, lançador e HUD sem ativar nem focar; o HUD guarda a vista (`hud::suspend`/`resume`) e não mostra nada sozinho com o jogo minimizado (`lifecycle::shown`)
- [x] 2.4 Atalhos ignorados com o jogo minimizado
- [x] 2.5 Revisão: fechar o jogo minimizado não devolve as janelas; atalho no instante do minimizar também esconde; overlay fechado durante o minimizar fica fechado; toast não volta; jogo reiniciado ganha hook novo
- [ ] 2.6 Teste manual no Windows: minimizar e restaurar com overlay, lançador, badge e pílula do guia; o foco fica com o jogo
