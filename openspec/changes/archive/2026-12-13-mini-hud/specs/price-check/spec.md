## MODIFIED Requirements

### Requirement: Texto que não é item

Quando o texto lido não for um item de Path of Exile (erro do `item_parser`), o app SHALL dizer "not an item": no mini HUD como toast curto (com "F2 abre" = selo mini, o padrão, e o overlay oculto), senão no overlay. O texto MUST NOT ser registrado em log nem exibido.

Código: `src-tauri/src/lib.rs` (`price_check`, `CheckEvent::NotAnItem`), `src-tauri/src/hud.rs` (`Toast::NotAnItem`), `src/App.svelte`

#### Scenario: Área de transferência com texto comum

- **WHEN** a área de transferência contém uma frase do chat e o jogador aperta F2 com o overlay aberto ou "F2 abre" = Overlay completo
- **THEN** o overlay mostra "No Path of Exile item found..." (ou o aviso de copiar com Ctrl+C, com a opção desligada) e o log não contém a frase

#### Scenario: Selo mini

- **WHEN** a mesma frase é lida com "F2 abre" = selo mini e o overlay oculto
- **THEN** o mini HUD mostra o toast "Nenhum item", o overlay continua oculto e o log não contém a frase

### Requirement: Overlay aparece sem roubar o foco

Numa checagem, o app SHALL emitir o evento `check` (`parsed`, depois `priced` ou `no_price` quando há busca). Com "F2 abre" = Overlay completo, ou o overlay já aberto, o overlay SHALL aparecer sem tirar o foco do jogo; com o selo mini (padrão) e o overlay oculto, ele MUST continuar oculto e o mini HUD mostra o selo.

Código: `src-tauri/src/lib.rs` (`price_check`), `src-tauri/src/hud.rs` (`wanted`)

#### Scenario: Item lido

- **WHEN** o texto é um item válido e "F2 abre" = Overlay completo
- **THEN** o overlay aparece sem tirar o foco do jogo e mostra o item

#### Scenario: Item lido com o selo mini

- **WHEN** o texto é um item válido, "F2 abre" = selo mini e o overlay está oculto
- **THEN** o overlay continua oculto, recebe o evento `check` e abre nesse item no clique do selo ou no F3

#### Scenario: Item lido com preço automático

- **WHEN** o texto é um item válido e o preço automático está ligado
- **THEN** o overlay mostra "Looking up price…" até chegar o preço ou o motivo da falta dele

