## MODIFIED Requirements

### Requirement: Overlay aparece sem roubar o foco

Numa checagem, o overlay SHALL aparecer no lugar onde o jogador o deixou (ou, sem lugar salvo, ao lado do lançador) sem tirar o foco do jogo, e SHALL emitir o evento `check` com `parsed` (item lido, preço em busca) seguido de `priced` ou `no_price`.

Código: `src-tauri/src/lib.rs` (`price_check`, `CheckEvent`), `src-tauri/src/overlay.rs` (`show`), `src-tauri/tauri.conf.json` (`focus: false`)

#### Scenario: Item lido

- **WHEN** o texto é um item válido
- **THEN** o overlay mostra nome, base, classe, ilvl e mods com "Looking up price…" até chegar o preço ou o motivo da falta dele
