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

Com duas ligas softcore atuais (no 1.0 a do Early Access segue ao lado da nova), a liga em branco SHALL ser a primeira softcore atual do site de trade (a mais nova), senão Standard; só sem o trade, a que o poe2scout marca; senão Standard; senão uma HC, avisada em Settings. Com alguma liga listada, MUST NOT faltar liga; sem dados do poe2scout, SHALL dizer que não há preços ainda, nunca de outra liga.

Código: `crates/pricing/src/leagues.rs` (`default_league`, `merge`)

#### Scenario: Duas ligas atuais no 1.0

- **WHEN** o site de trade lista "Conquerors of Wraeclast" antes da liga do Early Access, o poe2scout ainda marca a do Early Access como atual e o campo League está em branco
- **THEN** as checagens usam "Conquerors of Wraeclast" e, sem dados do poe2scout para ela, dizem que ainda não há preços para essa liga

#### Scenario: Trade desligado

- **WHEN** o trade está desligado, o poe.ninja lista as duas ligas e o poe2scout marca uma como atual
- **THEN** as checagens usam a que o poe2scout marca

#### Scenario: Standard antes da liga abrir

- **WHEN** a liga do 1.0 ainda não abriu, o site de trade lista só Standard e Hardcore e o poe2scout ainda marca a liga do Early Access como atual
- **THEN** as checagens usam Standard, nunca Hardcore nem a liga do Early Access, sem erro

#### Scenario: Só ligas hardcore

- **WHEN** a lista tem só ligas hardcore (sem Standard) e o campo League está em branco
- **THEN** as checagens usam a liga hardcore e Settings avisa que ela é hardcore

