## MODIFIED Requirements

### Requirement: Liga atual seguida sem reiniciar

Sem liga definida, o app SHALL usar a liga atual e reconsultar a lista a cada 10 minutos; ao mudar a liga atual, SHALL baixar os preços da nova e MUST NOT servir preços de outra liga. **League** SHALL fixar uma liga (em branco = atual), aplicada sem reinício, e a liga escolhida SHALL sempre vencer.

Código: `crates/pricing/src/lib.rs` (`set_league`, `refresh`, `blank_league`), `src-tauri/src/league.rs`

#### Scenario: Início de liga

- **WHEN** o poe2scout marca uma nova liga como atual com o app aberto e sem liga definida
- **THEN** em até 10 minutos as checagens passam a usar a nova liga, sem reiniciar o app

#### Scenario: Liga definida pelo jogador

- **WHEN** o jogador define a liga "Dawn" que o poe2scout ainda não tem
- **THEN** moedas e únicos respondem que o poe2scout ainda não tem preços para "Dawn" e as buscas de trade usam "Dawn"

## ADDED Requirements

### Requirement: Liga em branco com duas ligas atuais

Com duas ligas softcore atuais (no 1.0 a do Early Access segue ao lado da nova), a liga em branco SHALL ser a que o poe2scout marca como atual; senão a primeira softcore atual do site de trade (a mais nova); senão a única HC atual; senão Standard; senão a primeira listada. Com alguma liga listada, MUST NOT faltar liga (`no_league`).

Código: `crates/pricing/src/leagues.rs` (`default_league`, `merge`)

#### Scenario: Duas ligas atuais no 1.0

- **WHEN** o site de trade lista "Conquerors of Wraeclast" e a liga do Early Access, o poe2scout marca "Conquerors of Wraeclast" como atual e o campo League está em branco
- **THEN** as checagens usam "Conquerors of Wraeclast"

#### Scenario: Só Standard e Hardcore no trade

- **WHEN** o site de trade responde só Standard e Hardcore e o campo League está em branco
- **THEN** as checagens usam Standard, sem erro
