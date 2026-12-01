## ADDED Requirements

### Requirement: Taxa e volume do par no poe.ninja

Divine Orb e Exalted Orb SHALL ser precificados pela própria taxa da divine, sem par: a cotação MUST NOT citar par (`ninja_pair` nulo) e a fonte diz só "poe.ninja". O volume por hora do par Exalted Orb SHALL contar unidades pelo preço do próprio par em divine (taxa do par ÷ taxa da divine), não pelo preço da visão geral.

Código: `crates/pricing/src/ninja.rs` (`Pair::parse`, `Loaded::quote`), `src/lib/PriceHero.svelte`

#### Scenario: Divine Orb

- **WHEN** o jogador precifica uma Divine Orb pelo poe.ninja
- **THEN** o preço é 1 Divine Orb e a fonte diz "poe.ninja", sem "via Divine"

#### Scenario: Volume do Omen pelo par

- **WHEN** o par Exalted Orb do Omen of Amelioration negociou 0,8773 div a 45,86 ex por unidade com a divine a 489,8 ex
- **THEN** o volume mostrado é 9 por hora (0,8773 ÷ (45,86 ÷ 489,8)), não 4
