## MODIFIED Requirements

### Requirement: Overlay aparece sem roubar o foco

Numa checagem, o overlay SHALL aparecer no lugar onde o jogador o deixou (ou, sem lugar salvo, ao lado do lançador) sem tirar o foco do jogo, e SHALL emitir o evento `check` com `parsed` (item lido, preço em busca) seguido de `priced` ou `no_price`.

Código: `src-tauri/src/lib.rs` (`price_check`, `CheckEvent`), `src-tauri/src/overlay.rs` (`show`), `src-tauri/tauri.conf.json` (`focus: false`)

#### Scenario: Item lido

- **WHEN** o texto é um item válido
- **THEN** o overlay mostra nome, base, classe, ilvl e mods com "Looking up price…" até chegar o preço ou o motivo da falta dele

#### Scenario: Item lido com o selo mini

- **WHEN** o texto é um item válido, "F2 abre" = selo mini e o overlay está oculto
- **THEN** o overlay continua oculto, recebe o evento `check` e abre nesse item no clique do selo ou no F3

#### Scenario: Item lido com preço automático

- **WHEN** o texto é um item válido e o preço automático está ligado
- **THEN** o overlay mostra "Looking up price…" até chegar o preço ou o motivo da falta dele

