## ADDED Requirements

### Requirement: Waystones e tablets são craftáveis

Os dados SHALL ter as waystones (3+3 afixos como rara) e os tablets (2+2 como raro), mágicos com 1+1, com bases, mods, tiers e pesos do jogo. Os mods de uma classe MUST NOT rolar em outra.

Código: `xtask/src/main.rs`, `xtask/rules/forbidden-rites/rules.json`

#### Scenario: Waystone rara

- **WHEN** o Craft recebe uma waystone rara tier 16 com 3 prefixos e 3 sufixos
- **THEN** a base "Waystone (Tier 16)" é achada, os seis mods mapeiam e o limite é 3+3

#### Scenario: Tablet raro

- **WHEN** o Craft recebe um tablet raro com 2 prefixos e 2 sufixos
- **THEN** a base do tipo do tablet é achada, a linha implícita fica de fora do alvo e o limite é 2+2
