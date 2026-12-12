## Why

No teste 24, no Path of Exile 2 1.0, o Denilson fechou o inventário pelo botão X do painel e o ícone do exiled (o olho) continuou flutuando sobre o jogo. O modelo do painel (`domain::inventory::Panel`) só fechava com a tecla do inventário e o Esc: o clique no X é um clique de mouse que o exiled não observava, e a regra do cursor (4 s longe do painel) não dispara porque o X fica no próprio painel. A correção anterior cobriu só o fechamento por tecla.

Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Hook de mouse passivo (`WH_MOUSE_LL`) só enquanto o painel é tido como aberto** com o jogo em primeiro plano: instalado e removido na thread do hook de teclado, sempre `CallNextHookEx`, nunca engole evento; só a posição de um clique esquerdo real (não injetado) sai dele.
- **Onde o clique caiu, por geometria pura** (`Grid::click_at`, `Grid::close_button_area`): no botão de fechar (fim à direita do cabeçalho do painel, relativo à grade e movido pela calibração) fecha o painel; em outro lugar do painel (itens, slots, moldura, cabeçalho) mantém; fora do painel (mundo do jogo, baú, vendedor, outro painel) fecha, como rede de segurança; fora da área cliente do jogo ou sobre uma janela do próprio exiled, nada.
- **Espaço** ("fechar todos os painéis" no 1.0) fecha o painel, observado só enquanto ele é tido como aberto; dentro de uma linha do chat é letra e não muda nada. Substitui o ponto "Espaço não observado" do ADR 0014 (ADR 0015).
- **Troca de zona** no log do jogo (entrar numa área ou voltar à seleção de personagem) fecha o painel.
- Esc e a tecla do inventário, e o jogo sair do primeiro plano ou minimizar, já estavam cobertos e continuam.
- `cargo test` cobre a geometria do X e do painel em várias resoluções e com calibração, e cada caminho de fechamento na máquina de estados.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `mini-hud` (da change `mini-hud`, ainda aberta): o hook observa também o Espaço com o painel aberto e um hook de mouse passivo; o painel fecha pelo X, por clique fora, pelo Espaço e pela troca de zona.

## Impact

- `crates/domain/src/inventory.rs` (`HEADER_TOP`, `CLOSE_BUTTON`, `Grid::close_button_area`, `Grid::click_at`, `ClickSpot`, `Signal::{Space, Click, ZoneChange}`, `Panel::watches_clicks`, `panel_area` com o cabeçalho, testes), `crates/hotkey/src/watch.rs` (`VK_SPACE`).
- `src-tauri/src/inventory.rs` (`mouse_hook`, `watch_clicks`, `on_click`, `on_log_events`, `after_signal`, Espaço no `on_key`), `src-tauri/src/game_log.rs` (`pass_on`).
- `docs/adr/0015-inventory-closes-on-x-click-space-zone.md` (novo), `CLAUDE.md`, `README.md`, `docs/install.md`, `docs/launch-day.md`.
- Trade-off aceito: um clique fora do painel com ele ainda aberto (andar, abrir o baú) esconde os ícones e o próximo aperto da tecla é tido como abertura enquanto o jogo fecha o painel; a próxima saída (clique fora, Esc, Espaço, 4 s com o cursor longe) o corrige. Clicar em itens dentro do painel nunca o fecha.
