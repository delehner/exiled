## MODIFIED Requirements

### Requirement: Liga atual seguida sem reiniciar

Sem liga definida, o app SHALL usar a única liga softcore atual da lista de ligas, reconsultada a cada 10 minutos; ao mudar a liga atual, SHALL baixar os preços da nova e MUST NOT servir preços de outra; com duas atuais, MUST NOT precificar. **League** SHALL fixar uma liga (em branco = atual), sem reinício.

Código: `crates/pricing/src/lib.rs` (`set_league`, `refresh`, `blank_league`), `src-tauri/src/league.rs`

#### Scenario: Início de liga

- **WHEN** uma nova liga passa a ser a única atual com o app aberto e sem liga definida
- **THEN** em até 10 minutos as checagens passam a usar a nova liga, sem reiniciar o app

#### Scenario: Liga definida pelo jogador

- **WHEN** o jogador define a liga "Dawn" que o poe2scout ainda não tem
- **THEN** moedas e únicos respondem que o poe2scout ainda não tem preços para "Dawn" e as buscas de trade usam "Dawn"
