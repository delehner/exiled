## MODIFIED Requirements

### Requirement: Omens, ossos e orbs especiais nos dados

Os dados da liga SHALL trazer os omens de crafting (`omens.json`, opcional no loader e no bundle), os ossos, a Fracturing Orb e o Hinekora's Lock, cada entrada citando o texto do jogo.

Código: `crates/crafting/src/loader.rs`, `crates/crafting/src/remote.rs`, `xtask/rules/conquerors-of-wraeclast/`

#### Scenario: Omen de lado

- **WHEN** a liga Conquerors of Wraeclast é carregada
- **THEN** o Exalted Orb tem as variantes com Omen of Sinistral e Dextral Exaltation

### Requirement: Essências das tabelas do jogo

O xtask SHALL poder gerar o `essences.json` a partir das tabelas de essências da versão fixada (`dat_patch`), exportadas para o cache e nunca versionadas: um método por essência com o mod garantido por classe de item. Só as famílias comuns (Lesser a Perfect) SHALL entrar; os mods garantidos SHALL entrar no `mods.json`. Tabelas sem essência MUST falhar o build.

Código: `xtask/src/essences.rs`, `xtask/src/main.rs`, `xtask/dat/`

#### Scenario: Exportação das essências

- **WHEN** o desenvolvedor roda `cargo xtask crafting-data --id conquerors-of-wraeclast --essences fetch`
- **THEN** `data/conquerors-of-wraeclast/essences.json` traz as essências da 1.0.0.2.4 e as estratégias de essência entram no ranking

### Requirement: Frascos e charms são craftáveis, só como mágicos

Os dados SHALL ter frascos de vida, de mana e charms (do jogo), só mágicos (1 prefixo e 1 sufixo). O planner SHALL planejá-los. A base de um item mágico SHALL ser achada pelo nome dentro da linha de nome do item.

Código: `xtask/src/main.rs`, `xtask/rules/conquerors-of-wraeclast/rules.json`, `from_parsed.rs` (`base_named`)

#### Scenario: Frasco mágico de vida

- **WHEN** o alvo é "Bubbling Ultimate Life Flask of the Bottomless" (ilvl 80) com "#% of Recovery applied Instantly ≥ 30" e "#% increased Charges gained ≥ 47"
- **THEN** o planner devolve um plano com Transmutation e Augmentation (e Annulment, se compensar) e nenhum passo com Regal, Exalted, Chaos ou Alchemy

### Requirement: Waystones e tablets são craftáveis

Os dados SHALL ter as waystones (3+3 afixos como rara) e os tablets (2+2 como raro), mágicos com 1+1, com bases, mods, tiers e pesos do jogo. Os mods de uma classe MUST NOT rolar em outra.

Código: `xtask/src/main.rs`, `xtask/rules/conquerors-of-wraeclast/rules.json`

#### Scenario: Waystone rara

- **WHEN** o Craft recebe uma waystone rara tier 16 com 3 prefixos e 3 sufixos
- **THEN** a base "Waystone (Tier 16)" é achada, os seis mods mapeiam e o limite é 3+3

#### Scenario: Tablet raro

- **WHEN** o Craft recebe um tablet raro com 2 prefixos e 2 sufixos
- **THEN** a base do tipo do tablet é achada, a linha implícita fica de fora do alvo e o limite é 2+2
