## MODIFIED Requirements

### Requirement: Overlay aparece sem roubar o foco

Numa checagem, o overlay SHALL aparecer perto da borda direita sem tirar o foco do jogo e emitir `check` com `parsed` (`pricing` diz se o preço foi pedido). Só com o preço automático ligado (padrão desligado, `item-hub`) o `parsed` SHALL ser seguido de `priced` ou `no_price`.

Código: `src-tauri/src/lib.rs` (`show_near_right_edge`, `CheckEvent`, `price_check`), `src-tauri/tauri.conf.json`

#### Scenario: Item lido

- **WHEN** o texto é um item válido e o preço automático está desligado
- **THEN** o overlay mostra o item e os botões de ação, sem busca de preço

#### Scenario: Item lido com preço automático

- **WHEN** o texto é um item válido e o preço automático está ligado
- **THEN** o overlay mostra "Looking up price…" até chegar o preço ou o motivo da falta dele
